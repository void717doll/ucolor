use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xcolor"))
        .args(args)
        .env_remove("DISPLAY")
        .env("WAYLAND_DISPLAY", "wayland-test")
        .output()
        .unwrap()
}

#[test]
fn help_and_version_work_without_a_display() {
    for (flag, expected) in [
        ("--help", "--selection"),
        ("--help", "--tray"),
        ("--version", env!("CARGO_PKG_VERSION")),
    ] {
        let output = run(&[flag]);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert!(String::from_utf8_lossy(&output.stdout).contains(expected));
    }
}

#[test]
fn invalid_arguments_leave_stdout_empty() {
    let platform = if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Wayland"
    };
    for (args, expected) in [
        (["-c", "%{}"], "Invalid format"),
        (["--tray", "-clipboard"], "--tray"),
        (["-s", "secondary"], platform),
    ] {
        let output = run(&args);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
    }
}
