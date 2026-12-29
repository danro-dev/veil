use crate::appbar::HEIGHT as H;
use crate::{
    panel::{Action, Page},
    system::{self, Command as Cmd},
    Cache, Canvas, Entry, Theme, WindowId,
};
use Action::{Page as Open, System as Key};

// The targets below are also the hit map for the last rendered frame.
#[derive(Default)]
pub struct Targets(pub Vec<(i32, i32, Action, Action)>);
impl Targets {
    pub fn hit(&self, x: i32, right: bool) -> Option<Action> {
        self.0
            .iter()
            .rev()
            .find(|(l, w, _, _)| (*l..l + w).contains(&x))
            .map(|(_, _, a, b)| if right { b } else { a }.clone())
    }
}
pub fn paint(
    b: &Canvas,
    t: &Theme,
    apps: &[Entry],
    active: isize,
    status: &system::Status,
    seconds: bool,
    cache: &mut Cache,
) -> Targets {
    let mut hits = Targets::default();
    let mut add = |x, w, a, r| hits.0.push((x, w, a, r));
    b.clear();
    b.rect(0, 0, b.w, H, 0, t.bg);
    let subtle = crate::theme::mix(t.bg, t.fg, 0.075);
    let title = apps
        .iter()
        .find(|a| a.windows.iter().any(|v| v.id.hwnd == active))
        .map_or("Escritorio", |a| &a.name);
    let compact = b.w < 1040;
    b.rect(7, 5, 27, 26, 13, t.tile);
    b.text("\u{e80f}", [7, 4, 27, 27], 15, t.accent, false, true);
    add(0, 40, Key(Cmd::Start), Key(Cmd::Advanced));
    for (x, g, a, r) in [
        (40, "\u{e721}", Open(Page::Overview), Key(Cmd::Search)),
        (74, "\u{e7f4}", Open(Page::System), Key(Cmd::Tasks)),
    ] {
        b.text(g, [x, 0, 34, H], 16, t.fg, false, true);
        add(x, 34, a, r);
    }
    let center = b.w / 2;
    let right = b.w
        - if compact {
            220
        } else if b.w >= 1220 {
            430
        } else {
            326
        };
    let room = (right - center).min(center - 116).max(0);
    let capacity = ((room * 2 - 14) / 34).clamp(0, 9) as usize;
    let mut windows: Vec<(WindowId, &Entry)> = apps
        .iter()
        .flat_map(|a| a.windows.iter().map(move |w| (w.id, a)))
        .collect();
    windows.sort_by_key(|(id, a)| (&a.key, id.hwnd));
    let index = windows
        .iter()
        .position(|(id, _)| id.hwnd == active)
        .unwrap_or(0);
    let start = index
        .saturating_sub(capacity / 2)
        .min(windows.len().saturating_sub(capacity));
    let n = windows.len().min(capacity) as i32;
    let left = center - 17 * n;
    if n > 0 {
        b.rect(left - 6, 3, n * 34 + 12, 30, 15, subtle);
    }
    for (i, (id, app)) in windows.into_iter().skip(start).take(capacity).enumerate() {
        let x = left + i as i32 * 34;
        if id.hwnd == active {
            b.rect(x + 1, 5, 32, 26, 12, t.tile);
            b.rect(x + 12, 29, 10, 2, 1, t.accent)
        }
        b.icon(cache, &app.path, &app.name, x + 8, 8, 18);
        add(x, 34, Action::Focus(id), Open(Page::Overview));
    }
    if left > 180 {
        let end = if left > 536 { left - 142 } else { left - 7 };
        b.rect(114, 11, 1, 14, 0, t.edge);
        b.text(
            title,
            [126, 0, (end - 138).min(350), H],
            13,
            t.fg,
            true,
            false,
        );
        add(
            109,
            (end - 109).min(374),
            Open(Page::Overview),
            Key(Cmd::Tasks),
        );
    }
    if left > 536 {
        let x = left - 132;
        b.rect(x, 4, 113, 28, 14, subtle);
        for (i, (icon, key)) in [("\u{e892}", 177), ("\u{e768}", 179), ("\u{e893}", 176)]
            .into_iter()
            .enumerate()
        {
            let l = x + 4 + i as i32 * 35;
            b.text(
                icon,
                [l, 0, 35, H],
                14,
                if i == 1 { t.accent } else { t.fg },
                false,
                true,
            );
            add(l, 35, Action::Media(key), Open(Page::Controls));
        }
    }
    let mut edge = b.w;
    let mut item = |width: i32, g: &str, label: &str, a, r, accent: bool| {
        edge -= width;
        let color = if accent { t.accent } else { t.fg };
        if !g.is_empty() {
            b.text(
                g,
                [edge, 0, if label.is_empty() { width } else { 30 }, H],
                16,
                color,
                false,
                true,
            )
        }
        if !label.is_empty() {
            let dx = if g.is_empty() { 0 } else { 26 };
            b.text(label, [edge + dx, 0, width - dx, H], 13, color, true, true)
        }
        add(edge, width, a, r);
    };
    item(
        36,
        "\u{e713}",
        "",
        Open(Page::Settings),
        Key(Cmd::Desktop),
        false,
    );
    item(30, "\u{e70e}", "", Open(Page::Tray), Key(Cmd::Tray), false);
    if !compact {
        item(
            70,
            "\u{e83f}",
            status.power.trim_start_matches("⚡ "),
            Open(Page::Controls),
            Action::Launch("ms-settings:powersleep".into()),
            status.power.starts_with('⚡'),
        );
    }
    item(
        32,
        if status.sound == "Silencio" {
            "\u{e74f}"
        } else {
            "\u{e767}"
        },
        "",
        Action::Volume(0),
        Open(Page::Controls),
        false,
    );
    item(
        32,
        if status.net == "Sin red" {
            "\u{e774}"
        } else {
            "\u{e701}"
        },
        "",
        Open(Page::Network),
        Open(Page::Controls),
        status.net == "Sin red",
    );
    if !compact {
        item(
            38,
            "",
            &status.language,
            Key(Cmd::Language),
            Open(Page::System),
            false,
        )
    }
    let d = system::now();
    let mut date = format!("{:02}:{:02}", d.wHour, d.wMinute);
    if seconds {
        date += &format!(":{:02}", d.wSecond)
    }
    if b.w >= 1220 {
        date += &format!(
            "   ·   {} {:02}/{:02}",
            ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"][d.wDayOfWeek as usize],
            d.wDay,
            d.wMonth
        )
    }
    let width = if b.w >= 1220 { 174 } else { 70 };
    let x = (center + 17 * n + 19).min(edge - width - 6);
    if x > center + 17 * n + 8 {
        b.rect(x, 4, width, 28, 14, subtle);
        b.text(&date, [x, 0, width, H], 13, t.fg, true, true);
        add(x, width, Open(Page::Calendar), Open(Page::System));
    }
    hits
}
#[test]
fn bounds() {
    let map = Targets(vec![(10, 30, Open(Page::Network), Open(Page::Controls))]);
    assert_eq!(map.hit(10, false), Some(Open(Page::Network)));
    assert_eq!(map.hit(39, true), Some(Open(Page::Controls)));
    assert_eq!(map.hit(40, false), None)
}
