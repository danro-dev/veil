//! Medidas editables. Un solo lugar para nombre, rango, paso, lectura y escritura.
use crate::theme::Config;

/// Una medida es un número de la configuración: texto, clave, mínimo, máximo, paso y lugar.
macro_rules! knobs {
    ($($name:ident $label:literal $key:literal $min:literal $max:literal $step:literal $($field:ident).+ $kind:ident;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Knob {
            $($name,)*
        }
        use Knob::*;
        const ALL: &[Knob] = &[$($name,)*];
        impl Knob {
            pub fn label(self) -> &'static str {
                match self {
                    $($name => tr!($label),)*
                }
            }
            /// Clave en config.toml. Con punto, dentro de una tabla.
            pub fn key(self) -> &'static str {
                match self {
                    $($name => $key,)*
                }
            }
            /// Mínimo, máximo y paso.
            pub fn range(self) -> (f32, f32, f32) {
                match self {
                    $($name => ($min, $max, $step),)*
                }
            }
            pub fn get(self, c: &Config) -> f32 {
                match self {
                    $($name => c.$($field).+ as f32,)*
                }
            }
            fn put(self, c: &mut Config, v: f32) {
                match self {
                    $($name => c.$($field).+ = v as $kind,)*
                }
            }
        }
    };
}
knobs! {
    Size "Tamaño de iconos" "size" 18. 72. 1. size i32;
    Gap "Separación" "gap" 0. 32. 1. gap i32;
    Margin "Distancia al borde" "margin" 0. 180. 2. margin i32;
    Zoom "Ampliación" "zoom" 1. 2.3 0.1 zoom f32;
    Spread "Alcance de la ampliación" "spread" 1. 5. 0.1 spread f32;
    Radius "Redondeo" "radius" 0. 80. 2. radius i32;
    DockPad "Relleno" "dock_pad" 3. 24. 1. dock_pad i32;
    DotSize "Indicadores" "dot_size" 2. 8. 1. dot_size i32;
    Opacity "Opacidad" "opacity" 0.55 1. 0.01 opacity f32;
    Tint "Tinte del cristal" "tint" 0.5 0.95 0.01 tint f32;
    Shine "Brillo del cristal" "shine" 0. 1. 0.05 shine f32;
    Saturation "Saturación" "saturation" 1. 2. 0.05 saturation f32;
    IconScale "Tamaño dentro de la placa" "icon_scale" 0.5 0.9 0.02 icon_scale f32;
    Border "Grosor del borde" "border" 0. 4. 0.5 border f32;
    BorderAlpha "Intensidad del borde" "border_alpha" 0. 1. 0.02 border_alpha f32;
    Shadow "Sombra" "shadow" 0. 1. 0.05 shadow f32;
    PanelRadius "Redondeo de paneles" "panel_radius" 0. 32. 1. panel_radius i32;
    InnerRadius "Redondeo de botones" "inner_radius" 0. 20. 1. inner_radius i32;
    TextScale "Tamaño del texto" "text_scale" 0.85 1.5 0.05 text_scale f32;
    PanelScale "Tamaño de paneles" "panel_scale" 0.85 1.4 0.05 panel_scale f32;
    ViewScale "Tamaño de la vista general" "view_scale" 0.7 1.3 0.05 view_scale f32;
    BarHeight "Altura" "bar_height" 18. 48. 1. bar_height i32;
    BarIcons "Tamaño de iconos" "bar_icons" 10. 28. 1. bar_icons i32;
    BarCurve "Curva" "bar_curve" 0. 32. 1. bar_curve i32;
    BarGap "Aire entre módulos" "bar_gap" 0. 16. 1. bar_gap i32;
    MediaRest "Minutos en pausa" "media_rest" 0. 60. 1. media_rest u8;
    MediaTitle "Largo del título" "media_title" 60. 360. 10. media_title i32;
    MenuDelay "Espera del submenú" "menus.delay" 0. 600. 20. menus.delay i32;
    MenuRadius "Redondeo del menú" "menus.radius" -1. 24. 1. menus.radius i32;
    LaunchColumns "Columnas" "launcher.columns" 4. 10. 1. launcher.columns i32;
    LaunchIcon "Iconos del lanzador" "launcher.icon" 32. 96. 4. launcher.icon i32;
    LaunchWidth "Ancho del lanzador" "launcher.width" 480. 1200. 20. launcher.width i32;
    LaunchHeight "Alto del lanzador" "launcher.height" 400. 900. 20. launcher.height i32;
    WallBlur "Desenfocar" "wallpapers.blur" 0. 100. 5. wallpapers.blur i32;
    WallDim "Oscurecer" "wallpapers.dim" 0. 90. 5. wallpapers.dim i32;
    RestIdle "Minutos sin uso para entrar" "rest.idle" 0. 60. 1. rest.idle i32;
    RestGrace "Segundos de gracia" "rest.grace" 0. 60. 1. rest.grace i32;
    RestBlur "Desenfoque de reposo" "rest.blur" 0. 1. 0.05 rest.blur f32;
    RestDim "Oscurecer en reposo" "rest.dim" 0. 1. 0.05 rest.dim f32;
    WindowGap "Espacio entre ventanas" "tiling.gap" 0. 24. 1. tiling.gap i32;
    OsdSize "Tamaño del indicador" "osd.size" 0.8 1.6 0.05 osd.size f32;
    IslandTint "Opacidad de la isla" "island.tint" 0.55 1. 0.01 island.tint f32;
    MindWide "Ancho del asistente" "mind.wide" 400. 760. 20. mind.wide i32;
    MindText "Letra de la conversación" "mind.text" 13. 20. 1. mind.text i32;
    WallMinutes "Minutos por imagen" "wallpapers.minutes" 1. 240. 1. wallpapers.minutes i32;
}
pub const DOCK: [Knob; 9] = [
    Size, Gap, Margin, Zoom, Spread, Radius, DockPad, DotSize, Opacity,
];
pub const EDGE: [Knob; 5] = [Border, BorderAlpha, Shadow, PanelRadius, InnerRadius];
pub const SCALE: [Knob; 3] = [TextScale, PanelScale, ViewScale];
pub const BAR: [Knob; 4] = [BarHeight, BarIcons, BarCurve, BarGap];
pub const LAUNCHER: [Knob; 4] = [LaunchColumns, LaunchIcon, LaunchWidth, LaunchHeight];
/// Valor que deja el relleno en manos del tamaño del icono.
pub const AUTO_PAD: i32 = 3;
/// Las que devuelve «Medidas originales».
pub fn sizes() -> impl Iterator<Item = Knob> {
    DOCK.into_iter()
        .chain(BAR)
        .chain(EDGE)
        .chain(SCALE)
        .chain(LAUNCHER)
        .chain([Tint, Shine, Saturation, IconScale])
}
pub fn all() -> impl Iterator<Item = Knob> {
    ALL.iter().copied()
}

