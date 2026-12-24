"""Build and consume Footprint artifacts under one PCB lease."""
import argparse
import contextlib
import os
from pathlib import Path
import re
import runpy
import shutil
import socket
import stat
import subprocess
import sys
import tomllib
import uuid

HERE = Path(__file__).absolute()
ROOT = HERE.parents[1]
LAUNCHER = ROOT.parent / "pcb-dev.py"
WASM = "wasm32-unknown-unknown"
VIEWER = ROOT.parent / "pcb-viewer-rust/scripts/clean-build.py"
ASSETS = ("footprint_viewer_bg.wasm", "footprint_viewer.js", "index.html")
STAGED = {*ASSETS, ".owner"}
RUN = re.compile(r"\.footprint-web-[0-9a-f]{32}")


def regular(api, path):
    info = api["info"](path)
    if info is not None and (not stat.S_ISREG(info.st_mode) or info.st_nlink != 1):
        raise RuntimeError(f"Unsafe packaging file: {path}")
    return info


def stamp(work):
    return f"footprint-web-v1\n{socket.gethostname()}\n{sys.platform}\n{work}\n".encode()


def discard(api, work):
    """Only called from the runner's leased callback. Never walk unknown content."""
    try:
        if work.parent != ROOT or not RUN.fullmatch(work.name) or not api["directory"](work):
            raise RuntimeError("Unexpected location")
        api["check_mounts"](work)
        owner = work / ".owner"
        expected = stamp(work)
        info = regular(api, owner)
        if not info or info.st_size != len(expected) or owner.read_bytes() != expected:
            raise RuntimeError("Unrecognized owner")
        if api["git"](ROOT, "ls-files", "--", work.name):
            raise RuntimeError("Tracked staging files")
        entries = {}
        for path in work.iterdir():
            before = regular(api, path)
            if path.name not in STAGED or not before:
                raise RuntimeError(f"Unknown entry {path}")
            api["check_consumers"](path)
            entries[path] = before
        for path, before in entries.items():
            now = regular(api, path)
            if (not now or now.st_ino != before.st_ino or now.st_size != before.st_size
                    or now.st_mtime_ns != before.st_mtime_ns):
                raise RuntimeError(f"Changed entry {path}")
        for path in entries:
            if path != owner:
                path.unlink()
        owner.unlink()
        work.rmdir()
    except (RuntimeError, OSError, subprocess.CalledProcessError) as error:
        print(f"Keeping {work}: {error}", file=sys.stderr)


@contextlib.contextmanager
def stage(api):
    for old in ROOT.glob(".footprint-web-*"):
        if RUN.fullmatch(old.name):
            discard(api, old)
    work = ROOT / (".footprint-web-" + uuid.uuid4().hex)
    work.mkdir(mode=0o700)
    try:
        with (work / ".owner").open("x+b") as owner:
            # Pass this file to bindgen as stdin so the OS lock survives a
            # killed parent. On Windows the open handle denies delete access.
            if os.name != "nt":
                import fcntl
                fcntl.flock(owner, fcntl.LOCK_EX | fcntl.LOCK_NB)
            owner.write(stamp(work))
            owner.flush()
            yield work, owner
    finally:
        discard(api, work)


def publish(api, work):
    """Check every destination before updating any of the three web assets."""
    dest = ROOT / "dist/web"
    api["check_mounts"](dest.parent)
    for folder in (dest.parent, dest):
        if not api["directory"](folder):
            folder.mkdir()
    for name in ASSETS:
        if regular(api, dest / name):
            api["check_consumers"](dest / name)
    for name in ASSETS:
        (work / name).replace(dest / name)


def bindgen(api, output, dest, profile, owner):
    wasm = output / WASM / profile / "footprint_viewer.wasm"
    if not api["directory"](wasm.parent) or not api["info"](wasm) or not wasm.is_file():
        raise RuntimeError(f"Missing WASM output: {wasm}")
    subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript",
                    "--out-dir", dest, "--out-name", "footprint_viewer", wasm],
                   stdin=owner, check=True)
    with (dest / "index.html").open("xb") as index:
        index.write((ROOT / "crates/footprint-viewer/web/index.html").read_bytes())
    if ({file.name for file in dest.iterdir()} != STAGED or
            not all(regular(api, dest / name) for name in ASSETS)):
        raise RuntimeError("Unexpected web package contents")
    with (dest / "footprint_viewer_bg.wasm").open("rb") as f:
        if f.read(4) != b"\0asm" or not (dest / "footprint_viewer.js").stat().st_size:
            raise RuntimeError("Invalid web package")


def configure_wasm():
    # Cargo gives global and encoded settings priority over target flags.
    key = "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS"
    for candidate in ("CARGO_ENCODED_RUSTFLAGS", "RUSTFLAGS"):
        if candidate in os.environ:
            key = candidate
            break
    separator = "\x1f" if key == "CARGO_ENCODED_RUSTFLAGS" else " "
    existing = os.getenv(key, "")
    extra = separator.join(("--cfg", 'getrandom_backend="wasm_js"'))
    os.environ[key] = separator.join(filter(None, (existing, extra)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cold", action="store_true", help="use the private CI runner")
    parser.add_argument("--debug", action="store_true", help="use the dev profile for faster web checks")
    parser.add_argument("--verify", action="store_true", help="test packaging outside dist")
    parser.add_argument("--pictures", nargs="*", help="regenerate README pictures using existing dist/web")
    options = parser.parse_args()
    if HERE.resolve(strict=True) != HERE:
        parser.error("Redirected packaging script or checkout")
    os.chdir(ROOT)
    if options.pictures is not None:
        if options.verify:
            parser.error("choose either --verify or --pictures")
        args = ["build", "--locked", "--release", "-p", "fptool"]

        def consume(output):
            subprocess.run(["node", "scripts/pictures.mjs", *options.pictures], check=True,
                           env={**os.environ, "FOOTPRINT_RELEASE_DIR": str(output / "release")})
    else:
        packages = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf8"))["package"]
        version = next(p["version"] for p in packages if p["name"] == "wasm-bindgen")
        if not shutil.which("wasm-bindgen") or subprocess.check_output(
                ["wasm-bindgen", "--version"], text=True).split()[-1] != version:
            parser.error(f"Install wasm-bindgen-cli {version} from Cargo.lock")
        configure_wasm()
        profile = "dev" if options.debug else "web"
        args = ["build", "--locked", "--profile", profile, "--target", WASM, "-p", "footprint-viewer", "--lib"]

        def consume(output):
            with stage(viewer) as (work, owner):
                bindgen(viewer, output, work, "debug" if options.debug else "web", owner)
                if not options.verify:
                    publish(viewer, work)
                print("Web package verified" if options.verify else "dist/web ready")

    if not VIEWER.is_file() or VIEWER.resolve() != VIEWER:
        parser.error("Missing or redirected sibling viewer runner")
    viewer = runpy.run_path(str(VIEWER), init_globals={"WORKSPACE": ROOT})
    if options.cold:
        sys.argv[1:] = args
        viewer["main"](after=consume)
    else:
        if not LAUNCHER.is_file() or LAUNCHER.resolve() != LAUNCHER:
            parser.error("Install ../pcb-dev.py or pass --cold for standalone verification")
        api = runpy.run_path(str(LAUNCHER))
        if api.get("VERSION") != 2 or api.get("LIBS", {}).get("footprint") != ROOT.name:
            parser.error("Update ../pcb-dev.py for the footprint alias or pass --cold")
        api["libraries"]("footprint", args, after=consume)


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Packaging stopped: {exc}")
