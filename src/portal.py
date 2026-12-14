"""Ask the desktop to sample a pixel. An empty result means cancellation."""

import sys
from gi.repository import Gio, GLib

desktop = "org.freedesktop.portal.Desktop"
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
loop = GLib.MainLoop()
reply = None
handle = None


def receive(connection, sender, path, interface, signal, parameters, *unused):
    global reply
    if path == handle:
        reply = parameters
        loop.quit()


# Subscribe before calling PickColor so even an immediate response is queued.
bus.signal_subscribe(desktop, "org.freedesktop.portal.Request", "Response",
                     None, None, Gio.DBusSignalFlags.NONE, receive)


def request(method):
    global handle, reply
    handle, = bus.call_sync(
        desktop, "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Screenshot", method,
        GLib.Variant("(sa{sv})", ("", {})), GLib.VariantType.new("(o)"),
        Gio.DBusCallFlags.NONE, -1, None
    ).unpack()
    Gio.bus_watch_name_on_connection(bus, desktop, Gio.BusNameWatcherFlags.NONE,
                                     None, lambda *_: loop.quit())
    loop.run()
    if reply is None:
        sys.exit("Desktop portal disconnected")
    status, results = reply.unpack()
    if status == 1:
        sys.exit(0)
    if status != 0:
        sys.exit("Desktop portal request failed")
    return results


if len(sys.argv) == 1:
    results = request("PickColor")
    rgb = bytes(int(value * 255 + 0.5) for value in results["color"])
    print("#" + rgb.hex())
