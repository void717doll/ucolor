use crate::color::ARGB;
use crate::pixel::PixelSquare;

#[inline]
fn is_inside_circle(x: isize, y: isize, r: isize) -> bool {
    (x - r).pow(2) + (y - r).pow(2) < r.pow(2)
}

#[inline]
fn border_color(color: ARGB) -> u32 {
    if color.is_dark() {
        ARGB::WHITE.into()
    } else {
        ARGB::BLACK.into()
    }
}

pub fn draw_magnifying_glass(
    cursor: &mut PixelSquare<&mut [u32]>,
    screenshot: &PixelSquare<&[ARGB]>,
    pixel_size: usize,
) {
    assert!(pixel_size % 2 != 0, "pixel_size must be odd");
    assert!(cursor.width() % 2 != 0, "cursor.width must be odd");
    assert!(screenshot.width() % 2 != 0, "screenshot.width must be odd");

    let transparent: u32 = ARGB::TRANSPARENT.into();

    let pixel_size = pixel_size as isize;
    let cursor_width = cursor.width() as isize;
    let screenshot_width = screenshot.width() as isize;

    let border_width = 1;
    let border_radius = cursor_width / 2;
    let content_radius = border_radius - border_width;

    let cursor_center = cursor_width / 2;
    let cursor_center_pixel = cursor_center - pixel_size / 2;
    let screenshot_center = screenshot_width / 2;
    let offset = screenshot_center * pixel_size - cursor_center_pixel;

    for cx in 0..cursor_width {
        for cy in 0..cursor_width {
            // screenshot coordinates
            let sx = ((cx + offset) / pixel_size) as usize;
            let sy = ((cy + offset) / pixel_size) as usize;
            let screenshot_color = screenshot[(sx, sy)];

            // set cursor pixel
            cursor[(cx as usize, cy as usize)] = if is_inside_circle(cx, cy, content_radius) {
                let is_grid_line =
                    (cx + offset) % pixel_size == 0 || (cy + offset) % pixel_size == 0;

                if is_grid_line {
                    let is_center_x =
                        cx >= cursor_center_pixel && cx <= cursor_center_pixel + pixel_size;
                    let is_center_y =
                        cy >= cursor_center_pixel && cy <= cursor_center_pixel + pixel_size;

                    // center pixel's border color
                    if is_center_x && is_center_y {
                        border_color(screenshot_color)
                    } else {
                        // grid color
                        if screenshot_color.is_dark() {
                            screenshot_color.lighten(0.2).into()
                        } else {
                            screenshot_color.darken(0.2).into()
                        }
                    }
                } else {
                    screenshot_color.into()
                }
            } else if is_inside_circle(cx + border_width, cy + border_width, border_radius) {
                border_color(screenshot_color)
            } else {
                transparent
            };
        }
    }
}

pub fn draw_preview(
    cursor_pixels: &mut PixelSquare<&mut [u32]>,
    screenshot_pixels: &PixelSquare<&[ARGB]>,
) {
    // find out how large our pixels should be in the picker - this must be an odd number (so
    // there's a center pixel) and it must be slightly higher than the ratio between the
    // cursor and the screenshot (to account for integer division so no out of bounds accesses
    // occur when upscaling the image in `draw_magnifying_glass`)
    let mut pixel_size = cursor_pixels.width() / screenshot_pixels.width();
    if pixel_size % 2 == 0 {
        pixel_size += 1;
    } else {
        pixel_size += 2;
    }

    draw_magnifying_glass(cursor_pixels, screenshot_pixels, pixel_size);
}

#[derive(Clone, Copy)]
pub struct Preview {
    pub size: usize,
    pub sample: usize,
}

impl Preview {
    pub fn new(size: u32, scale: u32) -> anyhow::Result<Self> {
        use crate::util::EnsureOdd;
        anyhow::ensure!(
            size > 0 && scale > 0,
            "Scale and preview size must be positive"
        );
        let size = size.ensure_odd();
        Ok(Self {
            size: size as usize,
            sample: (size / scale).ensure_odd() as usize,
        })
    }

    // Native backends supply tightly packed RGB rows. The lens uses Xcursor's ARGB layout.
    pub fn render(self, rgb: &[u8]) -> Vec<u32> {
        let colors: Vec<_> = rgb
            .chunks_exact(3)
            .map(|p| ARGB::new(255, p[0], p[1], p[2]))
            .collect();
        let mut pixels = vec![0; self.size * self.size];
        draw_preview(
            &mut PixelSquare::new(&mut pixels[..], self.size),
            &PixelSquare::new(&colors[..], self.sample),
        );
        pixels
    }
}

#[test]
fn circle_keeps_center_and_orientation() {
    let lens = Preview::new(254, 8).unwrap();
    assert_eq!((lens.size, lens.sample), (255, 31));
    let mut rgb = vec![0; 31 * 31 * 3];
    let center = (15 * 31 + 15) * 3;
    rgb[center..center + 6].copy_from_slice(&[10, 20, 30, 100, 110, 120]);
    let image = lens.render(&rgb);
    assert_eq!(image[0], 0);
    assert_eq!(image[127 * 255 + 127], 0xff0a141e);
    assert_eq!(image[127 * 255 + 136], 0xff646e78);
}
