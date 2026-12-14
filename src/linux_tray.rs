//! StatusNotifierItem for KDE and GNOME panel hosts. Exporting Activate
//! separately from the menu lets a click go straight to the picker.
use anyhow::{ensure, Result};
use std::ffi::CStr;
use std::os::raw::{c_char, c_void};
use std::ptr::{null, null_mut};

type Ptr = *mut c_void;
type Str = *const c_char;
type Signal = unsafe extern "C" fn(Ptr, Str, Str, Str, Str, Ptr, Ptr);
type Appeared = unsafe extern "C" fn(Ptr, Str, Str, Ptr);
type Vanished = unsafe extern "C" fn(Ptr, Str, Ptr);

#[repr(C)]
struct VTable {
    method: unsafe extern "C" fn(Ptr, Str, Str, Str, Str, Ptr, Ptr, Ptr),
    property: unsafe extern "C" fn(Ptr, Str, Str, Str, Str, Ptr, Ptr) -> Ptr,
    set_property: Ptr,
    padding: [Ptr; 8],
}

crate::library::gio_api! { Gio;
    g_dbus_connection_emit_signal: unsafe extern "C" fn(Ptr, Str, Str, Str, Str, Ptr, Ptr) -> i32,
    g_dbus_connection_call_sync: unsafe extern "C" fn(Ptr, Str, Str, Str, Str, Ptr, Str, i32, i32, Ptr, Ptr) -> Ptr,
    g_dbus_connection_signal_subscribe: unsafe extern "C" fn(Ptr, Str, Str, Str, Str, Str, i32, Signal, Ptr, Ptr) -> u32,
    g_dbus_connection_signal_unsubscribe: unsafe extern "C" fn(Ptr, u32),
    g_variant_is_of_type: unsafe extern "C" fn(Ptr, Str) -> i32,
    g_variant_lookup: unsafe extern "C" fn(Ptr, Str, Str, ...) -> i32,
    g_application_new: unsafe extern "C" fn(Str, i32) -> Ptr,
    g_application_register: unsafe extern "C" fn(Ptr, Ptr, Ptr) -> i32,
    g_application_get_is_remote: unsafe extern "C" fn(Ptr) -> i32,
    g_application_get_dbus_connection: unsafe extern "C" fn(Ptr) -> Ptr,
    g_dbus_node_info_new_for_xml: unsafe extern "C" fn(Str, Ptr) -> Ptr,
    g_dbus_node_info_lookup_interface: unsafe extern "C" fn(Ptr, Str) -> Ptr,
    g_dbus_node_info_unref: unsafe extern "C" fn(Ptr),
    g_dbus_connection_register_object: unsafe extern "C" fn(Ptr, Str, Ptr, *const VTable, Ptr, Ptr, Ptr) -> u32,
    g_dbus_connection_unregister_object: unsafe extern "C" fn(Ptr, u32) -> i32,
    g_dbus_connection_call: unsafe extern "C" fn(Ptr, Str, Str, Str, Str, Ptr, Str, i32, i32, Ptr, unsafe extern "C" fn(Ptr, Ptr, Ptr), Ptr),
    g_dbus_connection_call_finish: unsafe extern "C" fn(Ptr, Ptr, Ptr) -> Ptr,
    g_main_context_iteration: unsafe extern "C" fn(Ptr, i32) -> i32,
    g_dbus_method_invocation_return_value: unsafe extern "C" fn(Ptr, Ptr),
    g_bus_watch_name_on_connection: unsafe extern "C" fn(Ptr, Str, i32, Appeared, Vanished, Ptr, Ptr) -> u32,
    g_bus_unwatch_name: unsafe extern "C" fn(u32),
    g_timeout_add_seconds: unsafe extern "C" fn(u32, unsafe extern "C" fn(Ptr) -> i32, Ptr) -> u32,
    g_source_remove: unsafe extern "C" fn(u32) -> i32,
    g_main_loop_new: unsafe extern "C" fn(Ptr, i32) -> Ptr,
    g_main_loop_run: unsafe extern "C" fn(Ptr),
    g_main_loop_quit: unsafe extern "C" fn(Ptr),
    g_main_loop_unref: unsafe extern "C" fn(Ptr),
    g_variant_new_parsed: unsafe extern "C" fn(Str, ...) -> Ptr,
    g_variant_get_child: unsafe extern "C" fn(Ptr, usize, Str, ...),
    g_variant_get_child_value: unsafe extern "C" fn(Ptr, usize) -> Ptr,
    g_variant_n_children: unsafe extern "C" fn(Ptr) -> usize,
    g_variant_unref: unsafe extern "C" fn(Ptr),
    g_object_unref: unsafe extern "C" fn(Ptr),
}

struct Tray<'a> {
    gio: &'a Gio,
    bus: Ptr,
    login_timeout: std::cell::Cell<u32>,
    revision: std::cell::Cell<u32>,
    shortcuts: shortcuts::Bindings,
    main_loop: Ptr,
    registered: std::cell::Cell<bool>,
    pending: std::cell::Cell<usize>,
}

macro_rules! c {
    ($s:literal) => {
        concat!($s, "\0").as_ptr() as Str
    };
}

