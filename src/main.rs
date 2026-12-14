#[cfg(all(unix, not(target_os = "macos")))]
mod atoms;
mod cli;
mod color;
mod draw;
mod format;
#[cfg(all(unix, not(target_os = "macos")))]
mod gtk;
#[cfg(all(unix, not(target_os = "macos")))]
mod library;
#[cfg(all(unix, not(target_os = "macos")))]
mod location;
mod picker;
mod pixel;
#[cfg(any(windows, target_os = "macos"))]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
mod platform;
#[cfg(all(unix, not(target_os = "macos")))]
mod portal;
#[cfg(all(unix, not(target_os = "macos")))]
mod selection;
mod tray;
mod util;
#[cfg(all(unix, not(target_os = "macos")))]
mod wayland;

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

#[test]
fn clipboard_output() {
    for flag in ["-clipboard", "--clipboard", "-s", "--selection"] {
        let args = get_cli()
            .get_matches_from_safe(["xcolor".into(), normalize_flag(flag.into())].iter())
            .unwrap();
        assert_eq!(destination(&args), Some("clipboard"));
    }
}

fn run(args: &ArgMatches) -> Result<()> {
    fn error(message: &str) -> ! {
        clap::Error::with_description(message, clap::ErrorKind::InvalidValue).exit()
    }

    if args.is_present("tray") || (std::env::args_os().len() == 1 && tray::desktop_launch()) {
        return tray::run();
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
    let selection = destination(args).map(str::parse).transpose()?;
    #[cfg(target_os = "macos")]
    let selection =
        selection.or_else(|| tray::desktop_launch().then_some(picker::Selection::Clipboard));

    picker::Picker::desktop().run(
        draw::Preview::new(preview_size, scale)?,
        formatter,
        selection,
        args.is_present("no-newline"),
        std::io::stdout(),
    )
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
