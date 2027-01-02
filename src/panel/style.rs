//! Elegir mirando: materiales, estilos y formas de icono en muestras, el editor de colores de un
//! tema y lo que cada aplicación pide para su icono.
use super::{settings::*, *};
use crate::{
    draw::{styled, Fill, Track},
    glass,
    plates::{self, Mark},
    signs,
    theme::{mix, Material},
    themes::{self, Role},
    tone,
};

/// Pestañas de Apariencia.
pub mod tab {
    pub const THEMES: usize = 0;
    pub const COLORS: usize = 1;
    pub const GLASS: usize = 2;
    pub const ICONS: usize = 3;
    pub const TEXT: usize = 4;
    pub const NAMES: [&str; 5] = ["Temas", "Colores", "Material", "Iconos", "Letra"];
}
/// Listas que se eligen por su muestra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tiles {
    Materials,
    Styles,
    Shapes,
    /// Con qué se muestra el asistente.
    Mascots,
}
impl Tiles {
    fn list(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Materials => &crate::theme::MATERIALS,
            Self::Styles => &plates::STYLES,
            Self::Shapes => &plates::SHAPES,
            Self::Mascots => &crate::mascot::CHOICES,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::Materials => "material",
            Self::Styles => "icon_style",
            Self::Shapes => "icon_shape",
            Self::Mascots => "mind.pet",
        }
    }
    /// Columnas y alto de cada muestra.
    fn grid(self) -> (usize, i32) {
        match self {
            Self::Materials => (4, 104),
            Self::Styles => (3, 88),
            Self::Shapes => (6, 74),
            Self::Mascots => (4, 124),
        }
    }
    pub fn height(self) -> i32 {
        let (cols, tall) = self.grid();
        self.list().len().div_ceil(cols) as i32 * (tall + 10)
    }
}
/// Lo que una aplicación puede pedir para su icono.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    /// Como los demás.
    Auto,
    /// Con la placa, pero con su propio dibujo.
    Icon,
    /// Sin tocar.
    Plain,
    Sign(&'static str),
    Color(Option<u32>),
}
impl Wish {
    pub fn apply(self, mut m: Mark) -> Mark {
        match self {
            Self::Auto => {
                m = Mark {
                    color: m.color,
                    ..Mark::default()
                }
            }
            Self::Icon => (m.icon, m.plain, m.sign) = (true, false, None),
            Self::Plain => {
                m = Mark {
                    plain: true,
                    ..Mark::default()
                }
            }
            Self::Sign(id) => (m.icon, m.plain, m.sign) = (false, false, Some(id)),
            Self::Color(color) => (m.plain, m.color) = (false, color),
        }
        m
    }
}
/// Qué se está retocando en el editor de colores.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tint {
    pub role: Role,
    pub dark: bool,
    /// Luz, intensidad y tono. Se guardan aparte: el negro no recuerda de qué tono venía.
    pub lch: tone::Lch,
}
/// Tope de intensidad de su deslizador.
const VIVID: f32 = 0.3;
impl Tint {
    /// Lugar de cada deslizador, de 0 a 1: tono, intensidad y luz.
    pub fn part(&self, i: usize) -> f32 {
        let [l, c, h] = self.lch;
        match i {
            0 => h / 360.,
            1 => c / VIVID,
            _ => l,
        }
        .clamp(0., 1.)
    }
    pub fn put(&mut self, i: usize, part: f32) {
        let part = part.clamp(0., 1.);
        match i {
            0 => self.lch[2] = part * 359.9,
            1 => self.lch[1] = part * VIVID,
            _ => self.lch[0] = part,
        }
    }
    pub fn name(i: usize) -> &'static str {
        [tr!("Tono"), tr!("Intensidad"), tr!("Luz")][i.min(2)]
    }
    pub fn text(&self, i: usize) -> String {
        match i {
            0 => format!("{:.0}°", self.lch[2]),
            _ => format!("{:.0} %", self.part(i) * 100.),
        }
    }
}
/// Colores que se ofrecen para un icono suelto.
const HUES: [u32; 9] = [
    0xffee_4e5c,
    0xfff2_8a3a,
    0xffe9_b52e,
    0xff3f_b56a,
    0xff27_a9b8,
    0xff2f_7ae5,
    0xff7a_5cf0,
    0xffc0_4fd6,
    0xffee_5a9c,
];

