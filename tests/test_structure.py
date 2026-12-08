"""Structural checks for Horizon Mixin Bridge (HMB) v0.1 workspace.

Stdlib only. Runnable via: python3 -m unittest discover -s tests
Missing sibling-crate files FAIL clearly (main agent re-runs after parallel work).
"""
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATES = ["hmb-protocol", "hmb-sdk", "hmb-native"]


def read(rel):
    p = ROOT / rel
    if not p.is_file():
        raise AssertionError(f"missing file: {rel} (sibling subagent may not have finished)")
    return p.read_text(encoding="utf-8", errors="ignore")


class TestWorkspace(unittest.TestCase):
    def test_workspace_cargo_exists_and_parses(self):
        cargo = ROOT / "Cargo.toml"
        self.assertTrue(cargo.is_file(), "workspace Cargo.toml missing")
        with cargo.open("rb") as f:
            data = tomllib.load(f)
        members = data.get("workspace", {}).get("members", [])
        for crate in CRATES:
            self.assertTrue(
                any(crate in m for m in members),
                f"workspace members {members!r} missing {crate}",
            )

    def test_each_crate_has_cargo_and_lib(self):
        for crate in CRATES:
            for rel in (f"crates/{crate}/Cargo.toml", f"crates/{crate}/src/lib.rs"):
                p = ROOT / rel
                self.assertTrue(p.is_file(), f"missing {rel}")
                self.assertGreater(p.stat().st_size, 0, f"empty {rel}")
                self.assertTrue(p.read_text(encoding="utf-8", errors="ignore").strip(), f"blank {rel}")


class TestProtocol(unittest.TestCase):
    def setUp(self):
        self.src = read("crates/hmb-protocol/src/lib.rs")

    def test_protocol_version_and_limits(self):
        for needle in ("PROTOCOL_VERSION", "MAX_WIRE_BYTES", "MAX_DEPTH"):
            self.assertIn(needle, self.src)

    def test_domain_strings(self):
        for needle in ("hmb:core/v1", "hmb:services.server/v1"):
            self.assertIn(needle, self.src)

    def test_error_variants(self):
        for needle in ("PermissionDenied", "BackendUnavailable"):
            self.assertIn(needle, self.src)
        self.assertIn("HmbError", self.src)


class TestSdk(unittest.TestCase):
    def test_transport_trait_and_has_capability(self):
        src = read("crates/hmb-sdk/src/lib.rs")
        self.assertIn("trait Transport", src)
        self.assertIn("fn has_capability", src)


class TestNative(unittest.TestCase):
    def test_permission_policy_default_deny(self):
        src = read("crates/hmb-native/src/lib.rs")
        self.assertIn("PermissionPolicy", src)
        low = src.lower()
        self.assertTrue(
            "default" in low and "deny" in low,
            "hmb-native must contain default-deny comment/behavior strings",
        )


class TestCiAndReadme(unittest.TestCase):
    def test_ci_workflow_exists_and_runs_cargo_test(self):
        p = ROOT / ".github/workflows/ci.yml"
        self.assertTrue(p.is_file(), "missing .github/workflows/ci.yml")
        self.assertIn("cargo test", p.read_text(encoding="utf-8", errors="ignore"))

    def test_release_workflow_exists(self):
        p = ROOT / ".github/workflows/release.yml"
        self.assertTrue(p.is_file(), "missing .github/workflows/release.yml")

    def test_readme_not_stale(self):
        p = ROOT / "README.md"
        if not p.is_file():
            self.skipTest("README.md absent")
        text = p.read_text(encoding="utf-8", errors="ignore")
        self.assertNotIn("Development has not officially started", text)


if __name__ == "__main__":
    unittest.main()
