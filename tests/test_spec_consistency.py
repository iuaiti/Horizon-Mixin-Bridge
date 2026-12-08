"""SPEC.md consistency checks for HMB v0.1. Stdlib only."""
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROADMAP_DOMAINS = [
    "hmb:core/v1",
    "hmb:services.server/v1",
    "hmb:services.client/v1",
    "hmb:entity_part/v1",
]


def read(rel):
    p = ROOT / rel
    return p.read_text(encoding="utf-8", errors="ignore") if p.is_file() else None


class TestSpecExistsAndMentions(unittest.TestCase):
    def test_spec_exists(self):
        self.assertTrue((ROOT / "SPEC.md").is_file(), "SPEC.md missing")

    def test_spec_required_mentions(self):
        text = read("SPEC.md")
        self.assertIsNotNone(text, "SPEC.md missing")
        for needle in ("session_epoch", "hmb:audio.mic/v1", "hmb:net.udp/v1", "AtomicBool"):
            self.assertTrue(needle in text, f"SPEC.md must mention {needle!r}")
        low = text.lower()
        self.assertTrue(
            "fast-path" in low or "fast path" in low,
            "SPEC.md must mention AtomicBool fast-path (or fast path)",
        )


class TestRoadmapDomainsInProtocol(unittest.TestCase):
    def test_roadmap_domains_in_protocol(self):
        proto = read("crates/hmb-protocol/src/lib.rs")
        if proto is None:
            self.skipTest("crates/hmb-protocol/src/lib.rs absent yet (sibling subagent pending)")
        spec = read("SPEC.md") or ""
        start = spec.lower().find("roadmap")
        section = spec[start:start + 6000] if start != -1 else spec
        for domain in ROADMAP_DOMAINS:
            if domain in section:
                self.assertIn(domain, proto, f"{domain} in SPEC roadmap but missing from hmb-protocol lib.rs")


if __name__ == "__main__":
    unittest.main()
