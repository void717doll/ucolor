// GTK is optional. X11-only systems can run the same binary without loading it.
use crate::{color::ARGB, draw::Preview, library::Library};
use anyhow::{ensure, Result};
use std::cell::Cell;
use std::os::raw::{c_char, c_ulong, c_void};
use std::ptr::null_mut;

type Ptr = *mut c_void;
type Handler = unsafe extern "C" fn(Ptr, Ptr, Ptr) -> i32;

// All the signals we connect take a widget, an event (or Cairo context)
// and user data, and return gboolean.
macro_rules! gtk_api {
    ($($name:ident($($arg:ty),*) $(-> $ret:ty)?;)+) => {
        struct Gtk {
            $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)+
        }

        impl Gtk {
            unsafe fn load() -> Result<Self> {
                let lib = Library::open(&["libgtk-3.so.0", "libgtk-3.so"])?;
                Ok(Self { $($name: lib.symbol(stringify!($name))?,)+ })
            }
        }
    };
}

gtk_api! {
    gtk_init_check(Ptr, Ptr) -> i32;
    gtk_window_new(i32) -> Ptr;
    gtk_window_set_title(Ptr, *const c_char);
    gtk_window_set_default_size(Ptr, i32, i32);
    gtk_window_fullscreen(Ptr);
    gtk_widget_add_events(Ptr, i32);
    gtk_widget_get_allocated_width(Ptr) -> i32;
    gtk_widget_get_allocated_height(Ptr) -> i32;
    gtk_widget_get_display(Ptr) -> Ptr;
    gtk_widget_get_window(Ptr) -> Ptr;
    gtk_widget_queue_draw(Ptr);
    gtk_widget_show_all(Ptr);
    gtk_widget_destroy(Ptr);
    gtk_main_iteration_do(i32) -> i32;
    g_signal_connect_data(Ptr, *const c_char, Handler, Ptr, Ptr, i32) -> c_ulong;
    g_memory_input_stream_new_from_data(*const u8, isize, Ptr) -> Ptr;
    g_object_unref(Ptr);
    gdk_pixbuf_new_from_stream(Ptr, Ptr, Ptr) -> Ptr;
    gdk_pixbuf_get_width(Ptr) -> i32;
    gdk_pixbuf_get_height(Ptr) -> i32;
    gdk_pixbuf_get_rowstride(Ptr) -> i32;
    gdk_pixbuf_get_n_channels(Ptr) -> i32;
    gdk_pixbuf_get_byte_length(Ptr) -> usize;
    gdk_pixbuf_get_pixels(Ptr) -> *mut u8;
    gdk_cursor_new_for_display(Ptr, i32) -> Ptr;
    gdk_window_set_cursor(Ptr, Ptr);
    gdk_event_get_coords(Ptr, *mut f64, *mut f64) -> i32;
    gdk_event_get_button(Ptr, *mut u32) -> i32;
    gdk_event_get_keyval(Ptr, *mut u32) -> i32;
    gdk_cairo_set_source_pixbuf(Ptr, Ptr, f64, f64);
    cairo_save(Ptr);
    cairo_restore(Ptr);
    cairo_translate(Ptr, f64, f64);
    cairo_scale(Ptr, f64, f64);
    cairo_paint(Ptr);
    cairo_image_surface_create(i32, i32, i32) -> Ptr;
    cairo_image_surface_get_data(Ptr) -> *mut u8;
    cairo_surface_mark_dirty(Ptr);
    cairo_surface_destroy(Ptr);
    cairo_set_source_surface(Ptr, Ptr, f64, f64);
}

struct Image<'a> {
    width: i32,
    height: i32,
    stride: usize,
    channels: usize,
    pixels: &'a [u8],
}

impl Image<'_> {
    fn pixel(&self, x: i32, y: i32) -> &[u8] {
        let row = y.clamp(0, self.height - 1) as usize;
        let column = x.clamp(0, self.width - 1) as usize;
        let start = row * self.stride + column * self.channels;
        &self.pixels[start..start + 3]
    }

    fn layout(&self, width: i32, height: i32) -> Layout {
        let scale = (width as f64 / self.width as f64).min(height as f64 / self.height as f64);
        Layout {
            scale,
            left: (width as f64 - self.width as f64 * scale) / 2.0,
            top: (height as f64 - self.height as f64 * scale) / 2.0,
        }
    }
}

struct Layout {
    scale: f64,
    left: f64,
    top: f64,
}

impl Layout {
    fn point(&self, image: &Image, x: f64, y: f64) -> Option<(i32, i32)> {
        let x = (x - self.left) / self.scale;
        let y = (y - self.top) / self.scale;
        if x >= 0.0 && x < image.width as f64 && y >= 0.0 && y < image.height as f64 {
            Some((x as i32, y as i32))
        } else {
            None
        }
    }
}

