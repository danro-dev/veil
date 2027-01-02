//! Barra superior. Todas las medidas salen de la configuración y del DPI del monitor.
use crate::{
    catalog,
    draw::steady,
    glass::Shape,
    mascot,
    modules::{self, Lists, Module, Spot, Want},
    panel::{Action, Page},
    system::{self, Command as Cmd},
    theme::{alpha, Config},
    Cache, Canvas, Entry, Theme, WindowId,
};
use Action::{Page as Open, System as Key};

/// Medidas en píxeles físicos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// Alto de la franja con controles.
    pub body: i32,
    /// Separación con la pantalla en la forma flotante.
    pub inset: i32,
    /// Radio de la curva, por debajo de la franja o en sus esquinas.
    pub curve: i32,
    float: bool,
    pub icon: i32,
    pub text: i32,
    /// Aire entre módulos.
    pub gap: i32,
    scale: f32,
}
impl Metrics {
    pub fn new(c: &Config, scale: f32) -> Self {
        let px = |v: f32| (v * scale).round() as i32;
        let body = px(c.bar_height as f32);
        // Misma paridad que la franja: el icono queda centrado en píxeles enteros.
        let even = |v: i32| v - ((v ^ body) & 1);
        let float = c.bar_shape == "float";
        Self {
            body,
            float,
            inset: if float { px(5.) } else { 0 },
            curve: if c.bar_shape == "flat" {
                0
            } else {
                px(c.bar_curve as f32)
            },
            icon: even(px(c.bar_icons as f32).min(body - px(5.)).max(8)),
            // Con texto grande de Windows crece hasta donde entra en la franja.
            text: px((c.bar_height as f32 * 0.47).clamp(9.5, 14.) * c.text())
                .min((body as f32 * 0.66) as i32),
            gap: px(c.bar_gap as f32 / 2.),
            scale,
        }
    }
    /// Alto de la superficie, incluida la curva que cuelga de la franja.
    pub fn surface(&self) -> i32 {
        self.face() + if self.float { 0 } else { self.curve }
    }
    /// Alto de la ventana con controles. Lo que sobra de la superficie es la curva.
    pub fn face(&self) -> i32 {
        self.inset + self.body
    }
    /// Silueta de la barra dentro de su superficie, para el desenfoque.
    pub fn outline(&self, w: i32) -> ([i32; 4], Shape) {
        if self.float {
            let area = [self.inset, self.inset, w - 2 * self.inset, self.body];
            (area, Shape::Round(self.curve.min(self.body / 2)))
        } else {
            ([0, 0, w, self.surface()], Shape::Hug(self.body))
        }
    }
    /// Alto que se pide a Windows. La curva se dibuja sobre las ventanas.
    pub fn reserve(&self) -> i32 {
        self.body + self.inset * 2
    }
    pub fn px(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }
}

/// Lo que hay bajo cada punto del último cuadro.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub x: i32,
    pub w: i32,
    pub left: Action,
    pub right: Action,
    pub module: Module,
}
#[derive(Default)]
pub struct Targets {
    pub list: Vec<Target>,
    /// Recorrido y avance de la canción, en píxeles.
    pub progress: Option<(i32, i32)>,
    /// La mascota del asistente: lo que hay atrás y dónde va.
    pub pet: Option<(crate::draw::Patch, [f32; 3])>,
}
impl Targets {
    pub fn find(&self, x: i32) -> Option<&Target> {
        self.list
            .iter()
            .rev()
            .find(|t| (t.x..t.x + t.w).contains(&x))
    }
    #[cfg(test)]
    pub fn hit(&self, x: i32, right: bool) -> Option<Action> {
        self.find(x)
            .map(|t| if right { &t.right } else { &t.left }.clone())
    }
    /// Inicio del control bajo el puntero. Identifica el realce aunque dos hagan lo mismo.
    pub fn slot(&self, x: i32) -> Option<i32> {
        self.find(x).map(|t| t.x)
    }
}
/// Control bajo el puntero, avance de su realce de 0 a 1 y si está pulsado.
pub type Glow = Option<(i32, f32, bool)>;

