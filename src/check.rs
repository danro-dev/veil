//! Local interactive smoke check. Dispatch only to VEIL; no simulated system input.
use crate::{active, Action, Page, Ui, WindowId};
use windows_sys::Win32::{
    Graphics::Dwm::DwmFlush,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

impl Ui {
    pub fn check_overview(&mut self) {
        self.bind();
        println!("Registro: {}", self.binding.label());
        assert!(!self.binding.conflict);
        let previous = active();
        self.open(Page::Overview);
        assert!(self.in_view());
        assert_eq!(self.origin, WindowId::get(previous));
        let hw = self.view.hwnd;
        let event = |message, key| MSG {
            hwnd: hw,
            message,
            wParam: key,
            ..Default::default()
        };
        let mut paint = MSG::default();
        unsafe {
            assert_ne!(
                PeekMessageW(&mut paint, hw, WM_PAINT, WM_PAINT, PM_REMOVE),
                0
            );
            assert!(self.handle(&paint));
            DwmFlush();
        }
        let granted = active() == hw as isize;
        println!(
            "Foco concedido por Windows: {granted}; miniaturas activas: {}",
            self.view.live_count()
        );
        let before = self.view.search.current();
        for c in "ajustes".chars() {
            self.handle(&event(WM_CHAR, c as usize));
        }
        assert!(self
            .view
            .search
            .rows
            .iter()
            .any(|r| r.action == Action::Page(Page::Settings)));
        assert_eq!(self.view.live_count(), 0);
        for _ in 0..7 {
            self.handle(&event(WM_CHAR, 8));
        }
        assert_eq!(before, self.view.search.current());
        self.handle(&event(WM_KEYDOWN, VK_ESCAPE as usize));
        assert!(!self.opened());
        assert_eq!(self.view.live_count(), 0);
        println!(
            "Foco original conservado o restaurado: {}",
            active() == previous
        );
        let _registration = self.drag.register(self.dock).unwrap();
        self.open(Page::System);
        let panel = self.popup;
        let key = |vk: u16| MSG {
            hwnd: panel,
            message: WM_KEYDOWN,
            wParam: vk as usize,
            ..Default::default()
        };
        assert!(self.handle(&key(VK_TAB)));
        assert_eq!(self.panel.keyboard, Some(0));
        self.handle(&key(VK_RIGHT));
        self.handle(&key(VK_RETURN));
        assert_eq!(self.panel.page, Page::Settings);
        self.action(Action::Page(Page::Calendar));
        self.action(Action::Month(-1));
        assert_eq!(self.panel.month, -1);
        self.action(Action::Month(0));
        assert_eq!(self.panel.month, 0);
        self.handle(&key(VK_ESCAPE));
        assert!(!self.opened());
        println!("Paneles: navegación, calendario y cierre correctos; registro de arrastre activo");
    }
}
