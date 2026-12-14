#!/bin/sh
set -eu

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export PATH="/usr/local/bin:/usr/pkg/bin:$PATH"
export PKG_CONFIG_PATH="/usr/X11R6/lib/pkgconfig:/usr/X11R7/lib/pkgconfig:/usr/local/libdata/pkgconfig:/usr/pkg/lib/pkgconfig"
export CARGO_TARGET_DIR="$work/target"
# Keep the VM's build cache out of the workspace synced back to the runner.
mkdir -p "$CARGO_TARGET_DIR"
ln -s "$CARGO_TARGET_DIR" target
if ! command -v python3 >/dev/null; then
    for python in /usr/local/bin/python3.[0-9][0-9] /usr/pkg/bin/python3.[0-9][0-9]; do
        if [ -x "$python" ]; then
            ln -s "$python" "$work/python3"
            export PATH="$work:$PATH"
            break
        fi
    done
fi
set -x
python3 --version
pkg-config --print-errors --modversion x11 xcursor
pkg-config --libs x11 xcursor
cargo --version
cargo test --locked
make package CARGO_FLAGS=--locked
tar -xzf dist/*.tar.gz -C "$work"
"$work/bin/ucolor" --version
cp "$work/bin/xcolor" "dist/ucolor-$(uname -s)-$(uname -r)-$(uname -m)"
"$work/bin/xcolor" --help | grep -q -- -clipboard
test -f "$work/share/applications/ucolor.desktop"
test -f "$work/share/icons/hicolor/scalable/apps/ucolor.svg"
test -f "$work/share/man/man1/ucolor.1" || test -f "$work/man/man1/ucolor.1"
