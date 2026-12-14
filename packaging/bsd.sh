#!/bin/sh
set -eu

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
make install DESTDIR="$stage" PREFIX=
cp LICENSE "$stage/"
version=$("$stage/bin/ucolor" --version | awk '{print $2}')
test -n "$version"
mkdir -p dist
tar -czf "dist/ucolor-$version-$(uname -s)-$(uname -r)-$(uname -m).tar.gz" -C "$stage" .
