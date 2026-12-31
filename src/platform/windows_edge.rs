//! The edge of the sidebar that is open over a page: a line, and a shadow that falls on the page. A
//! view can't draw over another one with transparency, so it is a small window of its own between them,
//! which exists only while the sidebar is open. It never gets the pointer or the keyboard.

use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_TOP, SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos, ULW_ALPHA,
    UpdateLayeredWindow, WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};
use windows::core::w;

use crate::drawer::EdgeLook;

pub struct DrawerEdge {
    window: HWND,
    width: i32,
    left: bool,
}

impl DrawerEdge {
    pub fn new(window: &Window, look: &EdgeLook) -> Option<Self> {
        let pixels = look.pixels();
        let (width, height) = (look.width() as i32, look.height as i32);
        // SAFETY: plain calls with handles that live until they are given back below. The picture has
        // exactly `width * height` pixels of 4 bytes, and `pixels` one row of them.
        unsafe {
            let strip = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                w!("STATIC"),
                None,
                WS_CHILD,
                0,
                0,
                width,
                height,
                Some(HWND(window.hwnd() as _)),
                None,
                None,
                None,
            )
            .inspect_err(|e| tracing::debug!("no edge for the sidebar: {e}"))
            .ok()?;
            let edge = Self { window: strip, width, left: look.left };
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let picture = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let rows = std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), (width * height) as usize);
            rows.chunks_exact_mut(width as usize).for_each(|row| row.copy_from_slice(&pixels));
            let canvas = CreateCompatibleDC(None);
            let before = SelectObject(canvas, picture.into());
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            };
            let drawn = UpdateLayeredWindow(
                strip,
                None,
                None,
                Some(&SIZE { cx: width, cy: height }),
                Some(canvas),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(canvas, before);
            let _ = DeleteDC(canvas);
            let _ = DeleteObject(picture.into());
            drawn.inspect_err(|e| tracing::debug!("the edge of the sidebar was not drawn: {e}")).ok()?;
            Some(edge)
        }
    }

    /// Put it where the sidebar ends, over the pages.
    pub fn place(&self, x: i32, y: i32) {
        let x = if self.left { x } else { x - self.width };
        // SAFETY: our own live window.
        unsafe {
            let _ = SetWindowPos(self.window, Some(HWND_TOP), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
}

impl Drop for DrawerEdge {
    fn drop(&mut self) {
        // SAFETY: our own window, on the thread that made it. The parent may have ended it already.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}