struct Picker<'a> {
    gtk: &'a Gtk,
    pixbuf: Ptr,
    image: Image<'a>,
    preview: Preview,
    position: Cell<Option<(i32, i32)>>,
    selected: Cell<Option<ARGB>>,
    done: Cell<bool>,
}

impl Picker<'_> {
    unsafe fn layout(&self, window: Ptr) -> Layout {
        self.image.layout(
            (self.gtk.gtk_widget_get_allocated_width)(window),
            (self.gtk.gtk_widget_get_allocated_height)(window),
        )
    }

    unsafe fn pointer(&self, window: Ptr, event: Ptr) -> Option<(i32, i32)> {
        let (mut x, mut y) = (0.0, 0.0);
        if (self.gtk.gdk_event_get_coords)(event, &mut x, &mut y) == 0 {
            return None;
        }
        self.layout(window).point(&self.image, x, y)
    }

    fn render(&self, x: i32, y: i32) -> Vec<u32> {
        let radius = (self.preview.sample / 2) as i32;
        let mut rgb = Vec::with_capacity(self.preview.sample * self.preview.sample * 3);
        for row in y - radius..=y + radius {
            for column in x - radius..=x + radius {
                rgb.extend_from_slice(self.image.pixel(column, row));
            }
        }
        self.preview.render(&rgb)
    }
}

unsafe extern "C" fn draw(window: Ptr, cr: Ptr, data: Ptr) -> i32 {
    let picker = &*data.cast::<Picker>();
    let gtk = picker.gtk;
    let layout = picker.layout(window);
    (gtk.cairo_save)(cr);
    (gtk.cairo_translate)(cr, layout.left, layout.top);
    (gtk.cairo_scale)(cr, layout.scale, layout.scale);
    (gtk.gdk_cairo_set_source_pixbuf)(cr, picker.pixbuf, 0.0, 0.0);
    (gtk.cairo_paint)(cr);
    (gtk.cairo_restore)(cr);

    if let Some((x, y)) = picker.position.get() {
        // The renderer already emits native-endian Cairo ARGB32 with binary alpha.
        let size = picker.preview.size as i32;
        let surface = (gtk.cairo_image_surface_create)(0, size, size);
        let pixels = (gtk.cairo_image_surface_get_data)(surface);
        if !pixels.is_null() {
            let lens = picker.render(x, y);
            std::ptr::copy_nonoverlapping(lens.as_ptr(), pixels.cast(), lens.len());
            (gtk.cairo_surface_mark_dirty)(surface);
            (gtk.cairo_set_source_surface)(
                cr,
                surface,
                layout.left + x as f64 * layout.scale - (size / 2) as f64,
                layout.top + y as f64 * layout.scale - (size / 2) as f64,
            );
            (gtk.cairo_paint)(cr);
        }
        (gtk.cairo_surface_destroy)(surface);
    }
    1
}

unsafe extern "C" fn motion(window: Ptr, event: Ptr, data: Ptr) -> i32 {
    let picker = &*data.cast::<Picker>();
    picker.position.set(picker.pointer(window, event));
    (picker.gtk.gtk_widget_queue_draw)(window);
    1
}

unsafe extern "C" fn click(window: Ptr, event: Ptr, data: Ptr) -> i32 {
    let picker = &*data.cast::<Picker>();
    let mut button = 0;
    (picker.gtk.gdk_event_get_button)(event, &mut button);
    if button == 1 {
        if let Some((x, y)) = picker.pointer(window, event) {
            let rgb = picker.image.pixel(x, y);
            picker
                .selected
                .set(Some(ARGB::new(255, rgb[0], rgb[1], rgb[2])));
        }
    }
    picker.done.set(true);
    1
}

unsafe extern "C" fn key(_: Ptr, event: Ptr, data: Ptr) -> i32 {
    let picker = &*data.cast::<Picker>();
    let mut keyval = 0;
    (picker.gtk.gdk_event_get_keyval)(event, &mut keyval);
    if keyval == 0xff1b {
        picker.done.set(true);
    }
    1
}

unsafe extern "C" fn close(_: Ptr, _: Ptr, data: Ptr) -> i32 {
    (&*data.cast::<Picker>()).done.set(true);
    1
}

