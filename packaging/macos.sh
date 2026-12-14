#!/usr/bin/env bash
set -euo pipefail

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
binary=target/release/xcolor
minimum=$(xcrun vtool -show-build "$binary" | awk '$1 == "minos" { print $2 }')
test -n "$minimum"
arch=$(lipo -archs "$binary")
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
name="ucolor-$version-macos-${arch// /-}"
stage="$work/$name"
app="$stage/UColor.app"
icons="$work/ucolor.iconset"
mkdir -p dist "$app/Contents/MacOS" "$app/Contents/Resources" "$icons"
install -m755 "$binary" "$stage/xcolor"
ln -s xcolor "$stage/ucolor"
cp LICENSE man/ucolor.1 "$stage/"
cp "$stage/xcolor" "$app/Contents/MacOS/ucolor"

# AppKit reads SVG on systems where sips only accepts bitmap images.
clang -framework AppKit -x objective-c -o "$work/render" - <<'OBJC'
#import <AppKit/AppKit.h>
int main(int argc, char **argv) {
    NSImage *image = [[NSImage alloc] initWithContentsOfFile:@(argv[1])];
    NSBitmapImageRep *bitmap = [NSBitmapImageRep imageRepWithData:image.TIFFRepresentation];
    NSData *png = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
    return ![png writeToFile:@(argv[2]) atomically:YES];
}
OBJC
"$work/render" extra/icons/ucolor.svg "$work/icon.png"
"$work/render" extra/icons/ucolor-tray.svg "$app/Contents/Resources/ucolor-tray.png"
for size in 16 32 128 256 512; do
    sips -Z "$size" "$work/icon.png" --out "$icons/icon_${size}x${size}.png" >/dev/null
    sips -Z "$((2 * size))" "$work/icon.png" --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/ucolor.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>UColor</string>
    <key>CFBundleExecutable</key><string>ucolor</string>
    <key>CFBundleIdentifier</key><string>com.github.void717doll.ucolor</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleIconFile</key><string>ucolor.icns</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>$minimum</string>
    <key>LSUIElement</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --keepParent "$stage" "dist/$name.zip"

root="$work/root"
mkdir -p "$root/Applications" "$root/usr/local/bin" "$root/usr/local/share/man/man1" "$root/usr/local/share/doc/ucolor"
ditto "$app" "$root/Applications/UColor.app"
install -m755 "$binary" "$root/usr/local/bin/ucolor"
ln -s ucolor "$root/usr/local/bin/xcolor"
install -m644 man/ucolor.1 "$root/usr/local/share/man/man1/ucolor.1"
install -m644 LICENSE "$root/usr/local/share/doc/ucolor/LICENSE"
pkgbuild --root "$root" --identifier com.github.void717doll.ucolor \
    --version "$version" --install-location / "dist/$name.pkg"