#[derive(Clone, Copy)]
pub struct State<'a> {
    pub apps: &'a [Entry],
    pub media: Option<&'a crate::media::Session>,
    pub visible: bool,
    pub media_in: f32,
    pub active: isize,
    pub status: &'a system::Status,
    pub glow: Glow,
    /// Control elegido con el teclado, por su lugar en la lista.
    pub focus: Option<usize>,
    pub lists: &'a Lists,
    /// Hora en la segunda zona, si hay una elegida.
    pub zone: Option<(u16, u16)>,
    /// Ancho que ocupa la isla en el medio.
    pub hole: i32,
    /// Lo próximo del calendario, si hay algo pronto.
    pub event: Option<&'a crate::agenda::Coming>,
    /// El asistente está abierto, escuchando o contestando.
    pub mind: bool,
}
/// Textos y medidas que varios módulos consultan al pedir lugar y al dibujarse.
struct Facts<'a> {
    slot: i32,
    title: &'a str,
    long: String,
    short: String,
    zone: String,
    battery: &'a str,
    sound: String,
    load: String,
    /// Sin lugar elegido o sin datos todavía queda solo el dibujo.
    weather: Option<crate::weather::Glance>,
    windows: Vec<(WindowId, &'a Entry)>,
    /// Botones que admite la canción, sin contar la portada.
    buttons: i32,
}
struct Painter<'a> {
    b: &'a Canvas,
    t: &'a Theme,
    c: &'a Config,
    m: Metrics,
    glow: Glow,
    focus: Option<usize>,
    hits: Targets,
    module: Module,
}
impl Painter<'_> {
    fn area(&self, x: i32, w: i32) -> [i32; 4] {
        [x, self.m.inset, w, self.m.body]
    }
    fn pill(&self, x: i32, w: i32, col: u32) {
        let pad = self.m.px(2);
        let h = self.m.body - 2 * pad;
        self.b.rect(x, self.m.inset + pad, w, h, h / 2, col)
    }
    fn target(&mut self, x: i32, w: i32, left: Action, right: Action) {
        if let Some((slot, t, down)) = self.glow {
            if slot == x {
                let strength = if down { 0.2 } else { 0.13 };
                self.pill(x, w, alpha(self.t.fg, strength * t))
            }
        }
        if self.focus == Some(self.hits.list.len()) {
            let line = self.m.px(2);
            let h = self.m.body - 2 * line;
            let area = [x, self.m.inset + line, w, h];
            self.b.stroke(area, h / 2, line as f32, self.t.accent)
        }
        let own = self.c.modules.get(self.module.id());
        let pick = |id: Option<&String>, usual: Action| {
            id.and_then(|id| catalog::action(id)).unwrap_or(usual)
        };
        self.hits.list.push(Target {
            x,
            w,
            left: pick(own.map(|o| &o.left), left),
            right: pick(own.map(|o| &o.right), right),
            module: self.module,
        });
    }
    fn icon(&self, g: &str, x: i32, w: i32, col: u32) {
        // El triángulo pesa a la izquierda: su centro óptico está más a la derecha.
        let nudge = if g == "\u{e768}" { self.m.icon / 14 } else { 0 };
        self.b.glyph(g, self.area(x + nudge, w), self.m.icon, col)
    }
    fn text(&self, s: &str, x: i32, w: i32, col: u32, center: bool) {
        self.b
            .text(s, self.area(x, w), self.m.text, col, true, center)
    }
    fn button(&mut self, g: &str, x: i32, w: i32, col: u32, a: Action, r: Action) {
        self.target(x, w, a, r);
        self.icon(g, x, w, col);
    }
    /// Icono, texto o ambos según el ancho que tocó.
    fn labelled(&self, g: &str, s: &str, x: i32, w: i32, slot: i32, col: u32) {
        let look = look(self.c, self.module);
        if look == "text" {
            self.text(s, x, w, self.t.fg, true);
            return;
        }
        self.icon(g, x, slot, col);
        if look == "both" && w > slot {
            // Sobre un cristal claro, el acento no basta para un texto tan pequeño.
            let back = self.m.px(4);
            self.text(s, x + slot - back, w - slot + self.m.px(2), self.t.fg, true)
        }
    }
}
/// Presentación elegida o la de fábrica.
pub fn look(c: &Config, m: Module) -> &str {
    match c.modules.get(m.id()).map(|o| o.look.as_str()) {
        Some(v) if !v.is_empty() => v,
        _ if matches!(m, Module::Battery | Module::Load | Module::Weather) => "both",
        _ => "icon",
    }
}
fn percent(s: &str) -> Option<usize> {
    s.chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}
