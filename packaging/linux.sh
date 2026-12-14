#!/usr/bin/env bash
set -euo pipefail

format=${1:-package}
case "$format" in
    package|tarball|deb|rpm) ;;
    *) echo "Usage: $0 [package|tarball|deb|rpm]" >&2; exit 2 ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export stage="$work/stage"
make install PREFIX=/usr DESTDIR="$stage"
strip "$stage/usr/bin/xcolor"
version=$("$stage/usr/bin/ucolor" --version | awk '{print $2}')
test -n "$version"
install -D -m644 LICENSE "$stage/usr/share/doc/ucolor/copyright"
mkdir -p dist

# The i686 Cargo build runs on an x86_64 host. Package tools otherwise
# infer the host architecture independently of the executable.
machine=$(uname -m)
rpm_flags=(-bb --define "_topdir $work/rpm")
if [[ ${CARGO_BUILD_TARGET:-} == i686-unknown-linux-gnu ]]; then
    machine=i686
    export DEB_HOST_ARCH=i386
    rpm_flags+=(--target i686)
fi

if [[ $format == package || $format == tarball ]]; then
    tar --owner=0 --group=0 -C "$stage" -czf "dist/ucolor-$version-linux-$machine.tar.gz" usr
fi

if [[ $format == package || $format == deb ]]; then
    arch=${DEB_HOST_ARCH:-$(dpkg-architecture -qDEB_HOST_ARCH)}
    mkdir "$work/debian" "$stage/DEBIAN"
    printf 'Source: ucolor\n\nPackage: ucolor\nArchitecture: any\n' > "$work/debian/control"
    deps=$(cd "$work" && dpkg-shlibdeps -O "$stage/usr/bin/xcolor")
    cat > "$stage/DEBIAN/control" <<CONTROL
Package: ucolor
Version: $version-1
Architecture: $arch
Maintainer: ucolor contributors <void717doll@users.noreply.github.com>
Section: graphics
Priority: optional
Conflicts: xcolor
Depends: ${deps#shlibs:Depends=}, libgtk-3-0t64 | libgtk-3-0, xdg-desktop-portal, wl-clipboard
Description: Pick screen colors on X11 or Wayland
 Print the selected color or copy it to the clipboard.
CONTROL
    dpkg-deb --root-owner-group --build "$stage" dist/
fi

if [[ $format == package || $format == rpm ]]; then
    cat > "$work/ucolor.spec" <<SPEC
Name: ucolor
Version: $version
Release: 1
Summary: Pick screen colors on X11 or Wayland
License: MIT
Conflicts: xcolor
Requires: gtk3, xdg-desktop-portal, wl-clipboard

%description
Print the selected color or copy it to the clipboard.

%install
mkdir -p "%{buildroot}"
cp -a "\$stage/usr" "%{buildroot}/"

%files
%license /usr/share/doc/ucolor/copyright
/usr/bin/[ux]color
/usr/share/man/man1/ucolor.1*
/usr/share/applications/ucolor.desktop
/usr/share/icons/hicolor/scalable/apps/ucolor.svg
/usr/share/icons/hicolor/scalable/apps/ucolor-tray.svg
/usr/share/icons/hicolor/*/apps/xcolor.png
SPEC
    rpmbuild "${rpm_flags[@]}" "$work/ucolor.spec"
    cp "$work"/rpm/RPMS/*/*.rpm dist/
fi
