use crate::color::ARGB;
use anyhow::{bail, ensure, Context, Result};
use std::io::Write;
use std::process::{Command, Stdio};

fn parse_pick(output: &[u8]) -> Result<Option<ARGB>> {
    let value = std::str::from_utf8(output)?.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let hex = value.strip_prefix('#').unwrap_or(value);
    ensure!(
        hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()),
        "Expected a six-digit color from the Wayland picker"
    );
    let [_, r, g, b] = u32::from_str_radix(hex, 16)?.to_be_bytes();
    Ok(Some(ARGB::new(255, r, g, b)))
}

pub fn pick() -> Result<Option<ARGB>> {
    let portal = Command::new("/usr/bin/python3")
        .args(&["-I", "-c", include_str!("portal.py")])
        .output();
    let reason = match portal {
        Ok(output) if output.status.success() => return parse_pick(&output.stdout),
        Ok(output) => String::from_utf8_lossy(&output.stderr)
            .lines()
            .last()
            .unwrap_or("PickColor failed")
            .to_owned(),
        Err(err) => format!("Could not run /usr/bin/python3: {}", err),
    };

    let output = Command::new("hyprpicker")
        .args(&["-n", "-f", "hex"])
        .stderr(Stdio::inherit())
        .output()
        .with_context(|| {
            format!(
                "Wayland portal failed ({}). Install PyGObject and a PickColor portal or hyprpicker",
                reason
            )
        })?;
    ensure!(
        output.status.success(),
        "Wayland portal failed ({}). hyprpicker exited with {}",
        reason,
        output.status
    );
    parse_pick(&output.stdout)
}

pub fn copy(selection: &str, text: &str) -> Result<()> {
    let mut command = Command::new("wl-copy");
    match selection {
        "clipboard" => (),
        "primary" => {
            command.arg("--primary");
        }
        _ => bail!("Wayland supports only clipboard and primary selections"),
    }
    if std::env::var_os("XCOLOR_FOREGROUND").is_some() {
        command.arg("--foreground");
    }
    let mut child = command
        .args(&["--type", "text/plain;charset=utf-8"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .context("Could not run wl-copy. Install wl-clipboard")?;
    let write = child.stdin.take().unwrap().write_all(text.as_bytes());
    let status = child.wait()?;
    ensure!(status.success(), "wl-copy exited with {}", status);
    write.context("Could not send text to wl-copy")
}

#[test]
fn parses_picks_and_cancellation() {
    assert!(parse_pick(b"#0a80FF\n").unwrap() == Some(ARGB::new(255, 10, 128, 255)));
    assert!(parse_pick(b"").unwrap().is_none());
    assert!(parse_pick(b"#abc").is_err());
    assert!(parse_pick(b"notrgb").is_err());
}
