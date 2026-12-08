#!/usr/bin/env python3
"""Regenerate vendored protocol/sdk copies from the reference crates.

The standalone `mod-hmb` crate cannot take workspace deps, so the
protocol/SDK surface is vendored. Run from the repo root:

    python3 scripts/sync_vendored.py            # rewrite vendored copies
    python3 scripts/sync_vendored.py --check    # fail if copies drifted
"""
from __future__ import annotations
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

def transform(text: str) -> str:
    text = text.replace("use hmb_protocol::", "use crate::protocol::")
    text = text.replace("hmb_protocol::", "crate::protocol::")
    text = text.replace(
        "    pub mod server {\n        use super::super::*;",
        "    pub mod server {\n        use crate::protocol::{domain, op, Result, WireDecode};\n        use crate::sdk::{Transport, ServerHostWitness};",
    )
    text = text.replace(
        "    pub mod client {\n        use super::super::*;",
        "    pub mod client {\n        use crate::protocol::{domain, op, Result, WireDecode};\n        use crate::sdk::{Transport, ClientHostWitness};",
    )
    return text

def expected() -> dict[Path, str]:
    return {
        ROOT / "crates/hmb-native/src/vendored/protocol.rs": transform(
            (ROOT / "crates/hmb-protocol/src/lib.rs").read_text(encoding="utf-8")
        ),
        ROOT / "crates/hmb-native/src/vendored/sdk.rs": transform(
            (ROOT / "crates/hmb-sdk/src/lib.rs").read_text(encoding="utf-8")
        ),
    }

def main() -> int:
    check = "--check" in sys.argv
    ok = True
    for path, text in expected().items():
        if check:
            if not path.exists() or path.read_text(encoding="utf-8") != text:
                print(f"DRIFT: {path.relative_to(ROOT)} differs from its crate source")
                ok = False
            else:
                print(f"PASS: {path.relative_to(ROOT)} matches crate source")
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
            print(f"WROTE: {path.relative_to(ROOT)}")
    return 0 if ok else 1

if __name__ == "__main__":
    raise SystemExit(main())
