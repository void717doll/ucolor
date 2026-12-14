use crate::color::ARGB;
use crate::draw::Preview;
use crate::picker::Selection;
use crate::{gtk, portal};
use anyhow::{ensure, Context, Result};
use std::io::Write;
use std::process::{Command, Stdio};

pub fn active() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").map_or(false, |v| !v.is_empty())
        || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
}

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

fn helper(name: &str, args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new(name)
        .args(args)
        .output()
        .with_context(|| format!("Could not run {}", name))?;
    ensure!(
        output.status.success(),
        "{} exited with {}. {}",
        name,
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(output.stdout)
}

fn capture() -> Result<Option<Vec<u8>>> {
    let grim = helper("grim", &["-"]).and_then(|png| {
        ensure!(!png.is_empty(), "grim returned no image");
        Ok(Some(png))
    });
    grim.or_else(|err| {
        portal::screenshot()
            .with_context(|| format!("grim failed ({:#}). Portal screenshot failed", err))
    })
}

pub fn pick(preview: Preview) -> Result<Option<ARGB>> {
    // Cancellation is a successful result. Only backend errors permit fallback.
    gtk::pick(preview, capture).or_else(|lens| {
        if std::env::var_os("UCOLOR_DEBUG").is_some() {
            eprintln!("Wayland preview failed: {:#}", lens);
        }
        portal::pick().or_else(|portal| {
            helper("hyprpicker", &["-n", "-f", "hex"])
                .and_then(|bytes| parse_pick(&bytes))
                .with_context(|| {
                    format!(
                        "Wayland preview failed ({:#}). PickColor failed ({:#})",
                        lens, portal
                    )
                })
        })
    })
}

pub fn copy(selection: Selection, text: &str) -> Result<()> {
    let mut command = Command::new("wl-copy");
    if selection == Selection::Primary {
        command.arg("--primary");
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
