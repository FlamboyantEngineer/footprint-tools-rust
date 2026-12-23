"""Build and consume Footprint artifacts under one PCB lease."""
import argparse
import os
from pathlib import Path
import runpy
import shutil
import stat
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
LAUNCHER = ROOT.parent / "pcb-dev.py"
WASM = "wasm32-unknown-unknown"


def publish(work, dest):
    """Only publish regular generated files inside the intended dist directory."""
    for source in work.rglob("*"):
        target = dest / source.relative_to(work)
        for path in [target, *target.parents]:
            if path == dest.parent.parent:
                break
            try:
                info = path.lstat()
            except FileNotFoundError:
                continue
            if (getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
                    or path.resolve(strict=True) != path or path.is_mount()
                    or not (stat.S_ISDIR(info.st_mode) if path != target or source.is_dir()
                            else stat.S_ISREG(info.st_mode) and info.st_nlink == 1)):
                raise RuntimeError(f"Unsafe web destination: {path}")
    shutil.copytree(work, dest, dirs_exist_ok=True)


def bindgen(output, dest, profile):
    wasm = output / WASM / profile / "footprint_viewer.wasm"
    subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript",
                    "--out-dir", dest, "--out-name", "footprint_viewer", wasm], check=True)
    shutil.copyfile(ROOT / "crates/footprint-viewer/web/index.html", dest / "index.html")
    with (dest / "footprint_viewer_bg.wasm").open("rb") as f:
        if f.read(4) != b"\0asm" or not (dest / "footprint_viewer.js").stat().st_size:
            raise RuntimeError("Invalid web package")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cold", action="store_true", help="use the private CI runner")
    parser.add_argument("--debug", action="store_true", help="use the dev profile for faster web checks")
    parser.add_argument("--verify", action="store_true", help="test packaging outside dist")
    parser.add_argument("--pictures", nargs="*", help="regenerate README pictures using existing dist/web")
    options = parser.parse_args()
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
        os.environ["RUSTFLAGS"] = '--cfg getrandom_backend="wasm_js"'
        profile = "dev" if options.debug else "web"
        args = ["build", "--locked", "--profile", profile, "--target", WASM, "-p", "footprint-viewer", "--lib"]

        def consume(output):
            with tempfile.TemporaryDirectory(prefix="footprint-web-") as temp:
                work = Path(temp)
                bindgen(output, work, "debug" if options.debug else "web")
                if not options.verify:
                    dest = ROOT / "dist/web"
                    publish(work, dest)
                print("Web package verified" if options.verify else "dist/web ready")

    if options.cold:
        runner = ROOT.parent / "pcb-viewer-rust/scripts/clean-build.py"
        api = runpy.run_path(str(runner), init_globals={"WORKSPACE": ROOT})
        sys.argv[1:] = args
        api["main"](after=consume)
    else:
        if not LAUNCHER.is_file() or LAUNCHER.resolve() != LAUNCHER:
            parser.error("Install ../pcb-dev.py or pass --cold for standalone verification")
        api = runpy.run_path(str(LAUNCHER))
        if api.get("VERSION") != 2:
            parser.error("Update ../pcb-dev.py to v2 or pass --cold")
        api["libraries"]("footprint", args, after=consume)


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Packaging stopped: {exc}")
