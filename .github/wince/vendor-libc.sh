#!/bin/sh
# Vendor the libc crate (with the WinCE module) into library/libc of a
# rust checkout, for the [patch.crates-io] entry in library/Cargo.toml.
#
# Usage: vendor-libc.sh <rust-checkout-dir> [libc-version]
# The wince patch next to this script (02-libc-crate-wince.patch) must
# match the libc version std depends on (0.2.189 for rust 1.100.1;
# check library/std/Cargo.toml when bumping rust).
set -eu

RUST_DIR=${1:?usage: vendor-libc.sh <rust-checkout-dir> [libc-version]}
# Absolutize before cd-ing into the work dir ("." broke the final cp).
RUST_DIR=$(CDPATH= cd -- "$RUST_DIR" && pwd)
LIBC_VER=${2:-0.2.189}
SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
PATCH="$SCRIPT_DIR/02-libc-crate-wince.patch"

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# Fetch the pristine crate from crates.io.
curl -fsSL "https://crates.io/api/v1/crates/libc/$LIBC_VER/download" \
    -o "$WORK/libc.crate"
mkdir "$WORK/src"
tar -xzf "$WORK/libc.crate" -C "$WORK/src" --strip-components=1

# Apply the WinCE definitions.
cd "$WORK/src"
git init -q .
git apply "$PATCH"
rm -rf .git

# Place it where library/Cargo.toml expects it. The crate tarball's
# checksum file is not wanted in-tree.
rm -f .cargo-checksum.json
# Host std build compiles this libc for x86_64 too, where 0.2.189
# trips the repeated_reprs lint and bootstrap denies warnings.
python3 - <<'PYEOF'
import pathlib
f = pathlib.Path("src/lib.rs")
f.write_text("#![allow(repeated_reprs)]\n" + f.read_text())
PYEOF
rm -rf "$RUST_DIR/library/libc"
mkdir -p "$RUST_DIR/library/libc"
cp -R . "$RUST_DIR/library/libc/"

echo "vendored libc $LIBC_VER (+wince) into $RUST_DIR/library/libc"
