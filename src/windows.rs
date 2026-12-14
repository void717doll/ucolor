use crate::color::ARGB;
use crate::draw::Preview;
use anyhow::{ensure, Context, Result};
use std::ptr::{copy_nonoverlapping, null, null_mut};
use winapi::shared::windef::{HCURSOR, HWND, POINT};
use winapi::um::dwmapi::DwmFlush;
use winapi::um::winbase::{GlobalAlloc, GlobalFree, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use winapi::um::wingdi::*;
use winapi::um::winuser::*;

struct Window(HWND);

impl Window {
    fn new() -> Result<Self> {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                null(),
                WS_POPUP | SS_NOTIFY,
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        ensure!(!hwnd.is_null(), "Could not create the picker window");
        Ok(Self(hwnd))
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

struct Lens(HCURSOR);

impl Drop for Lens {
    fn drop(&mut self) {
        unsafe {
            SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            if !self.0.is_null() {
                DestroyCursor(self.0);
            }
        }
    }
}

impl Lens {
    unsafe fn update(&mut self, p: POINT, preview: Preview) -> Result<()> {
        let side = preview.sample as i32;
        let screen = GetDC(null_mut());
        ensure!(!screen.is_null(), "Could not access the screen");
        let dc = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = side;
        info.bmiHeader.biHeight = -side;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let dib = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut rgb = Vec::with_capacity(preview.sample * preview.sample * 3);
        if !dc.is_null() && !dib.is_null() {
            let old = SelectObject(dc, dib as _);
            if BitBlt(
                dc,
                0,
                0,
                side,
                side,
                screen,
                p.x - side / 2,
                p.y - side / 2,
                SRCCOPY,
            ) != 0
            {
                GdiFlush();
                for pixel in std::slice::from_raw_parts(
                    bits as *const u8,
                    preview.sample * preview.sample * 4,
                )
                .chunks_exact(4)
                {
                    rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
                }
            }
            SelectObject(dc, old);
        }
        DeleteObject(dib as _);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        ensure!(!rgb.is_empty(), "Could not capture the preview");

        let image = preview.render(&rgb);
        let size = preview.size as i32;
        let mut icon = ICONINFO {
            fIcon: 0,
            xHotspot: size as u32 / 2,
            yHotspot: size as u32 / 2,
            hbmColor: CreateBitmap(size, size, 1, 32, image.as_ptr() as _),
            hbmMask: CreateBitmap(size, size, 1, 1, null()),
        };
        let cursor = CreateIconIndirect(&mut icon);
        DeleteObject(icon.hbmColor as _);
        DeleteObject(icon.hbmMask as _);
        ensure!(!cursor.is_null(), "Could not create the preview cursor");
        SetCursor(cursor);
        if !self.0.is_null() {
            DestroyCursor(self.0);
        }
        self.0 = cursor;
        Ok(())
    }
}

pub fn pick(preview: Preview) -> Result<Option<ARGB>> {
    unsafe {
        SetProcessDPIAware();
        let window = Window::new()?;
        // Nonzero alpha catches clicks without activating the window underneath.
        ensure!(
            SetLayeredWindowAttributes(window.0, 0, 1, LWA_ALPHA) != 0,
            "Could not show the picker"
        );
        ShowWindow(window.0, SW_SHOW);
        SetForegroundWindow(window.0);
        let mut lens = Lens(null_mut());
        let mut position = POINT { x: 0, y: 0 };
        GetCursorPos(&mut position);
        lens.update(position, preview)?;
        let mut msg: MSG = std::mem::zeroed();
        loop {
            let status = GetMessageW(&mut msg, null_mut(), 0, 0);
            ensure!(status >= 0, "Could not read picker input");
            if status == 0 {
                return Ok(None);
            }
            match msg.message {
                WM_LBUTTONDOWN => break,
                WM_RBUTTONDOWN | WM_CLOSE => return Ok(None),
                WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize => return Ok(None),
                WM_MOUSEMOVE => {
                    lens.update(msg.pt, preview)?;
                }
                _ => {
                    DispatchMessageW(&msg);
                }
            }
        }
        let POINT { x, y } = msg.pt;
        drop(window);
        DwmFlush();
        let dc = GetDC(null_mut());
        ensure!(!dc.is_null(), "Could not access the screen");
        let pixel = GetPixel(dc, x, y);
        ReleaseDC(null_mut(), dc);
        ensure!(pixel != CLR_INVALID, "Could not sample the pixel");
        let [r, g, b, _] = pixel.to_le_bytes();
        Ok(Some(ARGB::new(255, r, g, b)))
    }
}

pub fn copy(_: crate::picker::Selection, text: &str) -> Result<()> {
    let owner = Window::new()?;
    let data: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        ensure!(!memory.is_null(), "Could not allocate clipboard text");
        let dest = GlobalLock(memory) as *mut u16;
        if dest.is_null() {
            GlobalFree(memory);
            anyhow::bail!("Could not lock clipboard text");
        }
        copy_nonoverlapping(data.as_ptr(), dest, data.len());
        GlobalUnlock(memory);
        // Another application may hold the clipboard briefly after a click.
        for attempt in 0..=5 {
            if OpenClipboard(owner.0) != 0 {
                let result = if EmptyClipboard() == 0 {
                    Err(std::io::Error::last_os_error()).context("Could not clear the clipboard")
                } else if SetClipboardData(CF_UNICODETEXT, memory).is_null() {
                    Err(std::io::Error::last_os_error()).context("Could not set clipboard text")
                } else {
                    Ok(())
                };
                CloseClipboard();
                // Windows owns the allocation only after SetClipboardData succeeds.
                if result.is_err() {
                    GlobalFree(memory);
                }
                return result;
            }
            if attempt < 5 {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        let error = std::io::Error::last_os_error();
        GlobalFree(memory);
        Err(error).context("Could not open the clipboard")
    }
}
