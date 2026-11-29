#!/usr/bin/env python3
"""B10: refresh runtime/stdlib/*.abi.json + the embedded-stdlib Rust map.

Python runs ONCE on the BUILD machine. The resulting artifacts
(runtime/stdlib/*.abi.json + native/vakvm-rs/src/embedded_stdlib.rs) are
committed, so the native VM binary resolves the full 60-module stdlib at
runtime with no Python anywhere on the target machine.

Usage: python scripts/export_stdlib_abi.py
"""

import json
import subprocess
import sys
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[1]
STDLIB = PROJECT_ROOT / "runtime" / "stdlib"
EMBEDDED_RS = PROJECT_ROOT / "native" / "vakvm-rs" / "src" / "embedded_stdlib.rs"
EXPORTER = PROJECT_ROOT / "runtime" / "export_abi.py"


def main() -> int:
    sources = sorted(STDLIB.glob("*.vak"))
    if not sources:
        print(f"no .vak modules found under {STDLIB}", file=sys.stderr)
        return 1

    exported = []
    for src_path in sources:
        name = src_path.stem
        abi_path = STDLIB / f"{name}.abi.json"
        result = subprocess.run(
            [sys.executable, str(EXPORTER), str(src_path), "-o", str(abi_path)],
            cwd=PROJECT_ROOT,
            capture_output=True,
            text=True,
        )
        if result.returncode != 0 or not abi_path.exists():
            print(f"FAIL {name}: {result.stderr[-200:] or result.stdout[-200:]}", file=sys.stderr)
            return 1
        exported.append((name, abi_path.name))

    lines = [
        "//! B10: the runtime/stdlib modules embedded at compile time.",
        "//!",
        "//! Generated file - refresh with scripts/export_stdlib_abi.py (Python runs",
        "//! ONCE on the build machine; the resulting binary needs no Python at",
        "//! runtime). Each entry is the module's JSON-ABI envelope byte string; the",
        "//! import machinery falls back to these when no on-disk sidecar exists, so",
        "//! a Python-free machine still resolves आयात for the full stdlib.",
        "",
        "/// module name → embedded JSON-ABI envelope text",
        "pub fn embedded_module(name: &str) -> Option<&'static str> {",
        "    match name {",
    ]
    for name, fname in exported:
        lines.append(
            f'        "{name}" => Some(include_str!("../../../runtime/stdlib/{fname}")),'
        )
    lines.append("        _ => None,")
    lines.append("    }")
    lines.append("}")
    EMBEDDED_RS.write_text("\n".join(lines) + "\n", encoding="utf-8")

    print(f"exported {len(exported)} stdlib ABIs; embedded map refreshed ({EMBEDDED_RS})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