#[path = "shortcuts.rs"]
mod shortcuts;
#[path = "linux_startup.rs"]
mod startup;

fn login() -> bool {
    std::env::var_os("UCOLOR_LOGIN").is_some()
}

const WATCHER: Str = c!("org.kde.StatusNotifierWatcher");
const ITEM: Str = c!("org.kde.StatusNotifierItem");
const MENU: Str = c!("com.canonical.dbusmenu");
const LAYOUT: Str = c!("(%u, (0, {'children-display': <'submenu'>}, [<(1, {'label': <'Pick a Color'>}, @av [])>, <(4, {'label': <'Start at Login'>, 'toggle-type': <'checkmark'>, 'toggle-state': <%i>}, @av [])>, <(3, {'type': <'separator'>}, @av [])>, <(2, {'label': <'Quit UColor'>}, @av [])>]))");
const PROPERTIES: Str =
    c!("([(1, {'label': <'Pick a Color'>}), (4, {'label': <'Start at Login'>, 'toggle-type': <'checkmark'>, 'toggle-state': <%i>}), (3, {'type': <'separator'>}), (2, {'label': <'Quit UColor'>})],)");

unsafe extern "C" fn property(
    _: Ptr,
    _: Str,
    _: Str,
    interface: Str,
    key: Str,
    _: Ptr,
    data: Ptr,
) -> Ptr {
    let tray = &*data.cast::<Tray>();
    let value = match CStr::from_ptr(key).to_bytes() {
        b"Category" => c!("'ApplicationStatus'"),
        b"Title" => c!("'UColor'"),
        b"Id" => c!("'ucolor'"),
        b"IconName" => c!("'ucolor-tray'"),
        b"ItemIsMenu" => c!("false"),
        b"Menu" => c!("objectpath '/Menu'"),
        b"TextDirection" => c!("'ltr'"),
        b"Version" => c!("uint32 3"),
        b"Status" if CStr::from_ptr(interface) == CStr::from_ptr(MENU) => c!("'normal'"),
        b"Status" => c!("'Active'"),
        _ => return null_mut(),
    };
    (tray.gio.g_variant_new_parsed)(value)
}

unsafe fn event(tray: &Tray, args: Ptr) {
    let mut id = 0i32;
    let mut name: Str = null();
    (tray.gio.g_variant_get_child)(args, 0, c!("i"), &mut id as *mut i32);
    (tray.gio.g_variant_get_child)(args, 1, c!("&s"), &mut name as *mut Str);
    if CStr::from_ptr(name).to_bytes() == b"clicked" {
        match id {
            1 => super::start_pick(),
            4 => match startup::toggle() {
                Err(error) => eprintln!("Could not change Start at Login: {}", error),
                Ok(()) => {
                    let revision = tray.revision.get().wrapping_add(1);
                    tray.revision.set(revision);
                    (tray.gio.g_dbus_connection_emit_signal)(
                        tray.bus,
                        null(),
                        c!("/Menu"),
                        MENU,
                        c!("LayoutUpdated"),
                        (tray.gio.g_variant_new_parsed)(c!("(%u, 0)"), revision),
                        null_mut(),
                    );
                }
            },
            2 => (tray.gio.g_main_loop_quit)(tray.main_loop),
            _ => {}
        }
    }
}

unsafe extern "C" fn method(
    _: Ptr,
    _: Str,
    _: Str,
    _: Str,
    name: Str,
    args: Ptr,
    call: Ptr,
    data: Ptr,
) {
    let tray = &*data.cast::<Tray>();
    let gio = tray.gio;
    let reply = match CStr::from_ptr(name).to_bytes() {
        b"Activate" | b"SecondaryActivate" => {
            super::start_pick();
            c!("()")
        }
        b"GetLayout" => {
            return (gio.g_dbus_method_invocation_return_value)(
                call,
                (gio.g_variant_new_parsed)(LAYOUT, tray.revision.get(), startup::enabled() as i32),
            )
        }
        b"GetGroupProperties" => {
            return (gio.g_dbus_method_invocation_return_value)(
                call,
                (gio.g_variant_new_parsed)(PROPERTIES, startup::enabled() as i32),
            )
        }
        b"AboutToShow" => c!("(false,)"),
        b"Event" => {
            event(tray, args);
            c!("()")
        }
        b"EventGroup" => {
            let events = (gio.g_variant_get_child_value)(args, 0);
            for i in 0..(gio.g_variant_n_children)(events) {
                let entry = (gio.g_variant_get_child_value)(events, i);
                event(tray, entry);
                (gio.g_variant_unref)(entry);
            }
            (gio.g_variant_unref)(events);
            c!("(@ai [],)")
        }
        _ => c!("()"),
    };
    (gio.g_dbus_method_invocation_return_value)(call, (gio.g_variant_new_parsed)(reply));
}