pub fn pick(
    preview: Preview,
    capture: impl FnOnce() -> Result<Option<Vec<u8>>>,
) -> Result<Option<ARGB>> {
    unsafe {
        let gtk = Gtk::load()?;
        ensure!(
            (gtk.gtk_init_check)(null_mut(), null_mut()) != 0,
            "GTK could not open the display"
        );
        // Avoid requesting a screenshot if this desktop cannot show the lens.
        let png = match capture()? {
            Some(bytes) => bytes,
            None => return Ok(None),
        };
        let stream =
            (gtk.g_memory_input_stream_new_from_data)(png.as_ptr(), png.len() as isize, null_mut());
        let pixbuf = (gtk.gdk_pixbuf_new_from_stream)(stream, null_mut(), null_mut());
        (gtk.g_object_unref)(stream);
        ensure!(!pixbuf.is_null(), "GTK could not decode the screenshot");
        drop(png);
        let result = show(&gtk, pixbuf, preview);
        (gtk.g_object_unref)(pixbuf);
        result
    }
}

unsafe fn show(gtk: &Gtk, pixbuf: Ptr, preview: Preview) -> Result<Option<ARGB>> {
    let len = (gtk.gdk_pixbuf_get_byte_length)(pixbuf);
    // Materialize any read-only storage before taking a view across GTK draws.
    let pixels = (gtk.gdk_pixbuf_get_pixels)(pixbuf);
    ensure!(
        !pixels.is_null() && len <= isize::MAX as usize,
        "Invalid screenshot data"
    );
    let image = Image {
        width: (gtk.gdk_pixbuf_get_width)(pixbuf),
        height: (gtk.gdk_pixbuf_get_height)(pixbuf),
        stride: (gtk.gdk_pixbuf_get_rowstride)(pixbuf) as usize,
        channels: (gtk.gdk_pixbuf_get_n_channels)(pixbuf) as usize,
        pixels: std::slice::from_raw_parts(pixels, len),
    };
    ensure!(
        image.width > 0
            && image.height > 0
            && matches!(image.channels, 3 | 4)
            && (image.height as usize - 1)
                .saturating_mul(image.stride)
                .saturating_add((image.width as usize).saturating_mul(image.channels))
                <= len,
        "Invalid screenshot dimensions"
    );
    let window = (gtk.gtk_window_new)(0);
    ensure!(!window.is_null(), "GTK could not create a picker window");
    (gtk.gtk_window_set_title)(window, b"UColor\0".as_ptr().cast());
    (gtk.gtk_window_set_default_size)(window, image.width, image.height);
    (gtk.gtk_window_fullscreen)(window);
    (gtk.gtk_widget_add_events)(window, 4 | 256); // Pointer motion and button press.

    let picker = Picker {
        gtk,
        pixbuf,
        image,
        preview,
        position: Cell::new(None),
        selected: Cell::new(None),
        done: Cell::new(false),
    };
    // GTK calls these on this thread only. Destroy the window and its signal
    // handlers before the picker or the screenshot can go out of scope.
    let data = &picker as *const Picker as Ptr;
    let signals: &[(&[u8], Handler)] = &[
        (b"draw\0", draw),
        (b"motion-notify-event\0", motion),
        (b"button-press-event\0", click),
        (b"key-press-event\0", key),
        (b"delete-event\0", close),
    ];
    for &(name, handler) in signals {
        (gtk.g_signal_connect_data)(window, name.as_ptr().cast(), handler, data, null_mut(), 0);
    }
    (gtk.gtk_widget_show_all)(window);
    let cursor = (gtk.gdk_cursor_new_for_display)((gtk.gtk_widget_get_display)(window), -2);
    if !cursor.is_null() {
        (gtk.gdk_window_set_cursor)((gtk.gtk_widget_get_window)(window), cursor);
        (gtk.g_object_unref)(cursor);
    }
    while !picker.done.get() {
        (gtk.gtk_main_iteration_do)(1);
    }
    (gtk.gtk_widget_destroy)(window);
    Ok(picker.selected.get())
}

#[test]
fn scaled_image_ignores_padding_and_clamps_lens_samples() {
    let image = Image {
        width: 2,
        height: 1,
        stride: 8,
        channels: 4,
        pixels: &[1, 2, 3, 255, 4, 5, 6, 255],
    };
    let layout = image.layout(300, 300);
    assert_eq!(layout.point(&image, 150.0, 150.0), Some((1, 0)));
    assert_eq!(layout.point(&image, 149.0, 75.0), Some((0, 0)));
    assert_eq!(layout.point(&image, 150.0, 74.0), None);
    assert_eq!(layout.point(&image, 150.0, 225.0), None);
    assert_eq!(image.pixel(-2, 0), &[1, 2, 3]);
    assert_eq!(image.pixel(5, 2), &[4, 5, 6]);
}

#[test]
fn rgb_samples_skip_stride_padding() {
    let image = Image {
        width: 1,
        height: 2,
        stride: 4,
        channels: 3,
        pixels: &[1, 2, 3, 0, 4, 5, 6],
    };
    assert_eq!(image.pixel(0, 1), &[4, 5, 6]);
}