impl Panel {
    /// Iconos de la persona para las muestras: tres que se reconozcan, o los nuestros si no hay.
    fn sample_icons(&self) -> [String; 3] {
        let mut out: Vec<String> = vec![];
        let mut taken = vec![];
        for sure in [true, false] {
            for (_, name, path) in &self.apps {
                let kind = signs::category(&[path, name]);
                let new = !out.contains(path) && !(kind.is_some() && taken.contains(&kind));
                if out.len() < 3 && kind.is_some() == sure && new && !path.starts_with("veil:") {
                    out.push(path.clone());
                    taken.push(kind)
                }
            }
        }
        let ours = ["musica", "navegador", "carpeta"];
        out.extend(ours.map(|id| format!("{}{id}", plates::SAMPLE)));
        [out[0].clone(), out[1].clone(), out[2].clone()]
    }
}
impl Painter<'_> {
    /// La tira de pestañas de Apariencia.
    pub(super) fn tabs(&mut self, top: i32) {
        let (b, t) = (self.b, self.t);
        let area = [self.l.text - 6, top, self.l.edge - self.l.text + 6, 34];
        b.rect(area[0], top, area[2], 34, t.inner, self.surface);
        let mut flow = Flow::new(area[0], top, area[2], 0);
        let parts = [1.; tab::NAMES.len()];
        for (i, (r, name)) in flow
            .split(34, &parts)
            .into_iter()
            .zip(tab::NAMES)
            .enumerate()
        {
            let on = self.p.tab == i;
            let [x, y, w, h] = r;
            let inside = [x + 3, y + 3, w - 6, h - 6];
            if on {
                let [x, y, w, h] = inside;
                b.rect(x, y, w, h, (t.inner - 3).max(3), t.tile);
                if t.contrast {
                    b.stroke(inside, (t.inner - 3).max(3), t.border, t.accent)
                }
            }
            self.glow(r, t.inner);
            b.text(tr!(name), r, 13, t.fg, on, true);
            self.push(r, tr!(name), Action::Tab(i));
            self.tab(on)
        }
    }
    pub(super) fn tiles(&mut self, kind: Tiles, what: &str, y: i32, c: &Config) {
        let (b, t) = (self.b, self.t);
        let now = match kind {
            Tiles::Materials => &c.material,
            Tiles::Styles => &c.icon_style,
            Tiles::Shapes => &c.icon_shape,
            Tiles::Mascots => &c.mind.pet,
        };
        let (cols, tall) = kind.grid();
        let list = kind.list();
        let icons = self.p.sample_icons();
        let mut flow = Flow::new(self.l.text, y + 3, self.l.edge - self.l.text, 10);
        for (r, (id, name)) in flow.grid(cols, tall, list.len()).into_iter().zip(list) {
            let (on, name) = (now == id, tr!(name));
            let [x, top, w, h] = r;
            if self.shown(top, h) {
                match kind {
                    Tiles::Materials => self.material(r, id, c),
                    Tiles::Styles => {
                        b.rect(x, top, w, h, t.inner, self.surface);
                        self.glow(r, t.inner);
                        let mut cache = std::mem::take(&mut self.p.icons);
                        let from = x + (w - 3 * 42 - 2 * 10) / 2;
                        for (i, path) in icons.iter().enumerate() {
                            // Los dibujos de muestra no tienen un original al que volver.
                            let ours = path.starts_with(plates::SAMPLE) && *id == "original";
                            let style = if ours { "gradient" } else { id };
                            let at = from + i as i32 * 52;
                            b.icon(&mut cache, &styled(style, path), "", at, top + 11, 42)
                        }
                        self.p.icons = cache
                    }
                    Tiles::Shapes => {
                        b.rect(x, top, w, h, t.inner, self.surface);
                        self.glow(r, t.inner);
                        let at = [(x + (w - 34) / 2) as f32, (top + 9) as f32, 34.];
                        let top = mix(t.accent, 0xffff_ffff, 0.22) | 0xff00_0000;
                        let area = [at[0], at[1], at[2], at[2]];
                        let ink = Fill::down(area, top, t.accent | 0xff00_0000);
                        let form = plates::outline(id, at);
                        if t.contrast {
                            b.follow(&form, 1.5, &t.fg.into())
                        } else {
                            b.paint(&form, &ink)
                        }
                    }
                    Tiles::Mascots => {
                        b.rect(x, top, w, h, t.inner, self.surface);
                        self.glow(r, t.inner);
                        crate::mascot::stage::sample(b, t, id, [x + w / 2, top + h - 32], 76)
                    }
                }
                let label = [x + 4, top + h - 27, w - 8, 24];
                b.text(name, label, 12, t.fg, on, true);
                if on {
                    b.stroke([x - 2, top - 2, w + 4, h + 4], t.inner + 2, 2., t.accent)
                }
            }
            self.push(r, &format!("{what}: {name}"), Action::Set(kind.key(), id));
            self.option(true, on)
        }
    }
    /// Un pedazo de ese material sobre un fondo con luces, para ver qué deja pasar.
    fn material(&self, r: Area, id: &str, c: &Config) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, h] = r;
        b.rect(x, y, w, h, t.inner, self.surface);
        self.glow(r, t.inner);
        let area = [x + 8, y + 8, w - 16, h - 38];
        let ground = Track::round(area.map(|v| v as f32), (t.inner - 4).max(4) as f32);
        b.within(&ground, || scenery(b, area, t));
        let Some(material) = Material::of(id) else {
            return;
        };
        let mut own = c.clone();
        own.material = id.into();
        (own.tint, own.shine, own.saturation) = material.usual();
        let glass = !t.contrast && c.blur && material != Material::Plain;
        let look = Theme::with(&own, &self.p.wall, glass);
        let [x, y, w, h] = area;
        let pane = [x + 14, y + 11, w - 28, h - 22];
        b.pane(pane, 10, look.panel, &look, 1.);
        let [x, y, _, h] = pane;
        b.text("Aa", [x + 10, y, 34, h], 17, look.fg, true, false);
        b.rect(x + 46, y + h / 2 - 5, 34, 3, 1, look.fg);
        b.rect(x + 46, y + h / 2 + 3, 22, 3, 1, look.muted);
    }
    /// Editor de colores del tema en uso. Cada cambio se ve en el acto en todo VEIL.
    pub(super) fn palette(&mut self, unit: i32, c: &Config) {
        let (b, t) = (self.b, self.t);
        let Some(file) = themes::find(&c.theme) else {
            return;
        };
        self.heading(tr!("Colores del tema"));
        let now = self.p.tint;
        let y = TOP + 46;
        self.input(
            [self.l.text, y, 300, 34],
            tr!("Nombre"),
            Field::Title,
            c,
            true,
        );
        // Los dos lados, si el tema los tiene.
        let sides = [(true, tr!("Oscuro")), (false, tr!("Claro"))];
        let sides: Vec<_> = sides
            .into_iter()
            .filter(|s| file.role(s.0, Role::Ground).is_some())
            .collect();
        let mut flow = Flow::new(self.l.text + 314, y, self.l.edge - self.l.text - 314, 6);
        for (r, (dark, name)) in flow
            .split(34, &vec![1.; sides.len()])
            .into_iter()
            .zip(sides)
        {
            self.button(r, name, Action::Side(dark), dark == now.dark);
            self.option(true, dark == now.dark)
        }
        let top = y + 46;
        for (i, (role, name)) in Role::ALL.into_iter().enumerate() {
            let (name, on) = (tr!(name), role == now.role);
            let r = [self.l.text, top + i as i32 * 40, 208, 36];
            let [x, y, w, h] = r;
            if on {
                b.rect(x, y, w, h, t.inner, t.tile);
                b.rect(x, y + h / 2 - 8, 3, 16, 1, t.accent)
            }
            self.glow(r, t.inner);
            let color = file.role(now.dark, role).unwrap_or(t.bg);
            b.rect(x + 12, y + 7, 22, 22, 11, color);
            b.stroke([x + 11, y + 6, 24, 24], 12, 1., t.soft(0.35));
            b.text(name, [x + 46, y, w - 50, h], 13, t.fg, on, false);
            self.push(r, name, Action::Role(role));
            self.option(true, on);
            let code = say!("Código de {}", "{} code", name.to_lowercase());
            let area = [x + w + 6, y + 1, 86, 34];
            self.input(area, &code, Field::Tint(role, now.dark), c, true)
        }
        // La versión que se retoca, aunque VEIL esté usando la otra.
        let mut own = c.clone();
        own.mode = if now.dark { "dark" } else { "light" }.into();
        let k = b.w as f32 / self.b_w() as f32;
        let area = [self.l.text + 314, top, self.l.edge - self.l.text - 314, 196];
        let px = [area[2], area[3]].map(|v| (v as f32 * k).round() as i32);
        let look = Theme::with(&own, &self.p.wall, c.blur && glass::active());
        let mut cache = std::mem::take(&mut self.p.thumbs.icons);
        let shot = look::miniature(&own, &look, px, k * area[2] as f32 / 500., None, &mut cache);
        self.p.thumbs.icons = cache;
        b.place(&shot, area);
        let mut y = top + 5 * 40 + 14;
        for i in 0..3 {
            self.tone(i, y, unit.max(34));
            y += unit.max(34) + 2
        }
        // Colores que combinan con los que ya tiene.
        let ideas = ideas(&file, now);
        let label = [self.l.text, y + 4, 110, 34];
        b.text(tr!("Combinan"), label, 13, t.fg, false, false);
        for (i, color) in ideas.into_iter().enumerate() {
            let r = [self.l.text + 110 + i as i32 * 44, y + 4, 38, 34];
            let on = file.role(now.dark, now.role) == Some(color);
            self.glow(r, 12);
            let [x, y, _, h] = r;
            if on {
                b.stroke([x + 4, y + 2, 30, 30], 15, 2., t.fg)
            }
            b.rect(x + 8, y + h / 2 - 11, 22, 22, 11, color);
            let code = themes::text(color);
            self.push(
                r,
                &format!("{} {code}", now.role.name()),
                Action::Shade(color),
            );
            self.option(true, on)
        }
        let y = self.p.tall - 48;
        let changed = themes::drafted(&c.theme);
        let save = if changed {
            tr!("Guardar")
        } else {
            tr!("Listo")
        };
        self.button(
            [self.l.edge - 130, y, 130, 36],
            save,
            Action::Palette(true),
            true,
        );
        if changed {
            let area = [self.l.edge - 306, y, 168, 36];
            self.button(
                area,
                tr!("Descartar cambios"),
                Action::Palette(false),
                false,
            )
        }
    }
    /// Un deslizador cuyo recorrido muestra lo que se va a obtener.
    fn tone(&mut self, i: usize, y: i32, h: i32) {
        let (b, t) = (self.b, self.t);
        let (now, name) = (self.p.tint, Tint::name(i));
        b.text(name, [self.l.text, y, 100, h], 13, t.fg, false, false);
        let value = now.text(i);
        b.figures(&value, [self.l.edge - 54, y, 54, h], 13, t.fg, true);
        let x = self.l.text + 156;
        let w = self.l.edge - 106 - x;
        let mid = y + h / 2;
        const PARTS: i32 = 46;
        let color = |part: f32| {
            let mut one = now;
            one.put(i, part);
            if i == 0 {
                // El tono se ve aunque el color de ahora sea casi gris.
                (one.lch[0], one.lch[1]) = (one.lch[0].clamp(0.5, 0.8), one.lch[1].max(0.12))
            }
            tone::join(one.lch)
        };
        let track = Track::round([x as f32, mid as f32 - 5., w as f32, 10.], 5.);
        b.within(&track, || {
            for n in 0..PARTS {
                let (a, z) = (w * n / PARTS, w * (n + 1) / PARTS);
                let color = color((n as f32 + 0.5) / PARTS as f32);
                b.rect(x + a, mid - 5, z - a + 1, 10, 0, color)
            }
        });
        let at = x + (w as f32 * now.part(i)).round() as i32;
        let r = if self.p.held == Some(Slider::Tone(i)) {
            11
        } else {
            9
        };
        b.rect(at - r, mid - r, r * 2, r * 2, r, 0xffff_ffff);
        b.stroke([at - r, mid - r, r * 2, r * 2], r, 1., 0x5000_0000);
        b.rect(
            at - r + 3,
            mid - r + 3,
            r * 2 - 6,
            r * 2 - 6,
            r - 3,
            color(now.part(i)),
        );
        self.p.tracks.push(([x - 9, y, w + 18, h], Slider::Tone(i)));
        let label = name.to_lowercase();
        for (x, g, what, delta) in [
            (x - 46, "\u{e738}", tr!("Reducir"), -1),
            (x + w + 12, "\u{e710}", tr!("Aumentar"), 1),
        ] {
            let area = [x, y, 32, h];
            self.glow(area, t.inner);
            b.glyph(g, area, 11, t.muted);
            self.push(
                area,
                &format!("{what} {label}: {value}"),
                Action::Tone(i, delta),
            )
        }
    }
    /// Lo que una aplicación pide para su icono: dejarlo, cambiarle el dibujo o el color.
    pub(super) fn wishes(&mut self, key: &str, top: i32, c: &Config) {
        let (b, t) = (self.b, self.t);
        let mark = c.signs.get(key).and_then(|v| Mark::read(v));
        let mark = mark.unwrap_or_default();
        let wish = |w: Wish| Action::Wish(key.into(), w);
        let mut flow = Flow::new(self.l.text, top, self.l.edge - self.l.text, 6);
        let auto = !mark.plain && !mark.icon && mark.sign.is_none();
        for (r, (name, w, on)) in flow.split(34, &[1.; 3]).into_iter().zip([
            (tr!("Como los demás"), Wish::Auto, auto),
            (tr!("Placa con su dibujo"), Wish::Icon, mark.icon),
            (tr!("Sin cambios"), Wish::Plain, mark.plain),
        ]) {
            self.button(r, name, wish(w), on);
            self.option(true, on)
        }
        let y = top + 46;
        b.text(
            tr!("Dibujo"),
            [self.l.text, y, 200, 24],
            12,
            t.muted,
            false,
            false,
        );
        let mut flow = Flow::new(self.l.text - 4, y + 26, self.l.edge - self.l.text + 8, 0);
        let areas = flow.grid(13, 44, signs::SIGNS.len());
        for (r, (id, name, _)) in areas.into_iter().zip(signs::SIGNS) {
            let [x, y, w, h] = r;
            let on = mark.sign == Some(id);
            let r = [x + 2, y + 2, w - 4, h - 4];
            if on {
                b.rect(r[0], r[1], r[2], r[3], t.inner, t.tile);
                b.stroke(r, t.inner, 1.5, t.accent)
            }
            self.glow(r, t.inner);
            // Va por la caché y no directo: sus huecos borran, y acá agujerearían el panel.
            let path = styled("mono", &format!("{}{id}", plates::SAMPLE));
            let at = [x + (w - 24) / 2, y + (h - 24) / 2];
            b.icon(&mut self.p.icons, &path, "", at[0], at[1], 24);
            let name = tr!(name);
            self.tip(r, name, wish(Wish::Sign(id)));
            self.push(
                r,
                &say!("Dibujo: {name}", "Drawing: {name}"),
                wish(Wish::Sign(id)),
            );
            self.option(true, on)
        }
        let y = y + 26 + 88 + 10;
        b.text(
            tr!("Color"),
            [self.l.text, y, 60, 34],
            13,
            t.fg,
            false,
            false,
        );
        let r = [self.l.text + 66, y, 110, 34];
        self.button(
            r,
            tr!("Automático"),
            wish(Wish::Color(None)),
            mark.color.is_none(),
        );
        self.option(true, mark.color.is_none());
        for (i, color) in HUES.into_iter().enumerate() {
            let r = [self.l.text + 186 + i as i32 * 38, y, 36, 34];
            let on = mark.color == Some(color);
            self.glow(r, 12);
            let [x, y, w, h] = r;
            if on {
                b.stroke([x + 3, y + 2, 30, 30], 15, 2., t.fg)
            }
            b.rect(x + (w - 22) / 2, y + (h - 22) / 2, 22, 22, 11, color);
            let code = themes::text(color);
            self.push(r, &format!("Color {code}"), wish(Wish::Color(Some(color))));
            self.option(true, on)
        }
        let area = [self.l.edge - 92, y, 92, 34];
        self.input(area, tr!("Color propio"), Field::Mark(key.into()), c, true)
    }
}
/// Un fondo suave con dos luces, de los colores del tema.
pub fn scenery(b: &Canvas, [x, y, w, h]: Area, t: &Theme) {
    if t.contrast {
        return b.rect(x, y, w, h, 0, t.bg | 0xff00_0000);
    }
    let dark = t.dark();
    let tone = |color: u32, light: f32, chroma: f32| {
        let own = if tone::gray(color) { 0.02 } else { chroma };
        tone::at(color, light, own)
    };
    let (far, near) = if dark { (0.34, 0.62) } else { (0.9, 0.74) };
    let (a, z) = (tone(t.accent, far, 0.09), tone(t.second, near, 0.12));
    b.gradient([x, y, w, h], 0, a, z, 38.);
    // Manchas grandes y sin borde: se ven igual con desenfoque que sin él.
    let spot = |cx: f32, cy: f32, part: f32, color: u32| {
        let r = (w.max(h) as f32 * part) as i32;
        let (cx, cy) = (x + (w as f32 * cx) as i32, y + (h as f32 * cy) as i32);
        let core = r / 3;
        b.shadow(
            [cx - core / 2, cy - core / 2, core, core],
            core / 2,
            r,
            color,
        )
    };
    let light = if dark { 0.7 } else { 0.86 };
    spot(0.16, 0.2, 0.34, alpha(tone(t.accent, light, 0.15), 0.9));
    spot(0.88, 0.76, 0.4, alpha(tone(t.second, light, 0.15), 0.85));
    let glow = tone::turn(t.accent, 40.);
    spot(0.62, 0.05, 0.22, alpha(tone(glow, light + 0.06, 0.12), 0.7))
}
/// Colores que le quedan bien a un tema para el papel que se está retocando.
fn ideas(file: &themes::File, now: Tint) -> [u32; 10] {
    let role = |r: Role| file.role(now.dark, r).unwrap_or(0xff80_8080);
    let (accent, second) = (role(Role::Accent), role(Role::Second));
    let hues = |light: f32, chroma: f32| {
        let turns = [0., 30., 60., 120., 180., 210., 270., 330.];
        let mut out = [0; 10];
        for (to, by) in out.iter_mut().zip(turns) {
            *to = tone::at(tone::turn(accent, by), light, chroma)
        }
        out[8] = tone::at(second, light, chroma);
        out[9] = tone::join([light, 0.004, 260.]);
        out
    };
    match (now.role, now.dark) {
        (Role::Ground, true) => hues(0.22, 0.04),
        (Role::Ground, false) => hues(0.955, 0.022),
        (Role::Text, true) => hues(0.96, 0.02),
        (Role::Text, false) => hues(0.26, 0.05),
        (Role::Alert, dark) => {
            let mut out = [0; 10];
            for (i, to) in out.iter_mut().enumerate() {
                let light = if dark { 0.78 } else { 0.48 };
                *to = tone::join([light, 0.15, 350. + i as f32 * 8.])
            }
            out
        }
        (_, true) => hues(0.8, 0.11),
        (_, false) => hues(0.46, 0.14),
    }
}
#[test]
fn wishes_keep_what_they_can() {
    let blue = Some(0xff2f_7ae5);
    let both = Wish::Sign("musica").apply(Wish::Color(blue).apply(Mark::default()));
    assert_eq!((both.sign, both.color), (Some("musica"), blue));
    // Volver al de siempre deja el color elegido; dejarlo sin tocar, nada.
    assert_eq!(
        Wish::Auto.apply(both),
        Mark {
            color: blue,
            ..Mark::default()
        }
    );
    assert_eq!(
        Wish::Plain.apply(both),
        Mark {
            plain: true,
            ..Mark::default()
        }
    );
    assert!(!Wish::Color(blue).apply(Wish::Plain.apply(both)).plain);
    let own = Wish::Icon.apply(both);
    assert!(own.icon && own.sign.is_none() && Mark::read(&own.text()) == Some(own));
}
#[test]
fn tint_remembers_the_hue() {
    let mut tint = Tint {
        lch: tone::split(0xff2f_7ae5),
        ..Tint::default()
    };
    let hue = tint.lch[2];
    tint.put(2, 0.);
    assert_eq!(tone::join(tint.lch), 0xff00_0000);
    tint.put(2, 0.6);
    assert!((tone::split(tone::join(tint.lch))[2] - hue).abs() < 3.);
    for i in 0..3 {
        tint.put(i, 0.5);
        assert!((tint.part(i) - 0.5).abs() < 0.01 && !tint.text(i).is_empty())
    }
}
