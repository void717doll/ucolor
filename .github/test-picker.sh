#!/bin/sh
set -eu

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# X11 ignores clicks before the pointer grab. GTK can map its window
# anywhere on the virtual display, so click relative to its actual center.
pick() {
    phase=$1
    shift
    echo "Starting $phase picker"
    target/release/xcolor "$@" > "$work/$phase" &
    pid=$!
    attempts=0
    window=
    while kill -0 "$pid" 2>/dev/null; do
        if [ "$attempts" -ge 50 ]; then
            if [ "$phase" = gtk ] && [ -z "$window" ]; then
                echo "GTK picker window never appeared" >&2
            else
                echo "$phase picker did not finish after $attempts clicks" >&2
            fi
            kill "$pid" 2>/dev/null || true
            wait "$pid" || true
            exit 1
        fi
        attempts=$((attempts + 1))
        sleep 0.2
        kill -0 "$pid" 2>/dev/null || break
        if [ "$phase" = x11 ]; then
            xdotool mousemove 220 220 click 1
        else
            if [ -z "$window" ]; then
                window=$(xdotool search --onlyvisible --limit 1 --name '^UColor$') || continue
                geometry=$(xdotool getwindowgeometry --shell "$window")
                width=$(echo "$geometry" | sed -n 's/^WIDTH=//p')
                height=$(echo "$geometry" | sed -n 's/^HEIGHT=//p')
                echo "Found UColor window $window (${width}x${height})"
            fi
            xdotool mousemove --window "$window" "$((width / 2))" "$((height / 2))" click 1
        fi
    done
    wait "$pid"
    echo "Finished $phase picker"
}

unset WAYLAND_DISPLAY
export XDG_SESSION_TYPE=x11
xdotool mousemove 200 200
pick x11
grep -Eq '^#[0-9a-f]{6}$' "$work/x11"

# Exercise the real GTK UI with a known frame, without a compositor.
cat > "$work/grim" <<'PY'
#!/usr/bin/python3
import gi
gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf
import sys
image = GdkPixbuf.Pixbuf.new(GdkPixbuf.Colorspace.RGB, False, 8, 640, 480)
image.fill(0x12ab34ff)
sys.stdout.buffer.write(image.save_to_bufferv("png", [], [])[1])
PY
printf '#!/bin/sh\ncat > "$COPY_FILE"\n' > "$work/wl-copy"
chmod +x "$work/grim" "$work/wl-copy"
export PATH="$work:$PATH" COPY_FILE="$work/color" GDK_BACKEND=x11 WAYLAND_DISPLAY=wayland-test
UCOLOR_DEBUG=1 pick gtk -clipboard
test ! -s "$work/gtk"
printf '#12ab34' | cmp - "$COPY_FILE"
