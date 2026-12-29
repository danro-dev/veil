//! Receta probada el 28/12/2026 (WebView2 159, webview2-com 0.39.1, windows 0.62).
//! Página HTML local dibujada en un ContainerVisual, ratón reenviado, red bloqueada y suspensión.
//! Corre en una ventana propia. Colgarla del escritorio NO está probado: ver docs/desarrollo/plan/06-fondos.md.
//! La carpeta `scene/` con `index.html` va junto al directorio de trabajo.
use std::{mem::size_of, time::*};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::*,
    System::DispatcherQueueController,
    Win32::{
        Foundation::*,
        System::WinRT::{Composition::ICompositorDesktopInterop, *},
        UI::WindowsAndMessaging::*,
    },
    UI::Composition::Compositor,
};
use windows_numerics::Vector2;
fn pump(ms: u64) {
    let t = Instant::now();
    let mut m = MSG::default();
    while t.elapsed() < Duration::from_millis(ms) {
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
unsafe extern "system" fn p(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}
fn main() -> webview2_com::Result<()> {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
        let c = WNDCLASSW {
            lpfnWndProc: Some(p),
            lpszClassName: w!("VeilScene"),
            ..Default::default()
        };
        RegisterClassW(&c);
        let h = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("VeilScene"),
            w!("VEIL-PRUEBA escena"),
            WS_POPUP | WS_VISIBLE,
            200,
            200,
            640,
            360,
            None,
            None,
            None,
            None,
        )?;
        let _q: DispatcherQueueController =
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })?;
        let comp = Compositor::new()?;
        let target = comp
            .cast::<ICompositorDesktopInterop>()?
            .CreateDesktopWindowTarget(h, false)?;
        let root = comp.CreateContainerVisual()?;
        root.SetSize(Vector2 { X: 640., Y: 360. })?;
        target.SetRoot(&root)?;
        let t = Instant::now();
        let cwd = std::env::current_dir().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let data = HSTRING::from(cwd.join("wv").to_str().unwrap());
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |k| {
                CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &data, None, &k)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |e, env| {
                e?;
                let _ = tx.send(env.unwrap());
                Ok(())
            }),
        )?;
        let env: ICoreWebView2Environment3 = rx.recv().unwrap().cast()?;
        let (tx, rx) = std::sync::mpsc::channel();
        CreateCoreWebView2CompositionControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |k| {
                env.CreateCoreWebView2CompositionController(h, &k)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |e, v| {
                e?;
                let _ = tx.send(v.unwrap());
                Ok(())
            }),
        )?;
        let cc = rx.recv().unwrap();
        cc.SetRootVisualTarget(&root)?;
        let ctl: ICoreWebView2Controller = cc.cast()?;
        ctl.SetBounds(RECT {
            left: 0,
            top: 0,
            right: 640,
            bottom: 360,
        })?;
        ctl.SetIsVisible(true)?;
        let v = ctl.CoreWebView2()?;
        let v3: ICoreWebView2_3 = v.cast()?;
        v3.SetVirtualHostNameToFolderMapping(
            w!("escena.veil"),
            &HSTRING::from(cwd.join("scene").to_str().unwrap()),
            COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS,
        )?;
        // Todo lo que no salga del host virtual recibe 403.
        v.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        let env2 = v3.cast::<ICoreWebView2_2>()?.Environment()?;
        let mut tok = 0i64;
        v.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    let mut u = PWSTR::null();
                    a.Request()?.Uri(&mut u)?;
                    let s = take_pwstr(u);
                    if !s.starts_with("https://escena.veil/") {
                        let r =
                            env2.CreateWebResourceResponse(None, 403, w!("Bloqueado"), w!(""))?;
                        a.SetResponse(&r)?;
                    }
                }
                Ok(())
            })),
            &mut tok,
        )?;
        v.Navigate(w!("https://escena.veil/index.html"))?;
        pump(1500);
        println!("lista en {:?} (incluye 1,5 s de espera)", t.elapsed());
        v.PostWebMessageAsJson(w!("{\"kind\":\"media\"}"))?;
        for i in 0..5 {
            cc.SendMouseInput(
                COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE,
                COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
                0,
                POINT {
                    x: 100 + i * 10,
                    y: 80,
                },
            )?;
            pump(30);
        }
        println!("captura");
        pump(2500);
        ctl.SetIsVisible(false)?;
        let t = Instant::now();
        let r = TrySuspendCompletedHandler::wait_for_async_operation(
            Box::new(move |k| v3.TrySuspend(&k).map_err(webview2_com::Error::WindowsError)),
            Box::new(move |e, ok| {
                println!("suspendida {ok} {e:?} en {:?}", t.elapsed());
                Ok(())
            }),
        );
        println!("{r:?}");
        pump(1500);
        ctl.Close()?;
        Ok(())
    }
}
