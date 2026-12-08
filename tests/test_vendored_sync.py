#!/usr/bin/env python3
"""vendored copies must not drift from the reference crates"""
import subprocess, sys, unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

class TestVendoredSync(unittest.TestCase):
    def test_vendored_copies_match_crates(self):
        r = subprocess.run([sys.executable, str(ROOT / "scripts" / "sync_vendored.py"), "--check"], cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, msg=r.stdout + r.stderr)

if __name__ == "__main__":
    unittest.main()
