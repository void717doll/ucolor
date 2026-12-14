use crate::color::ARGB;
use anyhow::{bail, ensure, Result};

extern "C" {
    fn pick_color(rgb: *mut f64) -> i32;
    fn copy_color(bytes: *const u8, length: usize) -> i32;
}

fn channel(value: f64) -> u8 {
    (value * 255.0).round() as u8
}

pub fn pick() -> Result<Option<ARGB>> {
    let mut rgb = [0.0; 3];
    // The main thread runs AppKit until the handler fills rgb or the user cancels.
    match unsafe { pick_color(rgb.as_mut_ptr()) } {
        0 => Ok(None),
        1 => {
            let [r, g, b] = rgb.map(channel);
            Ok(Some(ARGB::new(255, r, g, b)))
        }
        _ => bail!("Could not sample an sRGB color"),
    }
}

pub fn copy(selection: &str, text: &str) -> Result<()> {
    ensure!(
        selection == "clipboard",
        "macOS supports only the clipboard"
    );
    // NSString copies the UTF-8 bytes before this call returns.
    let copied = unsafe { copy_color(text.as_ptr(), text.len()) };
    ensure!(copied != 0, "Could not write to the macOS clipboard");
    Ok(())
}

#[test]
fn rounds_and_clamps_srgb() {
    assert_eq!(
        [-0.1, 0.0, 0.5, 1.0, 1.1].map(channel),
        [0, 0, 128, 255, 255]
    );
}
