//! Indicador breve de volumen, brillo, mayúsculas o canción. Una sola ventana: lo que llega
//! mientras está a la vista cambia lo que muestra.
use crate::{
    audio::Sound,
    cursor,
    glass::{self, Shape},
    media, monitor_at, motion,
    motion::Presence,
    overlay, visible, Canvas, Theme, Ui,
};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

pub const TICK: usize = 20;
/// Lo que queda a la vista después del último cambio.
const STAY: u32 = 1200;
/// Un texto se lee más despacio que un nivel.
const READ: u32 = 3200;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Osd {
    pub on: bool,
    /// También con lo que se cambia fuera de VEIL.
    pub always: bool,
    /// bottom, top o corner.
    pub place: String,
    /// bar, circle o number.
    pub style: String,
    pub size: f32,
}
impl Default for Osd {
    fn default() -> Self {
        Self {
            on: true,
            always: false,
            place: "bottom".into(),
            style: "bar".into(),
            size: 1.,
        }
    }
}
#[derive(Clone)]
pub enum Show {
    Volume(Sound),
    Light(u8),
    Caps(bool),
    Song(Box<media::Session>),
    /// Icono, texto y un color de muestra.
    Said(&'static str, String, Option<u32>),
}
impl Show {
    /// Los niveles admiten los tres estilos. El resto siempre es una píldora con texto.
    pub fn level(&self) -> Option<(&'static str, u8, bool)> {
        match self {
            Self::Volume(s) => {
                let icon = match s.value {
                    _ if s.muted => "\u{e74f}",
                    0 => "\u{e992}",
                    1..=33 => "\u{e993}",
                    34..=66 => "\u{e994}",
                    _ => "\u{e995}",
                };
                Some((icon, s.value, s.muted))
            }
            Self::Light(v) => Some(("\u{e706}", *v, false)),
            _ => None,
        }
    }
    /// Lo que no es un nivel, en un renglón: símbolo, texto y color.
    pub fn said(&self) -> (&'static str, String, Option<u32>) {
        let (text, _) = self.words();
        match self {
            Self::Said(icon, _, color) => (icon, text, *color),
            Self::Song(_) => ("\u{e8d6}", text, None),
            _ => ("\u{e84b}", text, None),
        }
    }
    fn size(&self, style: &str, b: &Canvas) -> [i32; 2] {
        match (self.level(), style) {
            (Some(_), "circle") => [112, 112],
            (Some(_), "number") => [132, 56],
            (Some(_), _) => [264, 48],
            (None, _) => {
                let (text, more) = self.words();
                let wide = b.measure(&text, 14, true).max(b.measure(&more, 12, false));
                [(wide + 84).clamp(160, 380), 56]
            }
        }
    }
    fn words(&self) -> (String, String) {
        match self {
            Self::Caps(true) => (tr!("Mayúsculas activadas").into(), String::new()),
            Self::Caps(false) => (tr!("Mayúsculas desactivadas").into(), String::new()),
            Self::Song(s) => (s.title.clone(), s.artist.clone()),
            Self::Said(_, text, _) => (text.clone(), String::new()),
            _ => Default::default(),
        }
    }
    pub fn draw(&self, b: &Canvas, t: &Theme, style: &str, [w, h]: [i32; 2]) {
        let r = h.min(56) / 2;
        b.clear();
        b.pane([0, 0, w, h], r, t.panel, t, 1.);
        let Some((icon, value, off)) = self.level() else {
            return self.pill(b, t, [w, h]);
        };
        let col = if off { t.muted } else { t.accent };
        let number = value.to_string();
        match style {
            "circle" => {
                let side = (w - 32) as f32;
                let part = 360. * value as f32 / 100.;
                b.arc([16., 16., side], 6., [0., 360.], t.soft(0.16));
                if value > 0 {
                    b.arc([16., 16., side], 6., [0., part], col)
                }
                b.glyph(icon, [0, 26, w, 34], 22, t.fg);
                b.figures(&number, [0, 60, w, 24], 15, t.fg, true)
            }
            "number" => {
                b.glyph(icon, [12, 0, 44, h], 20, col);
                b.figures(&number, [54, 0, w - 64, h], 26, t.fg, true)
            }
            _ => {
                b.glyph(icon, [8, 0, 40, h], 17, t.fg);
                let (x, wide) = (52, w - 52 - 54);
                b.rect(x, h / 2 - 3, wide, 6, 3, t.soft(0.16));
                let full = wide * value as i32 / 100;
                if full > 0 {
                    b.rect(x, h / 2 - 3, full.max(6), 6, 3, col)
                }
                b.figures(&number, [w - 50, 0, 40, h], 14, t.fg, true)
            }
        }
    }
    fn pill(&self, b: &Canvas, t: &Theme, [w, h]: [i32; 2]) {
        let (text, more) = self.words();
        let area = [12, (h - 36) / 2, 36, 36];
        match self {
            Self::Song(s) => match &s.cover {
                Some(cover) => b.cover(cover, area, 8, t),
                None => b.glyph("\u{e8d6}", area, 17, t.accent),
            },
            Self::Said(_, _, Some(color)) => {
                b.rect(area[0] + 4, area[1] + 4, 28, 28, 14, *color);
                b.outline([area[0] + 4, area[1] + 4, 28, 28], 14, t.soft(0.4))
            }
            Self::Said(icon, ..) => b.glyph(icon, area, 17, t.accent),
            _ => b.glyph("\u{e84b}", area, 17, t.accent),
        }
        let (x, wide) = (58, w - 74);
        if more.is_empty() {
            b.text(&text, [x, 0, wide, h], 14, t.fg, true, false)
        } else {
            b.text(&text, [x, h / 2 - 20, wide, 20], 14, t.fg, true, false);
            b.text(&more, [x, h / 2, wide, 18], 12, t.muted, false, false)
        }
    }
}
/// Esquina de la píldora dentro del área útil.
fn corner(place: &str, a: &RECT, [w, h]: [i32; 2], air: i32) -> [i32; 2] {
    let middle = (a.left + a.right - w) / 2;
    match place {
        "top" => [middle, a.top + air],
        "corner" => [a.right - w - air / 2, a.top + air / 2],
        _ => [middle, a.bottom - h - air],
    }
}
pub struct Pill {
    pub hwnd: HWND,
    canvas: Canvas,
    at: [i32; 2],
    pub what: Option<Show>,
    pub enter: Presence,
}
impl Pill {
    pub fn new() -> Self {
        Self {
            hwnd: overlay(tr!("VEIL · Indicador")),
            canvas: Canvas::new(1, 1),
            at: [0; 2],
            what: None,
            enter: Presence::default(),
        }
    }
    pub fn present(&self) {
        let (alpha, [x, y]) = (self.enter.alpha(), self.at);
        let (w, h) = (self.canvas.w, self.canvas.h);
        let r = Shape::Round(h.min((56. * self.canvas.zoom()) as i32) / 2);
        glass::place(self.hwnd, [x, y, w, h], [0, 0, w, h], r, alpha);
        self.canvas.present(self.hwnd, x, y, alpha);
    }
    pub fn hide(&mut self) {
        self.enter.set(false, false);
        self.what = None;
        visible(self.hwnd, false)
    }
    pub fn gone(&mut self) {
        if self.enter.gone() {
            self.hide()
        }
    }
    #[cfg(debug_assertions)]
    pub fn place(&self) -> (HWND, [i32; 4]) {
        (
            self.hwnd,
            [self.at[0], self.at[1], self.canvas.w, self.canvas.h],
        )
    }
}
/// Si corresponde mostrarlo: lo propio siempre, lo ajeno solo si se pidió.
fn wanted(c: &Osd, own: bool, full: bool) -> bool {
    c.on && !full && (own || c.always)
}
impl Ui {
    /// `own` dice si el cambio se hizo desde VEIL.
    pub fn osd(&mut self, what: Show, own: bool) {
        // Con el panel abierto el cambio ya se ve en él.
        let seen = self.opened() && matches!(what, Show::Volume(_) | Show::Light(_));
        if !wanted(&self.c.osd, own, self.full) || seen {
            return;
        }
        self.pop(what)
    }
    /// Lo que VEIL tiene que contar aunque el indicador esté apagado.
    pub fn tell(&mut self, icon: &'static str, text: &str, color: Option<u32>) {
        self.pop(Show::Said(icon, text.into(), color))
    }
    fn pop(&mut self, what: Show) {
        if self.island_takes(&what) {
            return;
        }
        let screens = crate::displays();
        let id = monitor_at(cursor());
        let d = *screens.iter().find(|d| d.id == id).unwrap_or(&screens[0]);
        let o = &self.c.osd;
        let k = d.scale * o.size * self.c.text();
        let size = what.size(&o.style, &self.canvas);
        let [w, h] = size.map(|v| (v as f32 * k).round() as i32);
        if (self.pill.canvas.w, self.pill.canvas.h) != (w, h) {
            self.pill.canvas = Canvas::new(w, h)
        }
        self.pill.canvas.scale(k);
        what.draw(&self.pill.canvas, &self.t, &o.style, size);
        // El dock vive abajo: la píldora queda por encima de él.
        let mut air = (28. * d.scale) as i32;
        if o.place == "bottom" && self.screen.0 == d.id && !self.l.edge.tall() {
            let rest = self.dock_rest();
            if self.l.edge == crate::Edge::Bottom {
                air += (d.work.bottom - rest.top).max(0)
            }
        }
        self.pill.at = corner(&o.place, &d.work, [w, h], air);
        let read = matches!(what, Show::Said(..) | Show::Song(_));
        self.pill.what = Some(what);
        self.pill.enter.set(true, motion::allowed(&self.c));
        self.pill.present();
        visible(self.pill.hwnd, true);
        crate::raise(self.pill.hwnd);
        unsafe {
            SetTimer(self.dock, TICK, if read { READ } else { STAY }, None);
        }
        self.animate()
    }
    pub fn osd_tick(&mut self) {
        unsafe {
            KillTimer(self.dock, TICK);
        }
        self.pill.enter.set(false, motion::allowed(&self.c));
        self.pill.gone();
        self.animate()
    }
    pub fn preview_osd(&mut self) {
        let mut song = media::sample();
        song.title = tr!("Una canción de prueba").into();
        let sound = |value, muted| Show::Volume(Sound { value, muted });
        for (name, style, what) in [
            ("barra", "bar", sound(64, false)),
            ("barra-mudo", "bar", sound(64, true)),
            ("circulo", "circle", sound(35, false)),
            ("numero", "number", Show::Light(80)),
            ("mayusculas", "bar", Show::Caps(true)),
            ("cancion", "bar", Show::Song(Box::new(song))),
            (
                "color",
                "bar",
                Show::Said("", tr!("Copiado #8fd6a8").into(), Some(0xff8f_d6a8)),
            ),
        ] {
            let size = what.size(style, &self.canvas);
            let b = Canvas::new(size[0] * 2, size[1] * 2);
            b.scale(2.);
            what.draw(&b, &self.t, style, size);
            b.save(&format!("indicador-{name}.preview.png"))
        }
    }
}
pub fn valid(c: &Osd) -> bool {
    matches!(c.place.as_str(), "bottom" | "top" | "corner")
        && matches!(c.style.as_str(), "bar" | "circle" | "number")
}
#[test]
fn only_own_changes_by_default() {
    let mut c = Osd::default();
    assert!(wanted(&c, true, false) && !wanted(&c, false, false));
    c.always = true;
    assert!(wanted(&c, false, false) && !wanted(&c, false, true));
    c.on = false;
    assert!(!wanted(&c, true, false));
}
#[test]
fn it_stays_inside() {
    let a = RECT {
        left: -1920,
        top: 100,
        right: 0,
        bottom: 1180,
    };
    for place in ["top", "bottom", "corner"] {
        let [x, y] = corner(place, &a, [264, 48], 28);
        assert!(x >= a.left && x + 264 <= a.right, "{place}");
        assert!(y >= a.top && y + 48 <= a.bottom, "{place}");
    }
}
