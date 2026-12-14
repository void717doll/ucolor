//! Native org.freedesktop.portal.Screenshot requests over GIO.

use crate::color::ARGB;
use crate::library::Library;
use anyhow::{anyhow, ensure, Context, Result};
use std::ffi::{CStr, OsStr};
use std::os::raw::{c_char, c_int, c_uint, c_void};
use std::os::unix::ffi::OsStrExt;
use std::ptr::{null, null_mut};

type Ptr = *mut c_void;
type Str = *const c_char;
type Signal = unsafe extern "C" fn(Ptr, Str, Str, Str, Str, Ptr, Ptr);
type Vanished = unsafe extern "C" fn(Ptr, Str, Ptr);
type Timeout = unsafe extern "C" fn(Ptr) -> c_int;

#[repr(C)]
struct GError {
    domain: c_uint,
    code: c_int,
    message: Str,
}

macro_rules! c {
    ($s:literal) => {
        concat!($s, "\0").as_ptr() as Str
    };
}

const DESKTOP: Str = c!("org.freedesktop.portal.Desktop");
const REQUEST: Str = c!("org.freedesktop.portal.Request");

macro_rules! gio {
    ($($name:ident: $ty:ty),* $(,)?) => {
        struct Gio { $($name: $ty,)* }
        impl Gio {
            fn load() -> Result<Self> {
                let lib = Library::open(&["libgio-2.0.so.0", "libgio-2.0.so"])?;
                unsafe { Ok(Self { $($name: lib.symbol::<$ty>(stringify!($name))?,)* }) }
            }
        }
    };
}

gio! {
    g_bus_get_sync: unsafe extern "C" fn(c_int, Ptr, *mut *mut GError) -> Ptr,
    g_dbus_connection_set_exit_on_close: unsafe extern "C" fn(Ptr, c_int),
    g_dbus_connection_call_sync: unsafe extern "C" fn(Ptr, Str, Str, Str, Str, Ptr, Str, c_int, c_int, Ptr, *mut *mut GError) -> Ptr,
    g_dbus_connection_signal_subscribe: unsafe extern "C" fn(Ptr, Str, Str, Str, Str, Str, c_int, Signal, Ptr, Ptr) -> c_uint,
    g_dbus_connection_signal_unsubscribe: unsafe extern "C" fn(Ptr, c_uint),
    g_bus_watch_name_on_connection: unsafe extern "C" fn(Ptr, Str, c_int, Ptr, Vanished, Ptr, Ptr) -> c_uint,
    g_bus_unwatch_name: unsafe extern "C" fn(c_uint),
    g_main_loop_new: unsafe extern "C" fn(Ptr, c_int) -> Ptr,
    g_main_loop_run: unsafe extern "C" fn(Ptr),
    g_main_loop_quit: unsafe extern "C" fn(Ptr),
    g_main_loop_unref: unsafe extern "C" fn(Ptr),
    g_timeout_add_seconds: unsafe extern "C" fn(c_uint, Timeout, Ptr) -> c_uint,
    g_source_remove: unsafe extern "C" fn(c_uint) -> c_int,
    g_variant_new: unsafe extern "C" fn(Str, ...) -> Ptr,
    g_variant_is_of_type: unsafe extern "C" fn(Ptr, Str) -> c_int,
    g_variant_get: unsafe extern "C" fn(Ptr, Str, ...),
    g_variant_ref: unsafe extern "C" fn(Ptr) -> Ptr,
    g_variant_unref: unsafe extern "C" fn(Ptr),
    g_variant_lookup: unsafe extern "C" fn(Ptr, Str, Str, ...) -> c_int,
    g_filename_from_uri: unsafe extern "C" fn(Str, Ptr, *mut *mut GError) -> *mut c_char,
    g_object_unref: unsafe extern "C" fn(Ptr),
    g_error_free: unsafe extern "C" fn(*mut GError),
    g_free: unsafe extern "C" fn(Ptr),
}

struct Pending<'a> {
    gio: &'a Gio,
    main_loop: Ptr,
    handle: Str,
    reply: Ptr,
    timed_out: bool,
}

unsafe extern "C" fn receive(_: Ptr, _: Str, path: Str, _: Str, _: Str, params: Ptr, data: Ptr) {
    let state = &mut *(data as *mut Pending);
    if !state.handle.is_null()
        && state.reply.is_null()
        && CStr::from_ptr(path) == CStr::from_ptr(state.handle)
    {
        state.reply = (state.gio.g_variant_ref)(params);
        (state.gio.g_main_loop_quit)(state.main_loop);
    }
}

unsafe extern "C" fn vanished(_: Ptr, _: Str, data: Ptr) {
    let state = &*(data as *const Pending);
    (state.gio.g_main_loop_quit)(state.main_loop);
}

unsafe extern "C" fn timeout(data: Ptr) -> c_int {
    let state = &mut *(data as *mut Pending);
    state.timed_out = true;
    (state.gio.g_main_loop_quit)(state.main_loop);
    0
}

impl Gio {
    unsafe fn error(&self, error: *mut GError) -> anyhow::Error {
        if error.is_null() {
            return anyhow!("Desktop portal unavailable");
        }
        let message = CStr::from_ptr((*error).message)
            .to_string_lossy()
            .into_owned();
        (self.g_error_free)(error);
        anyhow!(message)
    }

