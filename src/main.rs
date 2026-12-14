#[cfg(all(unix, not(target_os = "macos")))]
mod atoms;
mod cli;
mod color;
mod draw;
mod format;
#[cfg(all(unix, not(target_os = "macos")))]
mod location;
mod pixel;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(all(unix, not(target_os = "macos")), path = "wayland.rs")]
mod platform;
#[cfg(all(unix, not(target_os = "macos")))]
mod selection;
mod util;

use anyhow::Result;
use clap::{value_t, ArgMatches, ErrorKind};
use std::ffi::OsString;

use crate::cli::get_cli;
use crate::format::{Format, FormatColor, FormatString};

const DEFAULT_PREVIEW_SIZE: u32 = 256 - 1;
const DEFAULT_SCALE: u32 = 8;

// Clap would otherwise parse -clipboard as -c with the template "lipboard".
fn normalize_flag(arg: OsString) -> OsString {
    if arg == "-clipboard" {
        "--clipboard".into()
    } else {
        arg
    }
}

fn destination<'a>(args: &'a ArgMatches) -> Option<&'a str> {
    if args.is_present("clipboard") || args.is_present("selection") {
        Some(args.value_of("selection").unwrap_or("clipboard"))
    } else {
        None
    }
}

fn without_newline(text: &str) -> &str {
    text.trim_end_matches(&['\r', '\n'][..])
}

fn print_color(text: &str, no_newline: bool) {
    if no_newline {
        print!("{}", without_newline(text));
    } else {
        println!("{}", text);
    }
}

#[test]
fn clipboard_output() {
    for flag in ["-clipboard", "--clipboard", "-s", "--selection"] {
        let args = get_cli()
            .get_matches_from_safe(["xcolor".into(), normalize_flag(flag.into())].iter())
            .unwrap();
        assert_eq!(destination(&args), Some("clipboard"));
    }
    assert_eq!(without_newline("#00ff80\r\n"), "#00ff80");
    assert_eq!(without_newline("r\ng \n"), "r\ng ");
}

fn run(args: &ArgMatches) -> Result<()> {
    fn error(message: &str) -> ! {
        clap::Error::with_description(message, clap::ErrorKind::InvalidValue).exit()
    }

    let custom_format;
    let simple_format;
    let formatter: &dyn FormatColor = if let Some(custom) = args.value_of("custom") {
        custom_format = custom
            .parse::<FormatString>()
            .unwrap_or_else(|_| error("Invalid format string"));
        &custom_format
    } else {
        simple_format = args
            .value_of("format")
            .unwrap_or("hex")
            .parse::<Format>()
            .unwrap_or_else(|e| error(&format!("{}", e)));
        &simple_format
    };

    let scale = value_t!(args.value_of("scale"), u32).unwrap_or_else(|e| match e.kind {
        ErrorKind::ArgumentNotFound => DEFAULT_SCALE,
        _ => error(&format!("{}", e)),
    });
    let preview_size =
        value_t!(args.value_of("preview_size"), u32).unwrap_or_else(|e| match e.kind {
            ErrorKind::ArgumentNotFound => DEFAULT_PREVIEW_SIZE,
            _ => error(&format!("{}", e)),
        });

    if scale == 0 || preview_size == 0 {
        error("Scale and preview size must be positive");
    }
    let selection = destination(args);
    let no_newline = args.is_present("no-newline");

    #[cfg(windows)]
    {
        if matches!(selection, Some("primary" | "secondary")) {
            anyhow::bail!("Windows only supports the clipboard");
        }
        native(formatter, selection, no_newline, preview_size, scale)
    }
    #[cfg(target_os = "macos")]
    {
        let selection = selection.or_else(|| {
            let exe = std::env::current_exe().ok()?;
            exe.parent()?
                .ends_with("Contents/MacOS")
                .then_some("clipboard")
        });
        if matches!(selection, Some("primary" | "secondary")) {
            anyhow::bail!("macOS only supports the clipboard");
        }
        native(formatter, selection, no_newline, preview_size, scale)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if std::env::var_os("WAYLAND_DISPLAY").map_or(false, |v| !v.is_empty())
            || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
        {
            if selection == Some("secondary") {
                anyhow::bail!("Wayland does not support the secondary selection");
            }
            return native(formatter, selection, no_newline, preview_size, scale);
        }
        x11(formatter, selection, preview_size, scale, no_newline)
    }
}

fn native(
    formatter: &dyn FormatColor,
    selection: Option<&str>,
    no_newline: bool,
    size: u32,
    scale: u32,
) -> Result<()> {
    let preview = draw::Preview::new(size, scale)?;
    if let Some(color) = platform::pick(preview)? {
        let output = formatter.format(color);
        if let Some(target) = selection {
            platform::copy(target, without_newline(&output))?;
        } else {
            print_color(&output, no_newline);
        }
    }
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn x11(
    formatter: &dyn FormatColor,
    selection: Option<&str>,
    preview_size: u32,
    scale: u32,
    no_newline: bool,
) -> Result<()> {
    use crate::location::wait_for_location;
    use crate::selection::{into_daemon, set_selection};
    use nix::unistd::ForkResult;
    use xcb::base::{Connection, EventQueueOwner};

    if preview_size > i16::MAX as u32 {
        anyhow::bail!("X11 preview width exceeds 32767 pixels");
    }
    let selection = selection.map(str::parse).transpose()?;
    let background = std::env::var("XCOLOR_FOREGROUND").is_err();

    let mut in_parent = true;

    let (conn, screen) = Connection::connect_with_xlib_display()?;
    // Xlib draws the cursor, but both the picker and selection loops read events via XCB.
    conn.set_event_queue_owner(EventQueueOwner::Xcb);

    {
        let screen = conn
            .get_setup()
            .roots()
            .nth(screen as usize)
            .ok_or_else(|| anyhow::anyhow!("Could not find screen"))?;
        let root = screen.root();

        if let Some(color) = wait_for_location(&conn, &screen, preview_size, scale)? {
            let output = formatter.format(color);

            if let Some(selection) = selection {
                if background {
                    in_parent = match into_daemon()? {
                        ForkResult::Parent { .. } => true,
                        ForkResult::Child => false,
                    }
                }

                if !(background && in_parent) {
                    set_selection(&conn, root, &selection, without_newline(&output))?;
                }
            } else {
                print_color(&output, no_newline);
            }
        }
    }

    if background && in_parent {
        std::mem::forget(conn);
    }

    Ok(())
}

fn main() {
    let args = get_cli().get_matches_from(std::env::args_os().map(normalize_flag));
    if args.is_present("license") {
        println!("{}", include_str!("../LICENSE"));
        return;
    }
    if let Err(err) = run(&args) {
        eprintln!("error: {:#}", err);
        std::process::exit(1);
    }
}
