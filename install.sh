#!/usr/bin/env bash
# Build luabake and install it.
# Usage: ./install.sh              -> ~/.local/bin
#        PREFIX=/usr/local ./install.sh
#        (if that needs root, build first, then: sudo PREFIX=/usr/local ./install.sh)
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")"

PREFIX="${PREFIX:-$HOME/.local}"
BINDIR="$PREFIX/bin"
BIN="target/release/luabake"

if command -v cargo >/dev/null; then
    cargo build --release
elif [ -x "$BIN" ]; then
    echo "cargo not found, installing the existing build"
else
    echo "error: cargo not found, install Rust from https://rustup.rs" >&2
    exit 1
fi

install -Dm755 "$BIN" "$BINDIR/luabake"
echo "installed: $BINDIR/luabake"

case ":$PATH:" in
    *":$BINDIR:"*) ;;
    *) echo "add to PATH: export PATH=\"$BINDIR:\$PATH\"" ;;
esac
