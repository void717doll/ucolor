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
        if [ "$phase" = escape ]; then
            xdotool key Escape
        elif [ "$phase" != gtk ]; then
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

# Read the same pixel from the X11 selection after the picker has exited.
pick x11-clipboard -clipboard
test ! -s "$work/x11-clipboard"
timeout 5 xclip -selection clipboard -out -target UTF8_STRING > "$work/selection"
printf '%s' "$(cat "$work/x11")" | cmp - "$work/selection"

# Escape dismisses only the picker and leaves the previous selection intact.
pick escape -clipboard
test ! -s "$work/escape"
# This private bus has no panel host. Tray mode should open a single picker.
pick escape --tray
test ! -s "$work/escape"
timeout 5 xclip -selection clipboard -out -target UTF8_STRING | cmp - "$work/selection"

# Exercise the real GTK UI with a known frame, without a compositor.
cat > "$work/grim" <<'SH'
#!/bin/sh
# A 640x480 PNG filled with #12ab34.
base64 -d <<'PNG'
iVBORw0KGgoAAAANSUhEUgAAAoAAAAHgAQMAAAAPH06nAAAAA1BMVEUSqzTUn9tT
AAAAPUlEQVR4nO3BAQ0AAADCoPdPbQ43oAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA
AAAAAAAAAAAAAAAAAADgzwCX4AAB9Dl2RwAAAABJRU5ErkJggg==
PNG
SH
printf '#!/bin/sh\ncat > "$COPY_FILE"\n' > "$work/wl-copy"
chmod +x "$work/grim" "$work/wl-copy"
export PATH="$work:$PATH" COPY_FILE="$work/color" GDK_BACKEND=x11 WAYLAND_DISPLAY=wayland-test
UCOLOR_DEBUG=1 pick gtk -clipboard
test ! -s "$work/gtk"
printf '#12ab34' | cmp - "$COPY_FILE"

# Without a display or session bus the last fallback still uses the same
# formatter and clipboard path. A cancelled pick must leave the clipboard alone.
cat > "$work/hyprpicker" <<'SHIM'
#!/bin/sh
printf '%s' "$PICK"
SHIM
chmod +x "$work/hyprpicker"
export DISPLAY= DBUS_SESSION_BUS_ADDRESS="unix:path=$work/missing"
PICK='#12ab34' target/release/xcolor -n -f rgb > "$work/rgb"
printf 'rgb(18, 171, 52)' | cmp - "$work/rgb"
PICK='' target/release/xcolor -clipboard > "$work/cancel"
test ! -s "$work/cancel"
printf '#12ab34' | cmp - "$COPY_FILE"
