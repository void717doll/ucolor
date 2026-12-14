use crate::color::ARGB;
use crate::draw::Preview;
use crate::format::FormatColor;
use anyhow::{ensure, Context, Result};
use std::io::Write;
use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Selection {
    Primary,
    Secondary,
    Clipboard,
}

impl FromStr for Selection {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        match value {
            "primary" => Ok(Self::Primary),
            "secondary" => Ok(Self::Secondary),
            "clipboard" => Ok(Self::Clipboard),
            _ => anyhow::bail!("Unknown selection {}", value),
        }
    }
}

// Each backend returns a color, cancellation, or an error. Only this module
// formats the result and decides whether to write to the terminal or clipboard.
pub struct Picker {
    name: &'static str,
    max_width: usize,
    selections: &'static [Selection],
    pick: fn(Preview) -> Result<Option<ARGB>>,
    copy: fn(Selection, &str) -> Result<()>,
}

impl Picker {
    pub fn desktop() -> Self {
        use Selection::*;
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            if std::env::var_os("WAYLAND_DISPLAY").map_or(false, |v| !v.is_empty())
                || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
            {
                return Self {
                    name: "Wayland",
                    max_width: 2047,
                    selections: &[Clipboard, Primary],
                    pick: crate::wayland::pick,
                    copy: crate::wayland::copy,
                };
            }
            Self {
                name: "X11",
                max_width: 32767,
                selections: &[Clipboard, Primary, Secondary],
                pick: crate::location::pick,
                copy: crate::selection::copy,
            }
        }
        #[cfg(any(windows, target_os = "macos"))]
        Self {
            name: if cfg!(windows) { "Windows" } else { "macOS" },
            max_width: 2047,
            selections: &[Clipboard],
            pick: crate::platform::pick,
            copy: crate::platform::copy,
        }
    }

    pub fn run(
        &self,
        preview: Preview,
        formatter: &dyn FormatColor,
        selection: Option<Selection>,
        no_newline: bool,
        mut stdout: impl Write,
    ) -> Result<()> {
        ensure!(
            preview.size <= self.max_width,
            "{} preview width exceeds {} pixels",
            self.name,
            self.max_width
        );
        if let Some(target) = selection {
            ensure!(
                self.selections.contains(&target),
                "{} does not support the {:?} selection",
                self.name,
                target
            );
        }
        let color =
            match (self.pick)(preview).with_context(|| format!("{} picker failed", self.name))? {
                Some(color) => color,
                None => return Ok(()),
            };
        let output = formatter.format(color);
        let trimmed = output.trim_end_matches(&['\r', '\n'][..]);
        if let Some(target) = selection {
            return (self.copy)(target, trimmed)
                .with_context(|| format!("Could not copy the color on {}", self.name));
        }
        if no_newline {
            stdout.write_all(trimmed.as_bytes())
        } else {
            writeln!(stdout, "{}", output)
        }
        .context("Could not write the selected color")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{Format, FormatString};

    const PREVIEW: Preview = Preview {
        size: 255,
        sample: 31,
    };

    fn picker() -> Picker {
        Picker {
            name: "test",
            max_width: 2047,
            selections: &[Selection::Clipboard],
            pick: |_| Ok(Some(ARGB::new(255, 18, 171, 52))),
            copy: |_, _| panic!("unexpected clipboard write"),
        }
    }

    #[test]
    fn stdout_respects_format_and_newline() {
        let mut out = Vec::new();
        picker()
            .run(PREVIEW, &Format::RGB, None, false, &mut out)
            .unwrap();
        assert_eq!(out, b"rgb(18, 171, 52)\n");

        out.clear();
        let custom: FormatString = "%{r}\n%{g} \r\n".parse().unwrap();
        picker()
            .run(PREVIEW, &custom, None, true, &mut out)
            .unwrap();
        assert_eq!(out, b"18\n171 ");
    }

    #[test]
    fn clipboard_trims_only_final_line_breaks_and_preserves_errors() {
        let mut backend = picker();
        backend.copy = |target, text| {
            assert_eq!(target, Selection::Clipboard);
            assert_eq!(text, "18\n171 ");
            anyhow::bail!("clipboard busy")
        };
        let custom: FormatString = "%{r}\n%{g} \r\n".parse().unwrap();
        let mut out = Vec::new();
        let error = backend
            .run(
                PREVIEW,
                &custom,
                Some(Selection::Clipboard),
                false,
                &mut out,
            )
            .unwrap_err();
        assert_eq!(error.root_cause().to_string(), "clipboard busy");
        assert!(out.is_empty());

        backend.copy = |_, _| Ok(());
        let target = Some(Selection::Clipboard);
        backend
            .run(PREVIEW, &custom, target, false, &mut out)
            .unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn invalid_selection_or_size_fails_before_capture() {
        let mut backend = picker();
        backend.pick = |_| panic!("unexpected screen capture");
        let mut out = Vec::new();
        assert!(backend
            .run(
                PREVIEW,
                &Format::RGB,
                Some(Selection::Secondary),
                false,
                &mut out
            )
            .is_err());
        backend.max_width = PREVIEW.size - 1;
        assert!(backend
            .run(PREVIEW, &Format::RGB, None, false, &mut out)
            .is_err());
        assert!(out.is_empty());
    }

    #[test]
    fn cancellation_leaves_both_outputs_untouched() {
        let mut backend = picker();
        backend.pick = |_| Ok(None);
        let mut out = Vec::new();
        for target in [None, Some(Selection::Clipboard)] {
            backend
                .run(PREVIEW, &Format::RGB, target, false, &mut out)
                .unwrap();
        }
        assert!(out.is_empty());
    }

    #[test]
    fn capture_error_preserves_backend_and_cause() {
        let mut backend = picker();
        backend.pick = |_| anyhow::bail!("display closed");
        let mut out = Vec::new();
        let error = backend
            .run(PREVIEW, &Format::RGB, None, false, &mut out)
            .unwrap_err();
        assert!(error.to_string().contains(backend.name));
        assert_eq!(error.root_cause().to_string(), "display closed");
        assert!(out.is_empty());
    }
}
