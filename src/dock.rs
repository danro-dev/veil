use crate::{
    draw::{Cache, Canvas},
    shell::Entry,
    theme::{alpha, wave, Config, Theme},
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

pub fn time() -> String {
    let mut t = Default::default();
    unsafe { GetLocalTime(&mut t) };
    format!("{:02}:{:02}", t.wHour, t.wMinute)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Logo,
    App(usize),
    Clock,
    None,
}
#[derive(Default)]
pub struct Motion {
    pub attention: std::collections::HashSet<crate::shell::WindowId>,
    pub zooms: Vec<f32>,
    pub offset: usize,
    pub hover: Option<f32>,
}
pub struct Layout {
    pub width: i32,
    pub height: i32,
    pub size: i32,
    pub step: i32,
    pub count: usize,
    pad: i32,
    clock: i32,
    base: i32,
    spread: f32,
    zoom: f32,
    scale: f32,
}
impl Layout {
    pub fn new(c: &Config, n: usize, available: i32, scale: f32) -> Self {
        let px = |v: i32| (v as f32 * scale).round() as i32;
        let pad = px(12);
        let clock = if c.clock { px(78) } else { 0 };
        let room = available - pad * 5 - clock;
        let gap = px(c.gap);
        let zoom = c.zoom;
        let extra = (zoom - 1.) * (c.spread + 0.25);
        let size = if c.touch {
            px(c.size.max(48))
        } else {
            px(c.size).min(
                (((room - (n as i32) * gap) as f32 / (n as f32 + 1. + extra)).floor() as i32)
                    .max(px(24)),
            )
        };
        let step = size + gap;
        let reserve = (size as f32 * extra).ceil() as i32;
        let count = n.min(((room - size - reserve) / step).max(1) as usize);
        let base = pad * 3 + size + clock + step * count as i32;
        Self {
            width: (base + reserve + pad * 2).min(available),
            height: (size as f32 * zoom).ceil() as i32 + px(80),
            size,
            step,
            count,
            pad,
            clock,
            base,
            spread: c.spread,
            zoom,
            scale,
        }
    }
    pub fn tick(&self, m: &mut Motion, c: &Config, dt: f32) -> bool {
        m.zooms.resize(self.count, 0.);
        let mut moving = false;
        for (i, z) in m.zooms.iter_mut().enumerate() {
            let goal = m.hover.map_or(0., |x| wave(x - i as f32, self.spread));
            if !c.motion || (goal - *z).abs() < 0.004 {
                *z = goal
            } else {
                *z += (goal - *z) * (1. - (-dt * 20.).exp());
                moving = true
            }
        }
        moving
    }
    fn sizes(&self, m: &Motion) -> Vec<i32> {
        m.zooms
            .iter()
            .map(|z| (self.size as f32 * (1. + (self.zoom - 1.) * z)).round() as i32)
            .collect()
    }
    pub fn hit(&self, m: &Motion, x: i32, y: i32) -> (Hit, Option<f32>) {
        let sizes = self.sizes(m);
        let w = self.base + sizes.iter().map(|s| *s - self.size).sum::<i32>();
        let left = (self.width - w) / 2;
        if x < left || x > left + w || y >= self.height - 3 {
            return (Hit::None, None);
        }
        let mut start = left + self.pad * 2 + self.size;
        let bottom = self.height - self.pad * 2;
        if x < start && y >= bottom - self.size - self.pad {
            return (Hit::Logo, None);
        }
        for (i, s) in sizes.iter().enumerate() {
            let width = s + self.step - self.size;
            if (start..start + width).contains(&x) && y >= bottom - s - self.pad {
                let t = i as f32 + (x - start) as f32 / width as f32 - 0.5;
                return (Hit::App(i + m.offset), Some(t));
            }
            start += width;
        }
        if self.clock > 0 && x >= start && y >= bottom - self.size - self.pad {
            return (Hit::Clock, None);
        }
        (Hit::None, None)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        b: &Canvas,
        cache: &mut Cache,
        m: &Motion,
        apps: &[Entry],
        c: &Config,
        t: &Theme,
        active: isize,
        invalid: bool,
    ) {
        b.clear();
        let sizes = self.sizes(m);
        let w = self.base + sizes.iter().map(|s| *s - self.size).sum::<i32>();
        let px = |v: i32| (v as f32 * self.scale).round() as i32;
        let p = self.pad;
        let x = (self.width - w) / 2;
        let bottom = b.h - p * 2;
        let y = bottom - self.size - p;
        let h = self.size + 2 * p;
        let r = if c.style == "material" {
            h / 2
        } else {
            px(c.radius)
        };
        let minimal = c.style == "minimal";
        if t.contrast {
            b.rect(x, y, w, h, r, t.edge);
            b.rect(x + 2, y + 2, w - 4, h - 4, r, t.bg);
        } else if !minimal {
            for a in 1..=5 {
                b.rect(x - a, y - a + 3, w + 2 * a, h + 2 * a, r + a, 0x08000000);
            }
            b.rect(x, y, w, h, r, alpha(t.bg, c.opacity));
            if c.style == "glass" {
                b.rect(x + 1, y + 1, w - 2, h / 2, r, 0x0affffff);
            }
            b.rect(x + r.min(h / 2), y, w - 2 * r.min(h / 2), 1, 0, 0x68ffffff);
        } else {
            b.rect(x, y, w, h, r, alpha(t.bg, c.opacity * 0.82))
        }
        let s = self.size;
        let cx = x + p + s / 2;
        let cy = bottom - s / 2;
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let d = s * 42 / 100;
            let f = s as f32 * 0.23;
            b.rect(
                cx + (a.cos() * f).round() as i32 - d / 2,
                cy + (a.sin() * f).round() as i32 - d / 2,
                d,
                d,
                d,
                t.accent,
            );
        }
        b.rect(cx - s / 8, cy - s / 8, s / 4, s / 4, s, t.bg);
        if invalid {
            b.text(
                "!",
                [cx, cy - s / 2, s / 2, s / 2],
                px(15),
                0xffff735e,
                true,
                true,
            )
        }
        let mut start = x + p * 2 + s;
        b.rect(start - p / 2, bottom - s + 4, 1, s - 8, 0, t.edge);
        let mut label = None;
        for (i, sz) in sizes.iter().enumerate() {
            let Some(a) = apps.get(i + m.offset) else {
                break;
            };
            let tile = sz + self.step - s;
            let mid = start + tile / 2;
            let is_active = a.windows.iter().any(|w| w.id.hwnd == active);
            let top = bottom - sz - (m.zooms[i] * px(5) as f32) as i32;
            if c.style == "material" && is_active {
                b.rect(mid - sz / 2 - 3, top - 3, sz + 6, sz + 6, sz / 3, t.tile);
            }
            b.icon(cache, &a.path, &a.name, mid - sz / 2, top, *sz);
            if a.windows.iter().any(|w| m.attention.contains(&w.id)) {
                b.rect(mid + sz / 2 - px(11), top, px(12), px(12), px(6), t.accent);
            }
            if !a.windows.is_empty() {
                let len = px(if is_active {
                    14
                } else if a.windows.len() > 1 {
                    8
                } else {
                    4
                });
                b.rect(
                    mid - len / 2,
                    bottom + p / 3,
                    len,
                    px(4),
                    px(2),
                    if is_active {
                        t.accent
                    } else if a.windows.iter().all(|w| w.minimized) {
                        t.edge
                    } else {
                        t.muted
                    },
                );
            }
            if m.hover.is_some_and(|v| (v - i as f32).abs() <= 0.5) {
                let name = if !c.group_windows {
                    a.windows.first().map_or(&a.name, |w| &w.title)
                } else {
                    &a.name
                };
                label = Some((mid, top, name))
            }
            start += tile;
        }
        if self.clock > 0 {
            b.rect(
                start + p / 2,
                bottom - s,
                self.clock - p / 2,
                s,
                s / 2,
                t.tile,
            );
            b.text(
                &time(),
                [start + p / 2, bottom - s, self.clock - p / 2, s],
                px(15),
                t.fg,
                true,
                true,
            );
        }
        if let Some((mid, top, name)) = label {
            let width = (px(name.chars().count() as i32 * 8 + 24)).clamp(px(64), px(260).min(b.w));
            let left = (mid - width / 2).clamp(0, b.w - width);
            let y = top - px(44);
            b.rect(left, y, width, px(31), px(12), t.bg);
            b.text(
                name,
                [left + 4, y, width - 8, px(31)],
                px(13),
                t.fg,
                false,
                true,
            );
        }
    }
}
#[test]
fn hover_retains_target() {
    let mut c = Config::parse(include_str!("../config.example.toml")).unwrap();
    c.zoom = 1.7;
    c.motion = true;
    c.size = 39;
    c.gap = 8;
    let l = Layout::new(&c, 26, 1908, 1.25);
    for i in 0..l.count {
        let mut m = Motion::default();
        l.tick(&mut m, &c, 1.);
        let x = (l.width - l.base) / 2 + l.pad * 2 + l.size + l.step * i as i32 + l.step / 2;
        let y = l.height - l.pad * 2 - l.size / 2;
        for _ in 0..50 {
            let (hit, f) = l.hit(&m, x, y);
            assert_eq!(hit, Hit::App(i));
            m.hover = f;
            l.tick(&mut m, &c, 0.016);
        }
        assert!(m.zooms[i] > 0.88);
        m.hover = None;
        l.tick(&mut m, &c, 1.);
        assert_eq!(l.sizes(&m)[i], l.size);
    }
}
#[test]
fn expansion_fits() {
    let c = Config::parse(include_str!("../config.example.toml")).unwrap();
    for w in [1024, 1366, 1920, 3840] {
        let l = Layout::new(&c, 28, w, 1.25);
        let mut m = Motion {
            hover: Some(5.),
            ..Default::default()
        };
        l.tick(&mut m, &c, 1.);
        assert!(l.width <= w);
        assert!(l.base + l.sizes(&m).iter().map(|s| *s - l.size).sum::<i32>() <= l.width);
    }
}
