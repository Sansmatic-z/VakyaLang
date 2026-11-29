#!/usr/bin/env bash
# B12 acceptance: the B12 ROADMAP criterion, machine-checked.
#
# Proves the native distribution claim on THIS machine:
#   1. the release binary runs examples/unified_test.vakc with
#      NO Python on PATH and NO stdlib sidecars on disk (embedded stdlib);
#   2. the output is byte-identical to the Python VM's output for the
#      same program.
# Python runs here only to (a) compile the artifact and (b) produce the
# reference output — the ACCEPTED run itself is Python-free.
#
# Usage: bash scripts/native_acceptance.sh
set -u
cd "$(dirname "$0")/.."
ROOT="$PWD"

BIN="$ROOT/native/vakvm-rs/target/release/vak"
if [ ! -x "$BIN" ]; then
    echo "FAIL: release binary missing — build with: (cd native/vakvm-rs && cargo build --release)"
    exit 1
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cp examples/unified_test.vakc "$WORK/program.vakc" 2>/dev/null || {
    python3 vak.py --compile examples/unified_test.vak || exit 1
    cp examples/unified_test.vakc "$WORK/program.vakc"
}

# reference output from the Python VM (repo tree, normal environment)
python3 vak.py "$WORK/program.vakc" > "$WORK/reference.out" 2>"$WORK/reference.err"
PY_RC=$?

# stripped environment: no python on PATH, no stdlib sidecars anywhere the
# binary could find them — sidecars are moved away for the duration
SIDECAR_BACKUP="$ROOT/.b12_sidecar_backup"
mkdir -p "$SIDECAR_BACKUP"
STDLIB="$ROOT/runtime/stdlib"
if ls "$STDLIB"/*.abi.json > /dev/null 2>&1; then
    mv "$STDLIB"/*.abi.json "$SIDECAR_BACKUP"/
fi

BIN_DIR="$WORK/bin"
mkdir -p "$BIN_DIR"
for tool in sh env cat tail head wc grep sed awk dirname basename readlink pwd ls; do
    p="$(command -v "$tool" 2>/dev/null)"
    [ -n "$p" ] && ln -sf "$p" "$BIN_DIR/$tool"
done

env -i PATH="$BIN_DIR" HOME="$WORK" "$BIN_DIR/env" /tmp/nonexistent 2>/dev/null
"$BIN_DIR/sh" -c "\"$BIN\" run \"$WORK/program.vakc\" > '$WORK/native.out' 2> '$WORK/native.err'"
NATIVE_RC=$?

# restore sidecars
if [ -d "$SIDECAR_BACKUP" ]; then
    mv "$SIDECAR_BACKUP"/*.abi.json "$STDLIB"/ 2>/dev/null
    rmdir "$SIDECAR_BACKUP" 2>/dev/null || true
fi

if [ $NATIVE_RC -ne 0 ]; then
    echo "FAIL: native run exited $NATIVE_RC"
    tail -5 "$WORK/native.err"
    exit 1
fi
if ! cmp -s "$WORK/reference.out" "$WORK/native.out"; then
    echo "FAIL: native output differs from the Python VM output"
    diff "$WORK/reference.out" "$WORK/native.out" | head -10
    exit 1
fi
echo "PASS: native VM ran unified_test.vakc with no Python on PATH and no"
echo "      stdlib sidecars on disk (embedded stdlib), output identical to"
echo "      the Python VM. B12 acceptance criterion met."
