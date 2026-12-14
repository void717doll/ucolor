use crate::color::ARGB;
use crate::draw::Preview;
use anyhow::{bail, ensure, Result};

extern "C" {
    fn pick_color(rgb: *mut f64, size: usize, sample: usize) -> i32;
    fn copy_color(bytes: *const u8, length: usize) -> i32;
}

fn channel(value: f64) -> u8 {
    (value * 255.0).round() as u8
}

// Both buffers are owned by the AppKit view for the duration of this call.
#[no_mangle]
unsafe extern "C" fn render_preview(rgb: *const u8, output: *mut u8, size: usize, sample: usize) {
    let input = std::slice::from_raw_parts(rgb, sample * sample * 3);
    let rgba = std::slice::from_raw_parts_mut(output, size * size * 4);
    for (dest, argb) in rgba
        .chunks_exact_mut(4)
        .zip(Preview { size, sample }.render(input))
    {
        let [a, r, g, b] = argb.to_be_bytes();
        dest.copy_from_slice(&[r, g, b, a]);
    }
}

pub fn pick(preview: Preview) -> Result<Option<ARGB>> {
    let mut rgb = [0.0; 3];
    // The main thread runs AppKit until the handler fills rgb or the user cancels.
    match unsafe { pick_color(rgb.as_mut_ptr(), preview.size, preview.sample) } {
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

#[test]
fn appkit_lens_has_clear_corners_and_an_opaque_center() {
    let rgb = [18, 171, 52];
    let mut rgba = [0; 9 * 9 * 4];
    unsafe { render_preview(rgb.as_ptr(), rgba.as_mut_ptr(), 9, 1) };
    assert_eq!(&rgba[..4], &[0, 0, 0, 0]);
    assert_eq!(&rgba[160..164], &[18, 171, 52, 255]);
}
