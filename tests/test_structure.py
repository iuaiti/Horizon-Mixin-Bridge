"""Structural checks for Horizon Mixin Bridge (HMB) v0.1 workspace.

Stdlib only. Runnable via: python3 -m unittest discover -s tests
Missing sibling-crate files FAIL clearly (main agent re-runs after parallel work).
"""
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATES = ["hmb-protocol", "hmb-sdk", "hmb-native"]
WORKSPACE_CRATES = ["hmb-protocol", "hmb-sdk"]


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
        for crate in WORKSPACE_CRATES:
            self.assertTrue(
                any(crate in m for m in members),
                f"workspace members {members!r} missing {crate}",
            )
        self.assertFalse(
            any("hmb-native" in m for m in members),
            f"hmb-native must stay out of the root workspace: {members!r}",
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

    def test_vendored_into_native_mod(self):
        vendored = read("crates/hmb-native/src/vendored/protocol.rs")
        for needle in ("PROTOCOL_VERSION", "hmb:core/v1", "BackendUnavailable"):
            self.assertIn(needle, vendored)

    def test_domain_strings(self):
        for needle in ("hmb:core/v1", "hmb:services.server/v1"):
            self.assertIn(needle, self.src)

    def test_error_variants(self):
        for needle in ("PermissionDenied", "BackendUnavailable"):
            self.assertIn(needle, self.src)
        self.assertIn("HmbError", self.src)


class TestSdk(unittest.TestCase):
    def test_transport_trait_and_has_capability(self):
        for rel in ("crates/hmb-sdk/src/lib.rs", "crates/hmb-native/src/vendored/sdk.rs"):
            src = read(rel)
            self.assertIn("trait Transport", src, rel)
            self.assertIn("fn has_capability", src, rel)


class TestNative(unittest.TestCase):
    def test_permission_policy_default_deny(self):
        src = read("crates/hmb-native/src/lib.rs")
        self.assertIn("PermissionPolicy", src)
        low = src.lower()
        self.assertTrue(
            "default" in low and "deny" in low,
            "hmb-native must contain default-deny comment/behavior strings",
        )
        self.assertIn("pub mod protocol;", src)
        self.assertIn("pub mod sdk;", src)
        self.assertNotIn('#[cfg(feature = "horizon")]', src)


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


class TestStandaloneNativeMod(unittest.TestCase):
    def test_native_mod_is_standalone_launcher_crate(self):
        text = read("crates/hmb-native/Cargo.toml")
        data = tomllib.loads(text)
        package = data["package"]
        self.assertEqual(package["name"], "mod-hmb")
        self.assertEqual(package["version"], "0.1.0")
        self.assertEqual(package["edition"], "2024")
        self.assertEqual(package["license"], "MIT")
        self.assertFalse(package.get("publish", True))
        self.assertNotIn(".workspace", text)
        self.assertNotIn("[features]", text)
        self.assertEqual(
            data["dependencies"]["horizon-mod-api"]["path"],
            ".horizon/sdk/api/crates/horizon-mod-api",
        )
        self.assertEqual(set(data["dependencies"]), {"horizon-mod-api"})
        self.assertFalse((ROOT / "crates/hmb-native/build.rs").exists())


if __name__ == "__main__":
    unittest.main()
