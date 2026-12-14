use clap::{App, AppSettings, Arg};

pub fn get_cli() -> App<'static, 'static> {
    App::new(env!("CARGO_PKG_NAME"))
        .setting(AppSettings::ColoredHelp)
        .version(env!("CARGO_PKG_VERSION"))
        .author(env!("CARGO_PKG_AUTHORS"))
        .about(env!("CARGO_PKG_DESCRIPTION"))
        .arg(
            Arg::with_name("tray")
                .long("tray")
                .conflicts_with_all(&[
                    "format",
                    "custom",
                    "selection",
                    "clipboard",
                    "no-newline",
                    "scale",
                    "preview_size",
                    "license",
                ])
                .help("Keep UColor in the menu bar or system tray and copy picks as hex"),
        )
        .arg(
            Arg::with_name("license")
                .long("license")
                .help("Print the xcolor license"),
        )
        .arg(
            Arg::with_name("format")
                .short("f")
                .long("format")
                .takes_value(true)
                .value_name("NAME")
                .help("Output format (defaults to hex)")
                .possible_values(&["hex", "HEX", "hex!", "HEX!", "plain", "rgb"])
                .conflicts_with("custom"),
        )
        .arg(
            Arg::with_name("custom")
                .short("c")
                .long("custom")
                .takes_value(true)
                .value_name("FORMAT")
                .help("Custom output format")
                .conflicts_with("format"),
        )
        .arg(
            Arg::with_name("clipboard")
                .long("clipboard")
                .help("Copy without a trailing newline or terminal output (also -clipboard)")
                .conflicts_with("selection"),
        )
        .arg(
            Arg::with_name("no-newline")
                .short("n")
                .long("no-newline")
                .help("Print the color without a trailing newline"),
        )
        .arg(
            Arg::with_name("selection")
                .short("s")
                .long("selection")
                .takes_value(true)
                .value_name("SELECTION")
                .min_values(0)
                .max_values(1)
                .possible_values(&["primary", "secondary", "clipboard"])
                .help("Output to selection (defaults to clipboard)"),
        )
        .arg(
            Arg::with_name("scale")
                .short("S")
                .long("scale")
                .takes_value(true)
                .value_name("SCALE")
                .help("Magnification (defaults to 8)"),
        )
        .arg(
            Arg::with_name("preview_size")
                .short("P")
                .long("preview-size")
                .takes_value(true)
                .value_name("PREVIEW_SIZE")
                .help("Preview width, rounded up to odd (default 255)"),
        )
}
