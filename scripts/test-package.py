"""Run with python -B scripts/test-package.py. No Cargo build or publishing."""
import os
from contextlib import redirect_stderr
from io import StringIO
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

import package


class PackageTests(unittest.TestCase):
    def setUp(self):
        fixture = tempfile.TemporaryDirectory()
        self.addCleanup(fixture.cleanup)
        self.root = Path(fixture.name).resolve() / "footprint-tools-rust"
        self.root.mkdir()
        self.api = runpy.run_path(str(package.VIEWER), init_globals={"WORKSPACE": self.root})
        self.api["git"] = lambda *args: ""
        self.enterContext(patch.object(package, "ROOT", self.root))

    def test_verify_from_runner_output_twice_and_publish_selected_files(self):
        output = self.root.parent / "chosen output"
        wasm = output / package.WASM / "debug/footprint_viewer.wasm"
        wasm.parent.mkdir(parents=True)
        wasm.write_bytes(b"\0asm")
        index = self.root / "crates/footprint-viewer/web/index.html"
        index.parent.mkdir(parents=True)
        index.write_text("page")
        web = self.root / "dist/web"
        web.mkdir(parents=True)
        notice = web / "THIRD-PARTY.md"
        notice.write_text("keep")

        def generate(cmd, *, stdin, check):
            self.assertTrue(check)
            self.assertEqual(cmd[-1], wasm)
            work = Path(cmd[cmd.index("--out-dir") + 1])
            self.assertEqual(Path(stdin.name), work / ".owner")
            (work / "footprint_viewer.js").write_text("module")
            (work / "footprint_viewer_bg.wasm").write_bytes(b"\0asm")

        for publish in (False, True):
            with self.api["workspace_lease"](self.root, False), package.stage(self.api) as (work, owner):
                with patch.object(subprocess, "run", side_effect=generate):
                    package.bindgen(self.api, output, work, "debug", owner)
                self.assertEqual(list(web.iterdir()), [notice])
                if publish:
                    package.publish(self.api, work)
            self.assertFalse(work.exists())
        self.assertEqual((web / "index.html").read_text(), "page")
        self.assertEqual(notice.read_text(), "keep")
        self.assertFalse((self.root / "target").exists())

    def test_failure_and_interrupt_remove_only_our_run(self):
        for error in (subprocess.CalledProcessError(1, "bindgen"), KeyboardInterrupt()):
            with self.assertRaises(type(error)), package.stage(self.api) as (work, _):
                (work / "footprint_viewer.js").write_text("partial")
                raise error
            self.assertFalse(work.exists())

    def test_lease_and_stale_scratch(self):
        with self.api["workspace_lease"](self.root, False), package.stage(self.api) as (active, _):
            with self.assertRaises(RuntimeError), self.api["workspace_lease"](self.root, False):
                self.fail("overlapping job")
            package.discard(self.api, active)
            self.assertTrue(active.exists())
        old = self.root / (".footprint-web-" + "b" * 32)
        old.mkdir()
        marker = old / ".owner"
        marker.write_bytes(package.stamp(old))
        asset = old / "footprint_viewer.js"
        asset.write_text("partial")
        with self.api["exclusive"](asset), package.stage(self.api):
            self.assertTrue(asset.exists())
        with package.stage(self.api):
            self.assertFalse(old.exists())

    def test_keep_ambiguous_and_user_content(self):
        with package.stage(self.api) as (work, _):
            (work / "draft.toml").write_text("spec")
        self.assertEqual((work / "draft.toml").read_text(), "spec")
        marker = work / ".owner"
        (work / "draft.toml").rename(self.root / "draft.toml")
        marker.write_text("unknown")
        package.discard(self.api, work)
        self.assertEqual(marker.read_text(), "unknown")
        marker.write_bytes(package.stamp(work))
        self.api["git"] = lambda *args: "tracked"
        package.discard(self.api, work)
        self.assertTrue(marker.exists())

    def test_reject_redirects_before_writing(self):
        external = self.root.parent / "protected"
        external.mkdir()
        if os.name == "nt":
            subprocess.run(["powershell.exe", "-NoProfile", "-Command",
                            "New-Item -ItemType Junction -Path dist -Target ../protected"],
                           cwd=self.root, check=True, timeout=15, stdout=subprocess.DEVNULL)
        else:
            (self.root / "dist").symlink_to(external, target_is_directory=True)
        with package.stage(self.api) as (work, _):
            with self.assertRaises(RuntimeError):
                package.publish(self.api, work)
        self.assertEqual(list(external.iterdir()), [])

    def test_cold_wrapper_rejects_redirected_viewer(self):
        script = self.root / "scripts/clean-build.py"
        script.parent.mkdir()
        shutil.copyfile(Path(__file__).with_name(script.name), script)
        elsewhere = self.root.parent / "elsewhere"
        (elsewhere / "scripts").mkdir(parents=True)
        (elsewhere / "scripts/clean-build.py").write_text("raise AssertionError()")
        if os.name == "nt":
            subprocess.run(["powershell.exe", "-NoProfile", "-Command",
                            "New-Item -ItemType Junction -Path pcb-viewer-rust -Target elsewhere"],
                           cwd=self.root.parent, check=True, timeout=15, stdout=subprocess.DEVNULL)
        else:
            (self.root.parent / "pcb-viewer-rust").symlink_to(elsewhere, target_is_directory=True)
        run = subprocess.run([sys.executable, "-B", script, "--preview"], cwd=self.root,
                             capture_output=True, timeout=15)
        self.assertNotEqual(run.returncode, 0)
        self.assertIn(b"redirected", run.stderr)

    def test_reject_hardlinked_deliverable_before_publishing_anything(self):
        web = self.root / "dist/web"
        web.mkdir(parents=True)
        outside = self.root.parent / "evidence"
        outside.write_text("review")
        (web / "index.html").hardlink_to(outside)
        with package.stage(self.api) as (work, _):
            for name in package.ASSETS:
                (work / name).write_text("generated")
            with self.assertRaises(RuntimeError):
                package.publish(self.api, work)
        self.assertEqual(outside.read_text(), "review")
        self.assertEqual(list(web.iterdir()), [web / "index.html"])

    def test_shared_missing_and_explicit_cold(self):
        self.addCleanup(os.chdir, Path.cwd())
        self.enterContext(patch.object(package, "LAUNCHER", self.root.parent / "pcb-dev.py"))
        self.enterContext(patch.object(sys, "argv", ["package.py", "--pictures"]))
        with redirect_stderr(StringIO()) as errors, self.assertRaises(SystemExit):
            package.main()
        self.assertIn("--cold", errors.getvalue())
        runner = {"main": Mock()}
        with patch.object(runpy, "run_path", return_value=runner):
            sys.argv.append("--cold")
            package.main()
        runner["main"].assert_called_once()
        self.assertEqual(sys.argv[1:], ["build", "--locked", "--release", "-p", "fptool"])

    def test_preserve_debug_flags(self):
        with patch.dict(os.environ, CARGO_ENCODED_RUSTFLAGS="-Cdebuginfo=2"):
            package.configure_wasm()
            self.assertEqual(os.environ["CARGO_ENCODED_RUSTFLAGS"],
                             '-Cdebuginfo=2\x1f--cfg\x1fgetrandom_backend="wasm_js"')


if __name__ == "__main__":
    unittest.main()