impl Knob {
    pub fn valid(self, c: &Config) -> bool {
        let (min, max, _) = self.range();
        (min..=max).contains(&self.get(c))
    }
    pub fn set(self, c: &mut Config, value: f32) {
        let (min, max, step) = self.range();
        // Redondear a centésimas evita guardar 1.7000000476 en el TOML.
        let v = (((value / step).round() * step).clamp(min, max) * 100.).round() / 100.;
        self.put(c, v)
    }
    pub fn step(self, c: &mut Config, delta: i32) {
        let (_, _, step) = self.range();
        self.set(c, self.get(c) + step * delta as f32)
    }
    /// Posición de 0 a 1 dentro del rango.
    pub fn fraction(self, c: &Config) -> f32 {
        let (min, max, _) = self.range();
        ((self.get(c) - min) / (max - min)).clamp(0., 1.)
    }
    pub fn place(self, c: &mut Config, fraction: f32) {
        let (min, max, _) = self.range();
        self.set(c, min + (max - min) * fraction.clamp(0., 1.))
    }
    pub fn percent(self) -> bool {
        matches!(
            self,
            Opacity
                | Tint
                | Shine
                | Saturation
                | IconScale
                | BorderAlpha
                | Shadow
                | TextScale
                | PanelScale
                | ViewScale
                | RestBlur
                | RestDim
                | OsdSize
                | IslandTint
        )
    }
    pub fn text(self, c: &Config) -> String {
        let v = self.get(c);
        match self {
            Zoom => format!("{v:.1}×"),
            _ if self.percent() => crate::lang::percent((v * 100.).round() as i32),
            MenuRadius if v < 0. => tr!("Tema").into(),
            RestIdle if v == 0. => tr!("Nunca").into(),
            DockPad if c.dock_pad == AUTO_PAD => "Auto".into(),
            Spread | Border => crate::lang::decimal(format!("{v:.1}").replace(".0", "")),
            _ => format!("{}", v as i32),
        }
    }
    /// Lee un valor escrito a mano, como se muestra. Fuera de rango queda en el extremo.
    pub fn read(self, text: &str) -> Option<f32> {
        let digits = text.trim().trim_end_matches(['%', '×', ' ']);
        let v: f32 = digits.replace(',', ".").parse().ok()?;
        let v = if self.percent() { v / 100. } else { v };
        v.is_finite().then_some(v)
    }
}
#[test]
fn typed_values() {
    let mut c = Config::factory();
    for (k, text, expected) in [
        (Size, "52", 52.),
        (Tint, "70 %", 0.7),
        (Zoom, "1,5", 1.5),
        (Border, "2,5", 2.5),
        (Size, "900", 72.),
    ] {
        k.set(&mut c, k.read(text).unwrap());
        assert!((k.get(&c) - expected).abs() < 0.001, "{k:?}");
    }
    assert!(Size.read("grande").is_none() && Size.read("inf").is_none());
    for k in all() {
        k.set(&mut c, k.range().0);
        k.step(&mut c, 1);
        let shown = k.text(&c);
        let v = k.read(&shown).unwrap_or_else(|| panic!("{k:?}: {shown}"));
        assert!((v - k.get(&c)).abs() < 0.006, "{k:?}: {shown}");
    }
}
#[test]
fn ranges_round_trip() {
    let mut c = Config::parse(include_str!("../config.example.toml")).unwrap();
    for k in all() {
        let (min, max, _) = k.range();
        for (fraction, expected) in [(-1., min), (0., min), (1., max), (9., max)] {
            k.place(&mut c, fraction);
            assert!((k.get(&c) - expected).abs() < 0.001, "{k:?}");
            assert!(k.valid(&c));
        }
        k.step(&mut c, 1);
        assert!((k.get(&c) - max).abs() < 0.001);
        k.step(&mut c, -1);
        assert!(k.get(&c) < max);
        // Lo que se muestra es lo que se guarda y se vuelve a leer.
        let text = toml::to_string(&c).unwrap();
        assert_eq!(Config::parse(&text).unwrap(), c);
    }
}
