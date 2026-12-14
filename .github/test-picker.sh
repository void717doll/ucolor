#!/bin/sh
set -eu

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
unset WAYLAND_DISPLAY
export XDG_SESSION_TYPE=x11
xdotool mousemove 200 200
target/release/xcolor > "$work/x11" &
pid=$!
sleep 1
xdotool mousemove 220 220 click 1
wait "$pid"
grep -Eq '^#[0-9a-f]{6}$' "$work/x11"

# Exercise the real GTK UI with a known frame, without a compositor.
cat > "$work/grim" <<'PY'
#!/usr/bin/python3
from gi.repository import GdkPixbuf
import sys
image = GdkPixbuf.Pixbuf.new(GdkPixbuf.Colorspace.RGB, False, 8, 640, 480)
image.fill(0x12ab34ff)
sys.stdout.buffer.write(image.save_to_bufferv("png", [], [])[1])
PY
printf '#!/bin/sh\ncat > "$COPY_FILE"\n' > "$work/wl-copy"
chmod +x "$work/grim" "$work/wl-copy"
export PATH="$work:$PATH" COPY_FILE="$work/color" GDK_BACKEND=x11 WAYLAND_DISPLAY=wayland-test
target/release/xcolor -clipboard > "$work/stdout" &
pid=$!
sleep 2
xdotool mousemove 300 300
sleep 1
xdotool click 1
wait "$pid"
test ! -s "$work/stdout"
printf '#12ab34' | cmp - "$COPY_FILE"
