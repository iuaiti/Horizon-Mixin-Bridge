#!/usr/bin/env python3
"""Pack crates/hmb-native into a .hmod (the official Horizon package format).

A .hmod is a flat ZIP whose root holds horizon-mod.toml. For a native code
mod the packer (horizon-mod-package, Package::directory_files) selects:
the manifest, Cargo.toml/Cargo.lock/build.rs, src/**/*.rs|toml, root
README/LICENSE-style files, icon.png, layouts.json, uses.json and
assets//data/ content -- skipping .git/, target/ and .horizon/.
This script mirrors that selection for the flat hmb-native mod folder,
using only the stdlib. Engine wiring (SPEC \u00a73) is still pending, so the
package is format-valid source, not yet a loadable functional bridge.

Usage: python3 scripts/pack_hmod.py [--out target/horizon-mod/hmb.hmod]
"""
import argparse
import sys
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MOD_DIR = ROOT / "crates" / "hmb-native"
NOT_PACKAGED = {".git", "target", ".horizon"}
ROOT_FILES = ("Cargo.toml", "Cargo.lock", "build.rs")
ROOT_PREFIXES = ("README", "LICENSE", "LICENCE", "COPYING", "NOTICE")


def selected_files(mod_dir):
    files = {}
    manifest = mod_dir / "horizon-mod.toml"
    if not manifest.is_file():
        raise SystemExit(f"missing manifest: {manifest}")
    files["horizon-mod.toml"] = manifest
    for p in sorted(mod_dir.iterdir()):
        if not p.is_file() or any(part in NOT_PACKAGED for part in p.parts):
            continue
        if p.name in ROOT_FILES or ("/" not in p.name and any(p.name.startswith(pre) for pre in ROOT_PREFIXES)):
            files[p.name] = p
    src = mod_dir / "src"
    if src.is_dir():
        for p in sorted(src.rglob("*")):
            if not p.is_file() or any(part in NOT_PACKAGED for part in p.parts):
                continue
            if p.suffix in (".rs", ".toml"):
                files[p.relative_to(mod_dir).as_posix()] = p
    return files


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--mod-dir", type=Path, default=MOD_DIR)
    ap.add_argument("--out", type=Path, default=ROOT / "target" / "horizon-mod" / "hmb.hmod")
    args = ap.parse_args()
    mod_dir = args.mod_dir.resolve()
    with (mod_dir / "horizon-mod.toml").open("rb") as f:
        manifest = tomllib.load(f)
    mod_id = manifest.get("id", "")
    if not mod_id:
        raise SystemExit("horizon-mod.toml: missing id")
    files = selected_files(mod_dir)
    out = args.out
    if out.name == "hmb.hmod" and manifest.get("id") != "hmb":
        out = out.with_name(f"{mod_id}.hmod")
    out.parent.mkdir(parents=True, exist_ok=True)
    partial = out.with_suffix(".hmod.partial")
    order = ["horizon-mod.toml"] + sorted(n for n in files if n != "horizon-mod.toml")
    with zipfile.ZipFile(partial, "w", zipfile.ZIP_DEFLATED) as z:
        for name in order:
            info = zipfile.ZipInfo(name)
            info.external_attr = 0o644 << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(info, files[name].read_bytes())
    with zipfile.ZipFile(partial) as z:
        names = z.namelist()
        assert names[0] == "horizon-mod.toml" and "Cargo.toml" in names, names
    partial.replace(out)
    print(f"Built {out} ({out.stat().st_size} bytes, {len(order)} entries)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
