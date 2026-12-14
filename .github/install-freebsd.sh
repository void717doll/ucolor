#!/bin/sh
set -eu
set -- rust python3 pkgconf libX11 libxcb libXcursor

# Report progress even when pkg is quiet during a large Rust download.
progress() {
    while sleep 30; do
        echo "FreeBSD package cache:"
        du -sh /var/cache/pkg || true
    done
}
progress &
monitor=$!
trap 'kill "$monitor" 2>/dev/null || true' EXIT

# Retry only downloads. Keep completed packages in the VM's cache.
if ! timeout -k 15 360 pkg fetch -dy "$@"; then
    echo "FreeBSD download failed or timed out. Retrying over IPv4." >&2
    timeout -k 15 360 pkg -4 fetch -dy "$@"
fi

echo "Installing FreeBSD packages"
pkg install -Uy "$@"
