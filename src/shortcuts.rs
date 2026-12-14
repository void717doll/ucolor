//! The tray owns the shortcut. A one-shot CLI pick never registers one.
use super::*;
use std::cell::{Cell, RefCell};
use std::ffi::CString;

fn x11() -> Result<()> {
    use xcb::xproto::*;
    let (conn, screen) = xcb::Connection::connect(None)?;
    let setup = conn.get_setup();
    let root = setup
        .roots()
        .nth(screen as usize)
        .ok_or_else(|| anyhow::anyhow!("No X11 screen"))?
        .root();
    let first = setup.min_keycode();
    let map = get_keyboard_mapping(&conn, first, setup.max_keycode() - first + 1).get_reply()?;
    let offset = map
        .keysyms()
        .chunks_exact(map.keysyms_per_keycode() as usize)
        .position(|symbols| symbols.contains(&(b'k' as u32)))
        .ok_or_else(|| anyhow::anyhow!("No K key in the keyboard layout"))?;
    let key = first + offset as u8;
    // Caps Lock and Num Lock must not change the shortcut.
    for locks in [0, MOD_MASK_LOCK, MOD_MASK_2, MOD_MASK_LOCK | MOD_MASK_2] {
        grab_key_checked(
            &conn,
            false,
            root,
            (MOD_MASK_4 | MOD_MASK_SHIFT | locks) as u16,
            key,
            GRAB_MODE_ASYNC as u8,
            GRAB_MODE_ASYNC as u8,
        )
        .request_check()?;
    }
    // Wait for the passive grab to end before the picker grabs the keyboard.
    while let Some(event) = conn.wait_for_event() {
        if event.response_type() == KEY_RELEASE {
            let release: &KeyReleaseEvent = unsafe { xcb::base::cast_event(&event) };
            if release.detail() == key {
                super::super::start_pick();
            }
        }
    }
    Ok(())
}

const PORTAL: Str = c!("org.freedesktop.portal.Desktop");
const INTERFACE: Str = c!("org.freedesktop.portal.GlobalShortcuts");
const CREATE: Str = c!("({'session_handle_token': <'ucolor'>},)");
const BIND: Str = c!("(%o, [('pick', {'description': <'Pick a color'>, 'preferred_trigger': <'LOGO+SHIFT+k'>})], '', @a{sv} {})");

#[derive(Default)]
pub(super) struct Bindings {
    signals: Cell<[u32; 2]>,
    request: RefCell<Option<CString>>,
    session: RefCell<Option<CString>>,
}

impl Bindings {
    pub(super) unsafe fn disconnect(&self, tray: &Tray) {
        for id in self.signals.take() {
            if id != 0 {
                (tray.gio.g_dbus_connection_signal_unsubscribe)(tray.bus, id);
            }
        }
    }
}

pub(super) unsafe fn register(tray: &Tray) {
    if !crate::wayland::active() {
        if let Err(error) = std::thread::Builder::new().spawn(|| {
            if let Err(error) = x11() {
                eprintln!("Could not register Super+Shift+K: {}", error);
            }
        }) {
            eprintln!("Could not start the shortcut listener: {}", error);
        }
        return;
    }
    let subscribe = |interface, signal| {
        (tray.gio.g_dbus_connection_signal_subscribe)(
            tray.bus,
            PORTAL,
            interface,
            signal,
            null(),
            null(),
            0,
            received,
            tray as *const Tray as Ptr,
            null_mut(),
        )
    };
    tray.shortcuts.signals.set([
        subscribe(c!("org.freedesktop.portal.Request"), c!("Response")),
        subscribe(INTERFACE, c!("Activated")),
    ]);
    request(
        tray,
        c!("CreateSession"),
        (tray.gio.g_variant_new_parsed)(CREATE),
    );
}

// Only the request path is synchronous. The portal reports user approval
// asynchronously through Response, so the tray can still handle clicks.
unsafe fn request(tray: &Tray, method: Str, args: Ptr) {
    let gio = tray.gio;
    let reply = (gio.g_dbus_connection_call_sync)(
        tray.bus,
        PORTAL,
        c!("/org/freedesktop/portal/desktop"),
        INTERFACE,
        method,
        args,
        c!("(o)"),
        0,
        3000,
        null_mut(),
        null_mut(),
    );
    if reply.is_null() {
        eprintln!("GlobalShortcuts portal unavailable for Super+Shift+K");
        tray.shortcuts.disconnect(tray);
        return;
    }
    let mut path: Str = null();
    (gio.g_variant_get_child)(reply, 0, c!("&o"), &mut path as *mut Str);
    tray.shortcuts
        .request
        .replace(Some(CStr::from_ptr(path).to_owned()));
    (gio.g_variant_unref)(reply);
}

unsafe extern "C" fn received(
    _: Ptr,
    _: Str,
    path: Str,
    _: Str,
    signal: Str,
    args: Ptr,
    data: Ptr,
) {
    let tray = &*data.cast::<Tray>();
    let gio = tray.gio;
    let state = &tray.shortcuts;
    if CStr::from_ptr(signal).to_bytes() == b"Activated" {
        if (gio.g_variant_is_of_type)(args, c!("(osta{sv})")) == 0 {
            return;
        }
        let mut handle: Str = null();
        let mut id: Str = null();
        (gio.g_variant_get_child)(args, 0, c!("&o"), &mut handle as *mut Str);
        (gio.g_variant_get_child)(args, 1, c!("&s"), &mut id as *mut Str);
        if state.session.borrow().as_deref() == Some(CStr::from_ptr(handle))
            && CStr::from_ptr(id).to_bytes() == b"pick"
        {
            super::super::start_pick();
        }
        return;
    }
    if state.request.borrow().as_deref() != Some(CStr::from_ptr(path))
        || (gio.g_variant_is_of_type)(args, c!("(ua{sv})")) == 0
    {
        return;
    }
    state.request.take();
    let mut status = 0u32;
    (gio.g_variant_get_child)(args, 0, c!("u"), &mut status as *mut u32);
    if status != 0 {
        tray.shortcuts.disconnect(tray);
        eprintln!("Global shortcut request declined or unavailable");
    } else if state.session.borrow().is_none() {
        let fields = (gio.g_variant_get_child_value)(args, 1);
        let mut handle: Str = null();
        for format in [c!("&s"), c!("&o")] {
            if (gio.g_variant_lookup)(
                fields,
                c!("session_handle"),
                format,
                &mut handle as *mut Str,
            ) != 0
            {
                state
                    .session
                    .replace(Some(CStr::from_ptr(handle).to_owned()));
                request(
                    tray,
                    c!("BindShortcuts"),
                    (gio.g_variant_new_parsed)(BIND, handle),
                );
                break;
            }
        }
        (gio.g_variant_unref)(fields);
    }
}

#[test]
fn portal_messages() {
    let gio = match Gio::load() {
        Ok(gio) => gio,
        Err(_) => return, // GIO is optional on X11.
    };
    unsafe {
        for (value, signature) in [
            ((gio.g_variant_new_parsed)(CREATE), c!("(a{sv})")),
            (
                (gio.g_variant_new_parsed)(BIND, c!("/session")),
                c!("(oa(sa{sv})sa{sv})"),
            ),
        ] {
            assert_ne!((gio.g_variant_is_of_type)(value, signature), 0);
            (gio.g_variant_unref)(value);
        }
    }
}