    unsafe fn request<T>(
        &self,
        method: Str,
        read: impl FnOnce(Ptr) -> Result<T>,
    ) -> Result<Option<T>> {
        let mut error = null_mut();
        let bus = (self.g_bus_get_sync)(2, null_mut(), &mut error); // G_BUS_TYPE_SESSION
        if bus.is_null() {
            return Err(self.error(error));
        }
        (self.g_dbus_connection_set_exit_on_close)(bus, 0);
        let mut state = Pending {
            gio: self,
            main_loop: (self.g_main_loop_new)(null_mut(), 0),
            handle: null(),
            reply: null_mut(),
            timed_out: false,
        };
        let data = &mut state as *mut Pending as Ptr;

        // Subscribe before the call so even a reply sent before the method returns
        // is queued. All callbacks run on this thread while the loop is active.
        let signal = (self.g_dbus_connection_signal_subscribe)(
            bus,
            DESKTOP,
            REQUEST,
            c!("Response"),
            null(),
            null(),
            0,
            receive,
            data,
            null_mut(),
        );
        let handle = (self.g_dbus_connection_call_sync)(
            bus,
            DESKTOP,
            c!("/org/freedesktop/portal/desktop"),
            c!("org.freedesktop.portal.Screenshot"),
            method,
            (self.g_variant_new)(c!("(sa{sv})"), c!(""), null_mut::<c_void>()),
            c!("(o)"),
            0,
            25000,
            null_mut(),
            &mut error,
        );
        if !handle.is_null() {
            (self.g_variant_get)(handle, c!("(&o)"), &mut state.handle as *mut Str);
            let watcher = (self.g_bus_watch_name_on_connection)(
                bus,
                DESKTOP,
                0,
                null_mut(),
                vanished,
                data,
                null_mut(),
            );
            let timer = (self.g_timeout_add_seconds)(180, timeout, data);
            (self.g_main_loop_run)(state.main_loop);
            if state.timed_out {
                // Dismiss the prompt before a fallback picker opens.
                let closed = (self.g_dbus_connection_call_sync)(
                    bus,
                    DESKTOP,
                    state.handle,
                    REQUEST,
                    c!("Close"),
                    null_mut(),
                    c!("()"),
                    0,
                    1000,
                    null_mut(),
                    null_mut(),
                );
                if !closed.is_null() {
                    (self.g_variant_unref)(closed);
                }
            } else {
                (self.g_source_remove)(timer);
            }
            (self.g_bus_unwatch_name)(watcher);
            (self.g_variant_unref)(handle);
        }
        (self.g_dbus_connection_signal_unsubscribe)(bus, signal);
        (self.g_main_loop_unref)(state.main_loop);
        (self.g_object_unref)(bus);
        if handle.is_null() {
            return Err(self.error(error));
        }
        ensure!(!state.timed_out, "Desktop portal timed out");
        ensure!(!state.reply.is_null(), "Desktop portal disconnected");
        let result = self.decode(state.reply, read);
        (self.g_variant_unref)(state.reply);
        result
    }

    unsafe fn decode<T>(
        &self,
        reply: Ptr,
        read: impl FnOnce(Ptr) -> Result<T>,
    ) -> Result<Option<T>> {
        ensure!(
            (self.g_variant_is_of_type)(reply, c!("(ua{sv})")) != 0,
            "Malformed desktop portal response"
        );
        let mut status = 0u32;
        let mut fields: Ptr = null_mut();
        (self.g_variant_get)(
            reply,
            c!("(u@a{sv})"),
            &mut status as *mut u32,
            &mut fields as *mut Ptr,
        );
        let result = match status {
            0 => read(fields).map(Some),
            1 => Ok(None),
            _ => Err(anyhow!(
                "Desktop portal request failed with status {}",
                status
            )),
        };
        (self.g_variant_unref)(fields);
        result
    }
}

pub fn screenshot() -> Result<Option<Vec<u8>>> {
    let gio = Gio::load()?;
    unsafe {
        gio.request(c!("Screenshot"), |fields| {
            let mut uri: Str = null();
            ensure!(
                (gio.g_variant_lookup)(fields, c!("uri"), c!("&s"), &mut uri as *mut Str) != 0,
                "Portal returned no screenshot URI"
            );
            let mut error = null_mut();
            let path = (gio.g_filename_from_uri)(uri, null_mut(), &mut error);
            if path.is_null() {
                return Err(gio.error(error));
            }
            let bytes = std::fs::read(OsStr::from_bytes(CStr::from_ptr(path).to_bytes()));
            (gio.g_free)(path as Ptr);
            bytes.context("Could not read portal screenshot")
        })
    }
}

pub fn pick() -> Result<Option<ARGB>> {
    let gio = Gio::load()?;
    unsafe {
        gio.request(c!("PickColor"), |fields| {
            let mut rgb = [0f64; 3];
            let p = rgb.as_mut_ptr();
            ensure!(
                (gio.g_variant_lookup)(fields, c!("color"), c!("(ddd)"), p, p.add(1), p.add(2))
                    != 0,
                "Portal returned no color"
            );
            color(rgb)
        })
    }
}

fn color(rgb: [f64; 3]) -> Result<ARGB> {
    ensure!(
        rgb.iter().all(|v| (0.0..=1.0).contains(v)),
        "Portal returned an invalid color"
    );
    let [r, g, b] = rgb.map(|v| (v * 255.0).round() as u8);
    Ok(ARGB::new(255, r, g, b))
}

#[test]
fn portal_color_checks_and_rounds_channels() {
    assert!(color([0., 0.5, 1.]).unwrap() == ARGB::new(255, 0, 128, 255));
    for invalid in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
        assert!(color([0., invalid, 0.]).is_err());
    }
}