unsafe extern "C" fn appeared(bus: Ptr, _: Str, _: Str, data: Ptr) {
    let tray = &*data.cast::<Tray>();
    let gio = tray.gio;
    // Some hosts read the item's properties before acknowledging registration.
    // Keep the main loop dispatching those requests while registration is pending.
    tray.pending.set(tray.pending.get() + 1);
    (gio.g_dbus_connection_call)(
        bus,
        WATCHER,
        c!("/StatusNotifierWatcher"),
        WATCHER,
        c!("RegisterStatusNotifierItem"),
        (gio.g_variant_new_parsed)(c!("('/StatusNotifierItem',)")),
        c!("()"),
        0,
        10000,
        null_mut(),
        registered,
        data,
    );
}

unsafe extern "C" fn registered(bus: Ptr, result: Ptr, data: Ptr) {
    let tray = &*data.cast::<Tray>();
    let gio = tray.gio;
    tray.pending.set(tray.pending.get() - 1);
    let reply = (gio.g_dbus_connection_call_finish)(bus, result, null_mut());
    if reply.is_null() {
        (gio.g_main_loop_quit)(tray.main_loop);
    } else {
        if !tray.registered.replace(true) {
            shortcuts::register(tray);
        }
        (gio.g_variant_unref)(reply);
    }
}

unsafe extern "C" fn vanished(_: Ptr, _: Str, data: Ptr) {
    let tray = &*data.cast::<Tray>();
    // If a host restarts, wait for it to return. Never open a picker
    // spontaneously when the user logs out or restarts the panel.
    if !tray.registered.get() && !login() {
        (tray.gio.g_main_loop_quit)(tray.main_loop);
    }
}

// The panel can start after XDG autostart. If it never appears, leave
// quietly so a later manual launch can still perform a one-shot pick.
unsafe extern "C" fn login_timeout(data: Ptr) -> i32 {
    let tray = &*data.cast::<Tray>();
    tray.login_timeout.set(0);
    if !tray.registered.get() {
        (tray.gio.g_main_loop_quit)(tray.main_loop);
    }
    0
}

unsafe fn serve(gio: &Gio, bus: Ptr) -> Result<bool> {
    let xml = concat!(include_str!("tray.xml"), "\0");
    let info = (gio.g_dbus_node_info_new_for_xml)(xml.as_ptr().cast(), null_mut());
    ensure!(!info.is_null(), "Invalid tray interfaces");
    let tray = Tray {
        gio,
        bus,
        shortcuts: Default::default(),
        login_timeout: 0.into(),
        revision: 1.into(),
        main_loop: (gio.g_main_loop_new)(null_mut(), 0),
        registered: false.into(),
        pending: 0.into(),
    };
    let data = &tray as *const Tray as Ptr;
    let table = VTable {
        method,
        property,
        set_property: null_mut(),
        padding: [null_mut(); 8],
    };
    let register = |path, interface| {
        (gio.g_dbus_connection_register_object)(
            bus,
            path,
            (gio.g_dbus_node_info_lookup_interface)(info, interface),
            &table,
            data,
            null_mut(),
            null_mut(),
        )
    };
    let item = register(c!("/StatusNotifierItem"), ITEM);
    let menu = register(c!("/Menu"), MENU);
    (gio.g_dbus_node_info_unref)(info);
    if item != 0 && menu != 0 {
        let watch = (gio.g_bus_watch_name_on_connection)(
            bus,
            WATCHER,
            0,
            appeared,
            vanished,
            data,
            null_mut(),
        );
        if login() {
            tray.login_timeout
                .set((gio.g_timeout_add_seconds)(30, login_timeout, data));
        }
        (gio.g_main_loop_run)(tray.main_loop);
        if tray.login_timeout.get() != 0 {
            (gio.g_source_remove)(tray.login_timeout.get());
        }
        (gio.g_bus_unwatch_name)(watch);
    }
    for id in [item, menu] {
        if id != 0 {
            (gio.g_dbus_connection_unregister_object)(bus, id);
        }
    }
    // Drain outstanding callbacks before their borrowed state goes away.
    while tray.pending.get() != 0 {
        (gio.g_main_context_iteration)(null_mut(), 1);
    }
    tray.shortcuts.disconnect(&tray);
    (gio.g_main_loop_unref)(tray.main_loop);
    ensure!(
        item != 0 && menu != 0,
        "Could not register UColor tray objects"
    );
    Ok(tray.registered.get())
}

pub fn run() -> Result<()> {
    use std::os::unix::process::CommandExt;
    if let Ok(gio) = Gio::load() {
        unsafe {
            let app = (gio.g_application_new)(c!("com.github.void717doll.ucolor"), 0);
            let mut result = Ok(false);
            if (gio.g_application_register)(app, null_mut(), null_mut()) != 0 {
                let bus = (gio.g_application_get_dbus_connection)(app);
                if (gio.g_application_get_is_remote)(app) != 0 {
                    result = Ok(true);
                } else if !bus.is_null() {
                    result = serve(&gio, bus);
                }
            }
            (gio.g_object_unref)(app);
            if result? {
                return Ok(());
            }
        }
    }
    if login() {
        return Ok(());
    }
    // No panel host. Replace the tray with a single pick, without a launcher window.
    Err(std::process::Command::new(std::env::current_exe()?)
        .arg("-clipboard")
        .exec()
        .into())
}
