#!/bin/sh
set -eu

# pkg retries failed transfers itself. Show progress during large downloads
# without imposing a deadline on a healthy transfer.
while sleep 30; do
    echo "FreeBSD package cache:"
    du -sh /var/cache/pkg || true
done &
monitor=$!
trap 'kill "$monitor" 2>/dev/null || true' EXIT

pkg install -y rust python3 pkgconf libX11 libxcb libXcursor
