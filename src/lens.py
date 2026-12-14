"""Show the captured desktop and ask the shared Rust renderer for the lens."""

import subprocess
import sys
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_foreign("cairo")
from gi.repository import Gdk, GdkPixbuf, Gio, GLib, Gtk


def capture():
    try:
        png = subprocess.check_output(["grim", "-"], stderr=subprocess.DEVNULL)
        loader = GdkPixbuf.PixbufLoader.new_with_type("png")
        loader.write(png)
        loader.close()
        return loader.get_pixbuf()
    except (OSError, subprocess.CalledProcessError):
        pass
    result = request("Screenshot")
    file = Gio.File.new_for_uri(result["uri"])
    return GdkPixbuf.Pixbuf.new_from_stream(file.read(None), None)


size, sample = map(int, sys.argv[1:])
desktop_image = capture()
width, height = desktop_image.get_width(), desktop_image.get_height()
stride, channels = desktop_image.get_rowstride(), desktop_image.get_n_channels()
pixels = desktop_image.get_pixels()
window = Gtk.Window(title="UColor")
window.set_default_size(width, height)
window.fullscreen()
window.add_events(Gdk.EventMask.POINTER_MOTION_MASK | Gdk.EventMask.BUTTON_PRESS_MASK)
position = None
selected = None


def layout():
    w, h = window.get_allocated_width(), window.get_allocated_height()
    scale = min(w / width, h / height)
    return scale, (w - width * scale) / 2, (h - height * scale) / 2


def pixel(x, y):
    offset = min(height - 1, max(0, y)) * stride + min(width - 1, max(0, x)) * channels
    return pixels[offset:offset + 3]


def pointer_pixel(event):
    scale, left, top = layout()
    x, y = (event.x - left) / scale, (event.y - top) / scale
    return (int(x), int(y)) if 0 <= x < width and 0 <= y < height else None


def move(widget, event):
    global position
    position = pointer_pixel(event)
    widget.queue_draw()


def draw(widget, context):
    scale, left, top = layout()
    context.save()
    context.translate(left, top)
    context.scale(scale, scale)
    Gdk.cairo_set_source_pixbuf(context, desktop_image, 0, 0)
    context.paint()
    context.restore()
    if position is None:
        return
    x, y = position
    radius = sample // 2
    rgb = b"".join(pixel(i, j) for j in range(y-radius, y+radius+1)
                   for i in range(x-radius, x+radius+1))
    sys.stdout.buffer.write(b"S" + rgb)
    sys.stdout.buffer.flush()
    rgba = sys.stdin.buffer.read(size * size * 4)
    if len(rgba) != size * size * 4:
        Gtk.main_quit()
        return
    lens = GdkPixbuf.Pixbuf.new_from_bytes(GLib.Bytes.new(rgba), GdkPixbuf.Colorspace.RGB,
                                           True, 8, size, size, size * 4)
    Gdk.cairo_set_source_pixbuf(context, lens, left + x*scale - size//2, top + y*scale - size//2)
    context.paint()


def click(widget, event):
    global selected
    point = pointer_pixel(event)
    if event.button == 1 and point is not None:
        selected = pixel(*point)
    Gtk.main_quit()


window.connect("draw", draw)
window.connect("motion-notify-event", move)
window.connect("button-press-event", click)
window.connect("key-press-event", lambda _, e: Gtk.main_quit() if e.keyval == Gdk.KEY_Escape else False)
window.connect("destroy", lambda *_: Gtk.main_quit())
window.show_all()
window.get_window().set_cursor(Gdk.Cursor.new_for_display(window.get_display(), Gdk.CursorType.BLANK_CURSOR))
Gtk.main()
if selected is not None:
    sys.stdout.buffer.write(b"#" + selected.hex().encode("ascii"))
    sys.stdout.buffer.flush()
