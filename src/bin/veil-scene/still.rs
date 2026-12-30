//! Con el movimiento reducido en Windows se muestra solo la vista fija: sin navegador.
use crate::{create, desk, exit, scene, window, Args, END};
use std::{cell::RefCell, io::BufRead, ptr::null_mut};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
use windows_sys::Win32::Graphics::{Gdi, GdiPlus::*};

thread_local! {static IMAGE: RefCell<*mut GpImage> = const { RefCell::new(null_mut()) };}

pub fn show(args: &Args) {
    unsafe {
        let start = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0;
        GdiplusStartup(&mut token, &start, null_mut());
        let path = args.scene.join(scene::PICTURE);
        let path: Vec<u16> = path.to_string_lossy().encode_utf16().chain([0]).collect();
        let mut image = null_mut();
        if GdipLoadImageFromFile(path.as_ptr(), &mut image) != 0 {
            std::process::exit(2)
        }
        IMAGE.set(image);
        let mut first = None;
        for (area, _) in &args.zones {
            let Some(h) = create(window, args.place, *area, false, "VEIL · Escena quieta") else {
                std::process::exit(exit::NO_DESK)
            };
            if !desk::put(h, args.place, *area) {
                std::process::exit(exit::NO_DESK)
            }
            paint(h);
            first.get_or_insert(h);
        }
        let owner = first.unwrap_or_default().0 as isize;
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                if line.is_err() {
                    break;
                }
            }
            let _ = PostMessageW(Some(HWND(owner as *mut _)), END, WPARAM(0), LPARAM(0));
        });
        println!(r#"{{"kind":"lista","zona":0}}"#);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
            if m.message == WM_PAINT {
                paint(m.hwnd)
            }
        }
    }
}
/// Cubre la zona sin deformar la imagen.
fn paint(h: HWND) {
    unsafe {
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        let dc = Gdi::GetDC(h.0.cast());
        let mut g = null_mut();
        if GdipCreateFromHDC(dc, &mut g) == 0 {
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            let (w, height) = (r.right as f32, r.bottom as f32);
            let k = (w / 640.).max(height / 360.);
            let (iw, ih) = (640. * k, 360. * k);
            IMAGE.with_borrow(|image| {
                GdipDrawImageRect(g, *image, (w - iw) / 2., (height - ih) / 2., iw, ih);
            });
            GdipDeleteGraphics(g);
        }
        Gdi::ReleaseDC(h.0.cast(), dc);
    }
}