/// Símbolo de volumen según el nivel real.
pub fn sound(s: &str) -> &'static str {
    match percent(s) {
        _ if s == "Silencio" => "\u{e74f}",
        Some(0) => "\u{e992}",
        Some(1..=33) => "\u{e993}",
        Some(34..=66) => "\u{e994}",
        _ => "\u{e995}",
    }
}
/// Batería en diez niveles; con cargador, la variante con rayo.
fn power(s: &str) -> String {
    let Some(level) = percent(s).map(|v| (v + 5) / 10) else {
        return "\u{e945}".into();
    };
    let code = match (s.starts_with('⚡'), level.min(10) as u32) {
        (true, 10) => 0xea93,
        (true, 9) => 0xe83e,
        (true, n) => 0xe85a + n,
        (false, 10) => 0xe83f,
        (false, n) => 0xe850 + n,
    };
    char::from_u32(code).unwrap_or('\u{e83f}').to_string()
}
pub fn hour(c: &Config, h: u16, m: u16, s: Option<u16>) -> String {
    hour_as(c.clock12, h, m, s)
}
pub fn hour_as(twelve: bool, h: u16, m: u16, s: Option<u16>) -> String {
    let shown = if twelve { (h + 11) % 12 + 1 } else { h };
    let mut text = format!("{shown:02}:{m:02}");
    if let Some(s) = s {
        text += &format!(":{s:02}")
    }
    if twelve {
        text += if h >= 12 { " PM" } else { " AM" }
    }
    text
}
fn date(c: &Config, wide: bool) -> String {
    let d = system::now();
    let mut s = hour(c, d.wHour, d.wMinute, c.seconds.then_some(d.wSecond));
    if wide && c.show_date {
        let days = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];
        s += &if crate::lang::spanish() {
            let day = days[d.wDayOfWeek as usize];
            format!("  ·  {day} {:02}/{:02}", d.wDay, d.wMonth)
        } else {
            // Con números, el orden del día y el mes cambia según el país.
            format!("  ·  {}", crate::desk::short_date(&d))
        }
    }
    s
}
impl Facts<'_> {
    /// Ancho ideal, mínimo y aire. Un ideal de cero significa que ahora no se muestra.
    fn want(&self, m: Module, s: &State, b: &Canvas, c: &Config, k: &Metrics) -> (i32, i32, i32) {
        let px = |v| k.px(v);
        let (slot, pad) = (self.slot, px(4));
        let wide = |s: &str| b.measure(&steady(s), k.text, true);
        let labelled = |label: &str| match look(c, m) {
            "text" => (wide(label) + px(10), wide(label) + px(10), 0),
            "both" => (slot + wide(label), slot, 0),
            _ => (slot, slot, 0),
        };
        match m {
            Module::Start
            | Module::Mind
            | Module::Search
            | Module::System
            | Module::Usb
            | Module::Processes
            | Module::Tray
            | Module::Settings => (slot, slot, 0),
            Module::Title => {
                let w = (b.measure(self.title, k.text, true) + px(14)).min(px(280));
                (w, w.min(px(70)), pad)
            }
            Module::Music if !s.visible => (0, 0, 0),
            Module::Music => {
                let full = slot * (1 + self.buttons) + 2 * pad;
                let Some(song) = s.media else {
                    let w = slot * 3 + 2 * pad;
                    return (w, w, pad);
                };
                let central = if song.playing {
                    song.can.pause
                } else {
                    song.can.play
                };
                let title = if song.title.is_empty() {
                    0
                } else {
                    (b.measure(&song.title, k.text, true) + pad).clamp(px(48), px(c.media_title))
                };
                let least = if central { 2 * slot + 2 * pad } else { full };
                (full + title, least.min(full), pad)
            }
            Module::Windows => {
                let n = self.windows.len().min(9) as i32;
                (
                    if n > 0 { slot * n + 2 * pad } else { 0 },
                    slot + 2 * pad,
                    pad,
                )
            }
            Module::Clock => (wide(&self.long) + px(14), wide(&self.short) + px(14), pad),
            Module::Zone if self.zone.is_empty() => (0, 0, 0),
            Module::Zone => {
                let w = wide(&self.zone) + px(14);
                (w + slot - px(8), w, pad)
            }
            Module::Language if c.bar_language != "always" && s.status.layouts == 1 => (0, 0, 0),
            Module::Language => {
                let w = b.measure(&s.status.language, k.text, true) + px(10);
                (w, w, 0)
            }
            Module::Network => labelled(tr!(s.status.net)),
            Module::Sound => labelled(&self.sound),
            Module::Battery if c.bar_battery != "always" && s.status.power == "CA" => (0, 0, 0),
            Module::Battery => labelled(self.battery),
            Module::Load => labelled(&self.load),
            Module::Weather => match &self.weather {
                Some(g) => labelled(&g.text),
                None => (slot, slot, 0),
            },
            Module::Rule => (px(9), px(9), 0),
            Module::Space => (px(24), px(8), 0),
            Module::Event => s.event.map_or((0, 0, 0), |e| {
                let w = b.measure(&steady(&e.text), k.text, true) + px(28);
                (w.min(px(300)), w.min(px(76)), pad)
            }),
            Module::Text if c.bar_text.trim().is_empty() => (0, 0, 0),
            Module::Text => {
                let w = (b.measure(&c.bar_text, k.text, true) + px(14)).min(px(240));
                (w, w.min(px(48)), pad)
            }
        }
    }
    /// El mayor ancho que ese módulo sabe dibujar sin pasarse del ofrecido.
    fn snap(&self, want: &Want, w: i32, k: &Metrics) -> i32 {
        let pad = k.px(4);
        match want.module {
            Module::Title | Module::Text | Module::Space | Module::Event => w,
            Module::Windows => (w - 2 * pad) / self.slot * self.slot + 2 * pad,
            Module::Music => {
                let full = self.slot * (1 + self.buttons) + 2 * pad;
                if w >= full + k.px(48) {
                    w
                } else if w >= full {
                    full
                } else {
                    want.min
                }
            }
            _ if w >= want.ideal => want.ideal,
            _ => want.min,
        }
    }
}
/// Fondo de la barra según su forma.
pub fn back(b: &Canvas, t: &Theme, m: &Metrics) {
    b.clear();
    if m.float {
        let (area, _) = m.outline(b.w);
        let r = m.curve.min(m.body / 2);
        b.pane(area, r, t.bar, t, m.scale);
    } else {
        let width = if t.border > 0. {
            (t.border * m.scale).round().max(1.)
        } else {
            0.
        };
        b.hug(m.body, m.curve, t, width);
    }
}
/// Separación con los bordes de la pantalla y entre zonas.
pub fn spacing(m: &Metrics) -> (i32, i32) {
    (m.inset + m.px(6), m.gap)
}
pub fn paint(
    b: &Canvas,
    t: &Theme,
    c: &Config,
    m: &Metrics,
    s: State,
    cache: &mut Cache,
) -> Targets {
    back(b, t, m);
    let mut windows: Vec<(WindowId, &Entry)> = s
        .apps
        .iter()
        .flat_map(|a| a.windows.iter().map(move |w| (w.id, a)))
        .collect();
    windows.sort_by_key(|(id, a)| (&a.key, id.hwnd));
    let can = s.media.map(|v| v.can).unwrap_or_default();
    let central = s
        .media
        .is_some_and(|v| if v.playing { can.pause } else { can.play });
    let f = Facts {
        slot: m.icon + m.px(13),
        title: s
            .apps
            .iter()
            .find(|a| a.windows.iter().any(|v| v.id.hwnd == s.active))
            .map_or(tr!("Escritorio"), |a| &a.name),
        long: date(c, true),
        short: date(c, false),
        zone: s
            .zone
            .map_or_else(String::new, |(h, n)| hour(c, h, n, None)),
        battery: s.status.power.trim_start_matches("⚡ "),
        sound: tr!(s.status.sound.trim_start_matches("Vol ")).into(),
        load: format!("{}%  {}%", s.status.cpu, s.status.memory),
        weather: crate::weather::glance(),
        windows,
        buttons: can.previous as i32 + central as i32 + can.next as i32,
    };
    let (margin, gap) = spacing(m);
    let mut wants: Vec<Want> = modules::resolve(s.lists)
        .into_iter()
        .map(|(zone, module)| {
            let (ideal, min, pad) = f.want(module, &s, b, c, m);
            Want {
                zone,
                module,
                ideal,
                min,
                pad,
            }
        })
        .collect();
    let fit = |wants: &[Want]| {
        modules::arrange(wants, b.w, margin, gap, s.hole, &|i, w| {
            f.snap(&wants[i], w, m)
        })
    };
    let full = fit(&wants);
    let music = wants.iter().position(|w| w.module == Module::Music);
    let spots = match music.filter(|_| s.media_in < 1.) {
        Some(i) => {
            let ideal = std::mem::take(&mut wants[i].ideal);
            let from = fit(&wants);
            wants[i].ideal = ideal;
            modules::blend(&wants, &from, &full, s.media_in, (b.w, margin))
        }
        None => full.clone(),
    };
    let mut p = Painter {
        b,
        t,
        c,
        m: *m,
        glow: s.glow,
        focus: s.focus,
        hits: Targets::default(),
        module: Module::Start,
    };
    for (i, want) in wants.iter().enumerate() {
        let Some((x, w)) = spots[i].filter(|v| v.1 > 0) else {
            continue;
        };
        p.module = want.module;
        module(&mut p, &f, &s, cache, (x, w), full[i])
    }
    p.hits
}
fn module(
    p: &mut Painter,
    f: &Facts,
    s: &State,
    cache: &mut Cache,
    (x, w): (i32, i32),
    full: Spot,
) {
    let (t, m, slot) = (p.t, p.m, f.slot);
    let px = |v| m.px(v);
    let subtle = t.soft(0.075);
    match p.module {
        Module::Start => p.button(
            "\u{e80f}",
            x,
            w,
            t.accent,
            Key(Cmd::Start),
            Key(Cmd::Advanced),
        ),
        // El botón derecho no abre el micrófono: eso se pide a propósito.
        Module::Mind => {
            let set = Action::Settings(crate::panel::section::LINKS);
            p.target(x, w, Open(Page::Mind), set);
            let [l, top, wide, tall] = p.area(x, w);
            let side = (m.icon * 3 / 2).min(tall - px(4)).min(wide);
            let (cx, cy) = (l + wide / 2, top + tall / 2);
            let spot = [cx - side / 2, cy - side / 2, side];
            if p.c.mind.pet == "icon" {
                let col = if s.mind { t.accent } else { t.fg };
                return p.icon(Module::Mind.icon(), x, w, col);
            }
            // Con el asistente a la vista se enciende de atrás: la cara ya tiene sus colores.
            if s.mind {
                let wide = side + px(4);
                let at = [cx - wide / 2, cy - wide / 2];
                p.b.rect(at[0], at[1], wide, wide, wide / 2, t.tile)
            }
            let spot = spot.map(|v| v as f32);
            if mascot::stage::who().is_some() {
                let area = [cx - side, top, side * 2, tall];
                p.hits.pet = Some((p.b.grab(area), spot))
            }
            mascot::stage::mark(p.b, t, spot, m.icon, t.fg, 1.)
        }
        Module::Search => p.button(
            "\u{e721}",
            x,
            w,
            t.fg,
            Open(Page::Overview),
            Key(Cmd::Search),
        ),
        Module::System => p.button("\u{e7f4}", x, w, t.fg, Open(Page::System), Key(Cmd::Tasks)),
        Module::Settings => p.button(
            "\u{e713}",
            x,
            w,
            t.fg,
            Open(Page::Settings),
            Key(Cmd::Desktop),
        ),
        Module::Tray => p.button("\u{e70e}", x, w, t.fg, Open(Page::Tray), Key(Cmd::Tray)),
        Module::Usb => p.button(
            Module::Usb.icon(),
            x,
            w,
            t.fg,
            Open(Page::Eject),
            Action::Launch("ms-settings:usb".into()),
        ),
        Module::Processes => p.button(
            Module::Processes.icon(),
            x,
            w,
            t.fg,
            Action::TrayIcons,
            Open(Page::Processes),
        ),
        Module::Title => {
            p.target(x, w, Open(Page::Overview), Key(Cmd::Tasks));
            p.text(f.title, x + px(4), w - px(6), t.fg, false)
        }
        Module::Text => p.text(&p.c.bar_text, x + px(4), w - px(6), t.fg, false),
        Module::Space => {}
        Module::Rule => {
            let tall = m.body / 2;
            p.b.rect(
                x + w / 2,
                m.inset + (m.body - tall) / 2,
                px(1).max(1),
                tall,
                0,
                t.soft(0.3),
            )
        }
        Module::Language => {
            p.target(x, w, Key(Cmd::Language), Open(Page::System));
            p.text(&s.status.language, x, w, t.fg, true)
        }
        Module::Network => {
            let offline = s.status.net == "Sin red";
            let icon = match s.status.net {
                "Sin red" => "\u{e774}",
                "Internet" => "\u{e839}",
                _ => "\u{e701}",
            };
            let col = if offline { t.accent } else { t.muted };
            p.target(x, w, Open(Page::Network), Open(Page::Controls));
            p.labelled(icon, tr!(s.status.net), x, w, slot, col)
        }
        Module::Sound => {
            p.target(x, w, Open(Page::Controls), Open(Page::Mixer));
            p.labelled(sound(&s.status.sound), &f.sound, x, w, slot, t.fg)
        }
        Module::Battery => {
            let charging = s.status.power.starts_with('⚡');
            let col = if charging { t.accent } else { t.fg };
            p.target(
                x,
                w,
                Action::Menu,
                Action::Launch("ms-settings:powersleep".into()),
            );
            p.labelled(&power(&s.status.power), f.battery, x, w, slot, col)
        }
        Module::Load => {
            p.target(x, w, Key(Cmd::TaskManager), Open(Page::System));
            p.labelled(Module::Load.icon(), &f.load, x, w, slot, t.fg)
        }
        Module::Weather => {
            p.target(x, w, Open(Page::Weather), Open(Page::Weather));
            let Some(g) = &f.weather else {
                return p.icon(Module::Weather.icon(), x, w, t.muted);
            };
            let look = look(p.c, Module::Weather);
            if look == "text" {
                return p.text(&g.text, x, w, t.fg, true);
            }
            // La figura tiene aire propio: necesita algo más de lugar que un signo.
            let side = m.icon + px(5);
            let area = [
                x + (slot - side) / 2,
                m.inset + (m.body - side) / 2,
                side,
                side,
            ];
            crate::weather::icon(p.b, area, g.sky, g.night, t);
            if look == "both" && w > slot {
                let back = px(2);
                p.text(&g.text, x + slot - back, w - slot + px(2), t.fg, true)
            }
        }
        Module::Clock => {
            let short = p.b.measure(&steady(&f.short), m.text, true) + px(14);
            let long = full.is_some_and(|v| v.1 > short);
            p.pill(x, w, subtle);
            p.target(x, w, Open(Page::Calendar), Open(Page::System));
            p.text(if long { &f.long } else { &f.short }, x, w, t.fg, true)
        }
        Module::Zone => {
            p.pill(x, w, subtle);
            p.target(x, w, Open(Page::Calendar), Open(Page::System));
            let text = p.b.measure(&steady(&f.zone), m.text, true) + px(14);
            if w > text {
                p.icon(Module::Zone.icon(), x + px(2), slot - px(8), t.muted)
            }
            p.text(&f.zone, x + w - text, text, t.fg, true)
        }
        Module::Event => {
            let Some(e) = s.event else { return };
            p.pill(x, w, subtle);
            let show = |k| Action::Agenda(crate::agenda::Do::Show(k));
            p.target(x, w, show(e.key.clone()), Open(Page::Calendar));
            // Con contraste alto manda el color del texto, no el del calendario.
            let tint = if t.contrast { t.fg } else { e.color };
            let side = px(6);
            p.b.rect(
                x + px(9),
                m.inset + (m.body - side) / 2,
                side,
                side,
                side / 2,
                tint,
            );
            p.text(&e.text, x + px(20), w - px(26), t.fg, false)
        }
        Module::Windows => {
            let pad = px(4);
            let count = ((w - 2 * pad) / slot).max(0) as usize;
            let index = f.windows.iter().position(|(id, _)| id.hwnd == s.active);
            let first = index
                .unwrap_or(0)
                .saturating_sub(count / 2)
                .min(f.windows.len().saturating_sub(count));
            p.pill(x, w, subtle);
            for (i, (id, app)) in f.windows.iter().skip(first).take(count).enumerate() {
                let x = x + pad + i as i32 * slot;
                if id.hwnd == s.active {
                    p.pill(x, slot, alpha(t.accent, 0.26));
                }
                p.target(x, slot, Action::Focus(*id), Open(Page::Overview));
                p.b.icon(
                    cache,
                    &app.path,
                    &app.name,
                    x + (slot - m.icon) / 2,
                    m.inset + (m.body - m.icon) / 2,
                    m.icon,
                );
            }
        }
        Module::Music => {
            let Some((_, whole)) = full else { return };
            if w >= whole {
                music(p, f, s, cache, x, w);
                return;
            }
            // Mientras entra o sale se descubre; todavía no recibe clics.
            p.b.clip(p.area(x, w));
            let kept = p.hits.list.len();
            music(p, f, s, cache, x, whole);
            p.hits.list.drain(kept..);
            p.hits.progress = None;
            p.b.unclip()
        }
    }
}
fn music(p: &mut Painter, f: &Facts, s: &State, cache: &mut Cache, x: i32, w: i32) {
    use crate::media::Order;
    let (t, m, slot) = (p.t, p.m, f.slot);
    let px = |v| m.px(v);
    let pad = px(4);
    p.pill(x, w, t.soft(0.075));
    let Some(song) = s.media else {
        for (i, (g, key)) in [("\u{e892}", 177), ("\u{e768}", 179), ("\u{e893}", 176)]
            .into_iter()
            .enumerate()
        {
            p.button(
                g,
                x + pad + i as i32 * slot,
                slot,
                if i == 1 { t.accent } else { t.fg },
                Action::Media(key),
                Open(Page::Controls),
            );
        }
        return;
    };
    let can = song.can;
    let central = if song.playing { can.pause } else { can.play };
    let full = slot * (1 + f.buttons) + 2 * pad;
    let compact = w < full;
    let text = if compact { 0 } else { w - full };
    let app = s.apps.iter().find(|e| {
        e.key.eq_ignore_ascii_case(&song.app)
            || std::path::Path::new(&e.path)
                .file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&song.app))
    });
    let right = app
        .and_then(|a| a.windows.first())
        .map_or(Open(Page::Media), |w| Action::Focus(w.id));
    p.target(x, slot + pad + text, Open(Page::Media), right);
    let l = x + pad + (slot - m.icon) / 2;
    let y = m.inset + (m.body - m.icon) / 2;
    let end = m.face() - px(2);
    debug_assert!(y >= m.inset + px(2) && y + m.icon <= end);
    if let Some(art) = &song.cover {
        p.b.cover(art, [l, y, m.icon, m.icon], m.icon / 4, t)
    } else if let Some(a) = app {
        p.b.icon(cache, &a.path, &a.name, l, y, m.icon)
    } else {
        p.icon("\u{e8d6}", x + pad, slot, t.fg)
    }
    if text > 0 {
        p.text(&song.title, x + slot + pad, text, t.fg, false)
    }
    let mut pos = x + pad + slot + text;
    for (enabled, g, order) in [
        (
            !compact && can.previous,
            "\u{e892}",
            Order::Previous(song.id.clone()),
        ),
        (
            central,
            if song.playing { "\u{e769}" } else { "\u{e768}" },
            Order::Toggle(song.id.clone()),
        ),
        (
            !compact && can.next,
            "\u{e893}",
            Order::Next(song.id.clone()),
        ),
    ] {
        if enabled {
            let col = if matches!(order, Order::Toggle(_)) {
                t.accent
            } else {
                t.fg
            };
            p.button(g, pos, slot, col, Action::Player(order), Open(Page::Media));
            pos += slot;
        }
    }
    if song.length > 0. {
        let r = (m.body - 2 * px(2)) / 2;
        let length = (w - 2 * r).max(0);
        let progress = (length as f64 * song.at(std::time::Instant::now()) / song.length) as i32;
        debug_assert!(end - 2 >= m.inset + px(2));
        p.hits.progress = Some((length, progress));
        if progress > 0 {
            p.b.rect(x + r, end - 2, progress, 2, 1, t.accent)
        }
    }
}
#[test]
fn bounds() {
    let map = Targets {
        pet: None,
        list: vec![Target {
            x: 10,
            w: 30,
            left: Open(Page::Network),
            right: Open(Page::Controls),
            module: Module::Network,
        }],
        progress: None,
    };
    assert_eq!(map.hit(10, false), Some(Open(Page::Network)));
    assert_eq!(map.hit(39, true), Some(Open(Page::Controls)));
    assert_eq!(map.hit(40, false), None);
    assert_eq!((map.slot(39), map.slot(40)), (Some(10), None));
}
#[test]
fn level_symbols() {
    assert_eq!(sound("Silencio"), "\u{e74f}");
    assert_eq!(sound("Vol 0%"), "\u{e992}");
    assert_eq!(sound("Vol 100%"), "\u{e995}");
    assert_eq!(power("100%"), "\u{e83f}");
    assert_eq!(power("4%"), "\u{e850}");
    assert_eq!(power("⚡ 100%"), "\u{ea93}");
    assert_eq!(power("⚡ 50%"), "\u{e85f}");
    assert_eq!(power("CA"), "\u{e945}");
}
#[cfg(test)]
fn demo() -> (system::Status, Vec<Entry>) {
    let status = system::Status {
        sound: "Vol 50%".into(),
        net: "Wi-Fi",
        network: "Casa".into(),
        power: "⚡ 100%".into(),
        language: "ES".into(),
        layouts: 2,
        cpu: 12,
        memory: 63,
    };
    let apps = (1..14)
        .map(|i| Entry {
            name: format!("Aplicación de nombre largo {i}"),
            path: format!("prueba-{i}"),
            key: format!("{i:02}"),
            windows: vec![crate::shell::Window {
                id: WindowId {
                    hwnd: i,
                    pid: 1,
                    thread: 1,
                },
                title: String::new(),
                monitor: 0,
                minimized: false,
            }],
            pinned: false,
        })
        .collect();
    (status, apps)
}
#[cfg(test)]
fn separate(hits: &Targets, width: i32, case: &str) {
    let mut spans: Vec<_> = hits.list.iter().map(|h| (h.x, h.x + h.w)).collect();
    spans.sort();
    assert!(
        spans[0].0 >= 0 && spans.last().unwrap().1 <= width,
        "{case}: {spans:?}"
    );
    assert!(
        spans.windows(2).all(|s| s[0].1 <= s[1].0),
        "{case}: {spans:?}"
    );
}
/// Ancho en píxeles y escala de Windows.
#[cfg(test)]
const SCREENS: [(i32, f32); 6] = [
    (640, 1.),
    (1024, 1.),
    (1366, 1.),
    (1920, 1.25),
    (2560, 1.5),
    (3840, 2.),
];
/// Ningún control pisa a otro ni sale de la barra, con cualquier medida permitida.
#[test]
fn controls_never_overlap() {
    crate::draw::init();
    let base = Config::factory();
    let theme = Theme::new(&base, "");
    let (status, apps) = demo();
    let lists = modules::lists(&base, "");
    let mut cache = Cache::default();
    for shape in ["curve", "float", "flat"] {
        for (height, icons) in [(18, 10), (22, 13), (48, 28)] {
            for (width, scale) in SCREENS {
                let mut c = base.clone();
                c.bar_shape = shape.into();
                c.bar_height = height;
                c.bar_icons = icons;
                let m = Metrics::new(&c, scale);
                assert_eq!((m.body - m.icon) % 2, 0);
                let b = Canvas::new(width, m.surface());
                for apps in [&apps[..], &[]] {
                    for variant in 0..6 {
                        let mut song = crate::media::sample();
                        match variant {
                            1 => {
                                song.can = crate::media::Can {
                                    pause: true,
                                    ..Default::default()
                                }
                            }
                            3 => song.title = "a".repeat(200),
                            4 => song.title.clear(),
                            _ => {}
                        }
                        let state = State {
                            apps,
                            active: 9,
                            status: &status,
                            glow: None,
                            focus: None,
                            mind: variant != 0,
                            media: (variant != 0).then_some(&song),
                            visible: variant != 0,
                            media_in: if variant == 5 { 0.5 } else { 1. },
                            lists: &lists,
                            zone: None,
                            hole: 0,
                            event: None,
                        };
                        let hits = paint(&b, &theme, &c, &m, state, &mut cache);
                        let case = format!("{shape} {height} {width}×{scale} {variant}");
                        separate(&hits, width, &case);
                        // Con la isla en el medio, nadie queda debajo.
                        let hole = (230. * scale) as i32 / 2 * 2;
                        let with = paint(&b, &theme, &c, &m, State { hole, ..state }, &mut cache);
                        separate(&with, width, &case);
                        if width >= 1366 && height < 48 {
                            let [from, to] = [(width - hole) / 2, (width + hole) / 2];
                            let clear = |h: &Target| h.x + h.w <= from || h.x >= to;
                            assert!(with.list.iter().all(clear), "{case}")
                        }
                        for page in [Page::Calendar, Page::Settings] {
                            assert!(hits.list.iter().any(|h| h.left == Open(page)), "{case}");
                        }
                        if width >= 1366 && height < 48 {
                            assert!(
                                hits.list.iter().any(|h| h.left == Open(Page::Network)),
                                "{case}"
                            )
                        }
                    }
                }
            }
        }
    }
}
/// Treinta órdenes al azar con semilla fija, en los cinco anchos y tres alturas.
#[test]
fn any_order_fits() {
    crate::draw::init();
    let base = Config::factory();
    let theme = Theme::new(&base, "");
    let (status, apps) = demo();
    let song = crate::media::sample();
    let mut cache = Cache::default();
    let mut seed = 20261228;
    let event = crate::agenda::Coming {
        key: crate::agenda::store::Key::read("personal|0|x").unwrap(),
        text: "En 25 min · Reunión con un título bastante largo".into(),
        color: 0xff4c8dff,
    };
    let orders: Vec<_> = (0..30).map(|_| modules::shuffled(&mut seed)).collect();
    assert_ne!(orders[0], orders[1]);
    for (width, scale) in SCREENS {
        for (height, icons) in [(18, 10), (22, 13), (48, 28)] {
            let mut c = base.clone();
            c.bar_height = height;
            c.bar_icons = icons;
            c.bar_text = tr!("Texto propio").into();
            c.bar_battery = "always".into();
            let m = Metrics::new(&c, scale);
            let b = Canvas::new(width, m.surface());
            for (n, lists) in orders.iter().enumerate() {
                let state = State {
                    apps: &apps,
                    active: 9,
                    status: &status,
                    glow: None,
                    focus: None,
                    mind: true,
                    media: Some(&song),
                    visible: true,
                    media_in: 1.,
                    lists,
                    zone: Some((14, 5)),
                    hole: 0,
                    event: Some(&event),
                };
                let hits = paint(&b, &theme, &c, &m, state, &mut cache);
                let case = format!("orden {n}, {width}×{scale}, alto {height}");
                let hole = (230. * scale) as i32 / 2 * 2;
                let with = paint(&b, &theme, &c, &m, State { hole, ..state }, &mut cache);
                separate(&with, width, &format!("{case}, con isla"));
                separate(&hits, width, &case);
                let zone = |m: Module| lists.iter().position(|l| l.iter().any(|v| v == m.id()));
                for m in [Module::Settings, Module::Clock] {
                    assert!(hits.list.iter().any(|h| h.module == m), "{case}: {m:?}");
                }
                // Lo que manda en el centro queda en el eje.
                let axis = [Module::Windows, Module::Clock]
                    .into_iter()
                    .find(|&m| zone(m) == Some(1) && hits.list.iter().any(|h| h.module == m));
                if let Some(axis) = axis {
                    let mine = || hits.list.iter().filter(|h| h.module == axis);
                    let from = mine().map(|h| h.x).min().unwrap();
                    let to = mine().map(|h| h.x + h.w).max().unwrap();
                    assert!(((from + to) / 2 - width / 2).abs() <= 1, "{case}");
                }
            }
        }
    }
}
#[test]
fn own_clicks_replace_the_usual_ones() {
    crate::draw::init();
    let mut c = Config::factory();
    c.modules.insert(
        "red".into(),
        modules::Options {
            left: "sistema.controles".into(),
            right: "inventado".into(),
            ..Default::default()
        },
    );
    c.validate().unwrap();
    let (status, apps) = demo();
    let m = Metrics::new(&c, 1.);
    let b = Canvas::new(1920, m.surface());
    let lists = modules::lists(&c, "");
    let state = State {
        apps: &apps,
        active: 1,
        status: &status,
        glow: None,
        focus: None,
        mind: false,
        media: None,
        visible: false,
        media_in: 1.,
        lists: &lists,
        zone: None,
        hole: 0,
        event: None,
    };
    let theme = Theme::new(&c, "");
    let hits = paint(&b, &theme, &c, &m, state, &mut Cache::default());
    let net = hits.list.iter().find(|h| h.module == Module::Network);
    let net = net.unwrap();
    assert_eq!(net.left, Open(Page::Controls));
    // Un identificador desconocido deja la acción de fábrica.
    assert_eq!(net.right, Open(Page::Controls));
}
