"""Checks for .hmod packing and workflow versions. Stdlib only."""
import subprocess
import sys
import tempfile
import tomllib
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class TestHmodPack(unittest.TestCase):
    def pack(self):
        td = tempfile.TemporaryDirectory()
        self.addCleanup(td.cleanup)
        out = Path(td.name) / "hmb.hmod"
        proc = subprocess.run(
            [sys.executable, "scripts/pack_hmod.py", "--out", str(out)],
            cwd=ROOT, capture_output=True, text=True,
        )
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        return out

    def test_packs_valid_native_package(self):
        out = self.pack()
        with zipfile.ZipFile(out) as z:
            names = z.namelist()
            self.assertEqual(names[0], "horizon-mod.toml")
            self.assertEqual(set(names), {"horizon-mod.toml", "Cargo.toml", "src/lib.rs", "src/mixins/tick_head.rs", "src/vendored/protocol.rs", "src/vendored/sdk.rs"})
            for n in names:
                self.assertFalse(n.startswith("/"), n)
                self.assertNotIn("..", n.split("/"), n)
                self.assertTrue(set(n.split("/")) <= {"horizon-mod.toml", "Cargo.toml", "src", "lib.rs", "protocol.rs", "sdk.rs", "mixins", "tick_head.rs", "vendored"}, n)
            manifest = tomllib.loads(z.read("horizon-mod.toml").decode())
        self.assertEqual(manifest["id"], "hmb")
        self.assertEqual(manifest["api"], "0.2")
        self.assertEqual(manifest["capabilities"], ["registries"])
        mixins = manifest["native"].get("mixin", [])
        self.assertEqual(len(mixins), 1, mixins)
        self.assertEqual(mixins[0]["kind"], "HEAD")
        self.assertEqual(mixins[0]["helper"], "src/mixins/tick_head.rs")
        self.assertIn("tick_block_entities", mixins[0]["target"])
        native = manifest["native"]
        self.assertTrue(native["game"])
        for pin in (native["horizon"], native["mixins"]):
            self.assertEqual(len(pin), 40, pin)
            self.assertTrue(all(c in "0123456789abcdef" for c in pin), pin)
        # Exact pins: horizon tracks the 11cd4438 SDK build; mixins stays.
        self.assertEqual(native["horizon"], "11cd4438f756aa5ed1fb90802dfde0cf7a9e38be")
        self.assertEqual(native["mixins"], "e59da9094f0c2fdda6c627fe9eff22dec6a906f0")
        self.assertNotIn("uses.json", names)


class TestWorkflowVersions(unittest.TestCase):
    def test_no_node20_actions_and_hmod_artifact(self):
        for rel in (".github/workflows/ci.yml", ".github/workflows/release.yml"):
            text = (ROOT / rel).read_text(encoding="utf-8")
            self.assertIn("pack_hmod.py", text, rel)
            self.assertIn("upload-artifact@v7", text, rel)
            self.assertIn("checkout@v7", text, rel)
            for old in ("@v4", "@v5"):
                self.assertNotIn(old, text, f"{rel} still uses an old action: {old}")


if __name__ == "__main__":
    unittest.main()
