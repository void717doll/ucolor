use crate::color::ARGB;
use crate::draw::Preview;
use anyhow::{bail, ensure, Context, Result};
use std::io::{Read, Write};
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

// The GTK helper sends S plus a square of RGB bytes for each frame,
// then a hex color on click or EOF on cancellation.
fn circle(python: &str, preview: Preview) -> Result<Option<ARGB>> {
    let mut child = Command::new(python)
        .args(&[
            "-I",
            "-c",
            concat!(include_str!("portal.py"), "\n", include_str!("lens.py")),
        ])
        .arg(preview.size.to_string())
        .arg(preview.sample.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if std::env::var_os("UCOLOR_DEBUG").is_some() {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .spawn()?;
    let result = (|| -> Result<_> {
        let mut out = child.stdout.take().unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut sample = vec![0; preview.sample * preview.sample * 3];
        let mut tag = [0];
        while out.read(&mut tag)? != 0 {
            if tag[0] == b'#' {
                let mut hex = [0; 6];
                out.read_exact(&mut hex)?;
                return parse_pick(&hex);
            }
            ensure!(tag[0] == b'S', "Invalid preview frame");
            out.read_exact(&mut sample)?;
            let mut rgba = Vec::with_capacity(preview.size * preview.size * 4);
            for pixel in preview.render(&sample) {
                let [a, r, g, b] = pixel.to_be_bytes();
                rgba.extend_from_slice(&[r, g, b, a]);
            }
            input.write_all(&rgba)?;
        }
        Ok(None)
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    let pick = result?;
    // A complete color is final even if GTK fails during shutdown.
    ensure!(
        pick.is_some() || status.success(),
        "GTK preview exited with {}",
        status
    );
    Ok(pick)
}

pub fn pick(preview: Preview) -> Result<Option<ARGB>> {
    let python = if cfg!(target_os = "linux") {
        "/usr/bin/python3"
    } else {
        "python3"
    };
    let preview_error = match circle(python, preview) {
        Ok(pick) => return Ok(pick),
        Err(err) => err,
    };
    let portal = Command::new(python)
        .args(&["-I", "-c", include_str!("portal.py")])
        .output();
    let reason = match portal {
        Ok(output) if output.status.success() => return parse_pick(&output.stdout),
        Ok(output) => String::from_utf8_lossy(&output.stderr)
            .lines()
            .last()
            .unwrap_or("PickColor failed")
            .to_owned(),
        Err(err) => format!("Could not run {}: {}", python, err),
    };

    let reason = format!(
        "GTK preview failed ({}). Wayland portal failed ({})",
        preview_error, reason
    );
    let output = Command::new("hyprpicker")
        .args(&["-n", "-f", "hex"])
        .stderr(Stdio::inherit())
        .output()
        .with_context(|| {
            format!(
                "{}. Install PyGObject and a PickColor portal or hyprpicker",
                reason
            )
        })?;
    ensure!(
        output.status.success(),
        "{}. hyprpicker exited with {}",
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
