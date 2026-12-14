#!/usr/bin/env bash
set -euo pipefail

sudo dpkg --add-architecture i386
packages=(gcc-multilib python3 libx11-dev:i386 libx11-xcb-dev:i386 libxcb1-dev:i386
          libxcursor-dev:i386 dpkg-dev rpm rpm2cpio cpio)
# Jammy runners already provide pkg-config through pkgconf.
command -v pkg-config >/dev/null || packages+=(pkg-config)

apt=(sudo apt-get -o Acquire::Retries=2 -o Acquire::http::Timeout=30
     -o Acquire::https::Timeout=30 -o APT::Update::Error-Mode=any)
download() {
    "${apt[@]}" update &&
        "${apt[@]}" install -y --no-install-recommends --download-only "${packages[@]}"
}

# A stalled mirror must not cause a retry in the middle of a dpkg transaction.
if ! download; then
    echo "Retrying i386 downloads from the Ubuntu archive"
    sources=$(mktemp)
    trap 'rm -f "$sources"' EXIT
    for suite in jammy jammy-updates jammy-security; do
        echo "deb https://archive.ubuntu.com/ubuntu $suite main restricted universe multiverse"
    done > "$sources"
    apt+=(-o "Dir::Etc::sourcelist=$sources" -o Dir::Etc::sourceparts=-)
    download
fi
"${apt[@]}" install -y --no-install-recommends --no-download "${packages[@]}"
