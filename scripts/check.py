#!/usr/bin/env python3
"""Single entrypoint: Cargo workspace validation + both unittest suites.

Usage: python3 scripts/check.py
Exit 0 only if Cargo parse/member paths and all unittests pass. Stdlib only.
"""
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def check_workspace():
    cargo = ROOT / "Cargo.toml"
    if not cargo.is_file():
        return [f"missing workspace Cargo.toml: {cargo}"]
    try:
        with cargo.open("rb") as f:
            data = tomllib.load(f)
    except Exception as e:
        return [f"Cargo.toml parse failed: {e}"]
    errors = []
    members = data.get("workspace", {}).get("members", [])
    if not members:
        errors.append("Cargo.toml: workspace.members is empty/missing")
    for m in members:
        if "*" in m:
            if not sorted(ROOT.glob(m)):
                errors.append(f"workspace member glob matches nothing: {m}")
            continue
        if not (ROOT / m).exists():
            errors.append(f"workspace member path missing on disk: {m}")
    return errors


def run_suite(label, rel):
    print(f"\n=== {label}: {rel} -v ===")
    proc = subprocess.run([sys.executable, rel, "-v"], cwd=ROOT)
    status = "PASS" if proc.returncode == 0 else "FAIL"
    print(f"=== {label}: {status} (exit {proc.returncode}) ===")
    return proc.returncode == 0


def main():
    ok = True
    errors = check_workspace()
    print("=== workspace Cargo.toml ===")
    if errors:
        ok = False
        for e in errors:
            print(f"FAIL: {e}")
    else:
        print("PASS: Cargo.toml parses and every member path exists")
    for label, rel in (("test_structure", "tests/test_structure.py"),
                       ("test_spec_consistency", "tests/test_spec_consistency.py"),
                       ("test_hmod_pack", "tests/test_hmod_pack.py"),
                       ("test_vendored_sync", "tests/test_vendored_sync.py")):
        if not (ROOT / rel).is_file():
            print(f"=== {label}: FAIL (missing {rel}) ===")
            ok = False
            continue
        if not run_suite(label, rel):
            ok = False
    print(f"\nOVERALL: {'PASS' if ok else 'FAIL'}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
