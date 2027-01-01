//! De lo dibujado a lo que se lee en voz alta: arma la lista de controles de cada ventana y cumple
//! lo que pide un lector con las mismas funciones que un clic o una tecla.
use crate::{
    agenda, bar, catalog, cursor,
    dock::Hit,
    extras::{self, Face},
    hints::Spot,
    launcher::Kind as Tile,
    overview::Target,
    panel::{Action, Page, Slider, View},
    search::{Home, PREFIXES, SCOPES},
    uia::{self, Do, Kind, Node, Order, State, Surface},
    Ui,
};
use std::time::Instant;
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

/// Los deslizadores y el buscador no están en la lista de botones: se los distingue por número.
const SLIDER: usize = 1 << 16;
const FIND: usize = 1 << 17;
const ROW: usize = 1 << 18;
const TEXT: usize = 1 << 19;

/// Textos que no son el rótulo de un control. `place` los lleva a la pantalla.
pub fn loose(words: Vec<([i32; 4], String)>, nodes: &[Node]) -> Vec<(usize, [i32; 4], String)> {
    let mut before = 0;
    let mut out: Vec<(usize, [i32; 4], String)> = vec![];
    for (area, text) in words {
        if text.is_empty() {
            before += 1;
            continue;
        }
        let [x, y, w, h] = area;
        // El texto largo se escribe dentro del ancho que le dan: vale el comienzo, no el medio.
        let (x, y) = (x + w.min(24) / 2, y + h / 2);
        let owned = nodes.iter().any(|n| {
            let [l, t, w, h] = n.area;
            (l..l + w).contains(&x) && (t..t + h).contains(&y)
        });
        if !owned && text.chars().any(char::is_alphanumeric) {
            out.push((before, area, text))
        }
    }
    out
}
impl Ui {
    /// Un lector pidió algo, o preguntó por una ventana que todavía no se publicó.
    pub fn answer_reader(&mut self) {
        for order in uia::orders() {
            self.obey(order)
        }
        uia::dirty();
        self.publish(uia::ALL)
    }
    pub fn reader_tick(&mut self) {
        let dirty = uia::dirty();
        self.publish(dirty)
    }
    fn publish(&mut self, what: u32) {
        let front = crate::active();
        let shown = |h: HWND| unsafe { IsWindowVisible(h) } != 0;
        let send = |h: HWND, s: Option<Surface>| match s.filter(|_| shown(h)) {
            Some(s) => uia::publish(h as isize, s, front == h as isize),
            None => uia::forget(h as isize),
        };
        if what & uia::PANEL != 0 {
            for window in [true, false] {
                self.on(window, |ui| {
                    let open = ui.opened() && !ui.in_view();
                    send(ui.popup, open.then(|| ui.panel_surface()))
                })
            }
        }
        if what & uia::BAR != 0 {
            for h in self.all_bars() {
                send(h, Some(self.bar_surface(h)))
            }
        }
        if what & uia::DOCK != 0 {
            let up = !self.dodge.hidden();
            send(self.dock, up.then(|| self.dock_surface()))
        }
        if what & uia::MENU != 0 {
            let [root, child] = self.menu.surfaces(&self.c);
            send(self.menu.hwnd, root);
            send(self.menu.sub, child)
        }
        if what & uia::VIEW != 0 {
            let open = self.in_view();
            send(self.view.hwnd, open.then(|| self.view_surface()));
        }
        if what & uia::EDITOR != 0 {
            if let Some((h, s)) = self.editor_surface() {
                send(h, Some(s))
            }
        }
        if what & uia::DESK != 0 {
            for (h, s) in self.desk.surfaces() {
                send(h, Some(s))
            }
        }
        if what & uia::ISLAND != 0 {
            if let Some((h, s)) = self.island_surface() {
                send(h, Some(s))
            }
        }
        self.tell_results()
    }
    /// Cuántos resultados hay, cuando cambia lo que se busca.
    fn tell_results(&mut self) {
        let settings = !self.panel.find.is_empty() && self.on_page(Page::Settings);
        let now = if self.in_view() && !self.view.search.query.is_empty() {
            let s = &self.view.search;
            // Todavía busca archivos: se dice cuando termina.
            if s.files.waiting() {
                return;
            }
            let n = if s.nothing { 0 } else { s.rows.len() };
            Some((self.view.hwnd, s.query.clone(), n))
        } else if settings && self.panel.view == View::Rows {
            let hits = self.panel.hits.iter();
            let n = hits.filter(|h| matches!(h.1, Action::Jump(..))).count();
            Some((self.popup, self.panel.find.clone(), n))
        } else {
            None
        };
        let key = now.as_ref().map(|v| (v.1.clone(), v.2));
        if key != self.told {
            if let Some((h, _, n)) = now {
                let text = match n {
                    0 => tr!("Sin resultados").into(),
                    1 => tr!("1 resultado").into(),
                    n => say!("{n} resultados", "{n} results"),
                };
                uia::say(h as isize, text)
            }
            self.told = key
        }
    }
    pub fn all_bars(&self) -> Vec<HWND> {
        let extra = self.extra.iter().map(|e| e.hwnd);
        std::iter::once(self.top).chain(extra).collect()
    }
    fn panel_surface(&self) -> Surface {
        let p = &self.panel;
        let mut s = Surface::new(p.title());
        let mut nodes: Vec<Node> = (0..p.hits.len()).filter_map(|i| p.told(i)).collect();
        let sliders = p.tracks.iter().enumerate().filter_map(|(i, (area, k))| {
            let (name, range) = self.level(*k)?;
            let mut n = Node::new(Kind::Slider, name, *area, SLIDER + i);
            n.state = State::Range(range);
            // Con teclado se cambia desde sus botones.
            n.stop = false;
            n.away = matches!(k, Slider::Size(_) | Slider::Option(_) | Slider::Mix(_))
                && p.track(area[0] + 9, area[1] + area[3] / 2) != Some(*k);
            Some(n)
        });
        nodes.extend(sliders);
        if !p.find.is_empty() {
            let area = if p.page == Page::Welcome {
                [30, 90, 700, 34]
            } else {
                p.finder
            };
            let mut n = Node::new(Kind::Edit, tr!("Buscar"), area, FIND);
            n.state = State::Text(p.find.clone());
            n.focus = p.keyboard.is_none() && p.editing.is_none();
            nodes.push(n)
        }
        let texts = loose(self.card.words(), &nodes);
        let k = self.panel_scale;
        let place = |[x, y, w, h]: [i32; 4]| {
            let px = |v: i32| (v as f32 * k).round() as i32;
            [self.pos.x + px(x), self.pos.y + px(y), px(w), px(h)]
        };
        let mut texts = texts.into_iter().peekable();
        let speak = |s: &mut Surface, (i, area, text): (usize, [i32; 4], String)| {
            let mut n = Node::new(Kind::Text, text, place(area), TEXT);
            n.away = p.hidden(i, area[1], area[3]);
            // El lugar y no el contenido: así una hora que corre sigue siendo el mismo texto.
            s.add(("texto", area[0], area[1] + p.scroll), n)
        };
        let mut known: Vec<(u64, String, usize)> = vec![];
        for mut n in nodes {
            while texts.peek().is_some_and(|t| t.0 <= n.source) {
                if let Some(t) = texts.next() {
                    speak(&mut s, t)
                }
            }
            n.area = place(n.area);
            match p.hits.get(n.source) {
                Some((_, a)) => {
                    let what = uia::mark(a);
                    // El nombre de una fila y su interruptor hacen lo mismo: se lee uno.
                    let twin = known.iter().find(|k| k.0 == what && k.1 == n.name);
                    if let Some(i) = twin.map(|k| k.2) {
                        s.nodes[i].focus |= n.focus;
                        continue;
                    }
                    known.push((what, n.name.clone(), s.nodes.len()));
                    s.add(what, n)
                }
                None => match p.tracks.get(n.source.wrapping_sub(SLIDER)) {
                    Some((_, k)) => s.add(uia::mark(k), n),
                    None => s.add("buscar", n),
                },
            }
        }
        for t in texts {
            speak(&mut s, t)
        }
        s
    }
    /// Nombre de un deslizador, con valor, mínimo, máximo y paso.
    fn level(&self, k: Slider) -> Option<(String, [f64; 4])> {
        let p = &self.panel;
        let percent = |v: u8| [f64::from(v), 0., 100., 2.];
        // De f32 a f64 pasando por el texto: 0,85 y no 0,8500000238.
        let exact = |v: f32| v.to_string().parse().unwrap_or(f64::from(v));
        Some(match k {
            Slider::Size(k) => {
                let (min, max, step) = k.range();
                (
                    k.label().into(),
                    [k.get(&self.c), min, max, step].map(exact),
                )
            }
            Slider::Seek => {
                let s = p.song()?;
                let at = p.destination.unwrap_or_else(|| s.at(Instant::now()));
                let range = [at.round().clamp(0., s.length), 0., s.length, 10.];
                (tr!("Posición en segundos").into(), range)
            }
            Slider::App => (
                tr!("Volumen del reproductor").into(),
                percent(self.level_of(k)?),
            ),
            Slider::Volume => (tr!("Volumen").into(), percent(self.level_of(k)?)),
            Slider::Light(i) => {
                let name = &p.quick.reading.lights.get(i)?.name;
                (
                    say!("Brillo de {name}", "{name} brightness"),
                    percent(self.level_of(k)?),
                )
            }
            Slider::Mix(i) => {
                let name = &p.mix.get(i)?.1;
                (
                    say!("Volumen de {name}", "{name} volume"),
                    percent(self.level_of(k)?),
                )
            }
            Slider::Tone(i) => {
                let now = f64::from(p.tint.part(i)) * 100.;
                (
                    crate::panel::Tint::name(i).into(),
                    [now.round(), 0., 100., 1.],
                )
            }
            Slider::Option(i) => {
                let (o, now) = self.option_now(i)?;
                (o.label, [now, o.min, o.max, o.step])
            }
        })
    }
    /// Opción numérica de la escena o del widget que se mira, con su valor.
    fn option_now(&self, i: usize) -> Option<(crate::scene::Opt, f64)> {
        let (o, v) = if self.panel.page == Page::Settings {
            let spot = self.panel.placed(&self.c)?;
            let o = crate::desk::options(&spot.kind).into_iter().nth(i)?;
            let v = spot.value(&o);
            (o, v)
        } else {
            let k = self.panel.back.known()?;
            let o = k.scene.options.get(i)?.clone();
            let v = self.c.scenes.value(&k.scene.id, &o);
            (o, v)
        };
        let now = v.as_float().or(v.as_integer().map(|n| n as f64))?;
        Some((o, now))
    }
    fn bar_surface(&self, h: HWND) -> Surface {
        let mut s = Surface::new(tr!("Barra de VEIL"));
        let Some((at, scale)) = self.bar_place(h) else {
            return s;
        };
        let Some((targets, _)) = self.bar_map(h, at) else {
            return s;
        };
        let tall = self.metrics(scale).reserve();
        let names: Vec<_> = targets.list.iter().map(|t| self.bar_name(h, t)).collect();
        for (i, t) in targets.list.iter().enumerate() {
            let area = [at.x + t.x, at.y, t.w, tall];
            let mut name = names[i].clone();
            if names.iter().filter(|n| **n == name).count() > 1 {
                // Dos módulos con el mismo clic se distinguen por lo que muestran.
                name = format!("{name}, {}", t.module.name().to_lowercase())
            }
            let mut n = Node::new(Kind::Button, name, area, i);
            if let Action::Focus(id) = t.left {
                (n.kind, n.state) = (Kind::Tab, State::Chosen(id.hwnd == self.active))
            }
            n.focus = self.reach == Some((h as isize, i));
            s.add((t.module.id(), uia::mark(&t.left)), n)
        }
        s
    }
    pub fn bar_name(&self, h: HWND, t: &bar::Target) -> String {
        let told = self.describe(Spot::Bar(h, t.x)).map(|v| v.0);
        let name = told.unwrap_or_else(|| t.module.name().into());
        if t.module == crate::modules::Module::Clock {
            return format!("{}. {name}", crate::dock::time());
        }
        name
    }
    /// Controles del dock en orden, sin los separadores.
    pub fn dock_stops(&self) -> Vec<Hit> {
        let apps = self.apps.iter().enumerate();
        let apps = apps.filter(|(_, a)| extras::face(&a.path) != Some(Face::Line));
        let mut out = vec![Hit::Logo];
        out.extend(apps.map(|(i, _)| Hit::App(i)));
        if self.c.clock {
            out.push(Hit::Clock)
        }
        out
    }
    pub fn dock_area(&self, hit: Hit) -> Option<[i32; 4]> {
        let [x, y, w, h] = self.l.slot(&self.m, hit)?;
        Some([self.dock_origin.x + x, self.dock_origin.y + y, w, h])
    }
    pub fn dock_name(&self, hit: Hit) -> String {
        let app = match hit {
            Hit::Logo if self.keeper.marked() => {
                return tr!("Logo de VEIL. No pude ocultar la barra de Windows: abre Avanzado")
                    .into()
            }
            Hit::Logo if self.compat.marked() => {
                return tr!("Logo de VEIL. Windows cambió algo que VEIL usa: abre Avanzado").into()
            }
            Hit::Logo => return tr!("Logo de VEIL").into(),
            Hit::App(i) => self.apps.get(i),
            _ => None,
        };
        let Some(a) = app else {
            return say!("{}. Calendario", "{}. Calendar", crate::dock::time());
        };
        let mut name = a.name.clone();
        if a.path == extras::BIN {
            name = self.m.bin.clone().unwrap_or(name)
        }
        match a.windows.as_slice() {
            [] => {}
            [one] if one.title != name => name = format!("{name}: {}", one.title),
            [_] => name += tr!(", abierta"),
            all => name = say!("{name}, {} ventanas", "{name}, {} windows", all.len()),
        }
        match self.m.counts.get(&a.key) {
            Some(1) => name + tr!(", 1 aviso"),
            Some(n) => say!("{name}, {n} avisos", "{name}, {n} notifications"),
            None => name,
        }
    }
    fn dock_surface(&self) -> Surface {
        let mut s = Surface::new(tr!("Dock de VEIL"));
        for (i, hit) in self.dock_stops().into_iter().enumerate() {
            let area = self.dock_area(hit);
            let mut n = Node::new(
                Kind::Button,
                self.dock_name(hit),
                area.unwrap_or_default(),
                i,
            );
            n.away = area.is_none();
            n.focus = self.reach == Some((self.dock as isize, i));
            match hit {
                Hit::App(i) => s.add(&self.apps[i].key, n),
                hit => s.add(uia::mark(&hit), n),
            }
        }
        s
    }
    fn view_surface(&self) -> Surface {
        let v = &self.view;
        let mut s = Surface::new(match v.search.home {
            Home::Windows => tr!("Vista general"),
            Home::Clips => tr!("Lo que copiaste"),
            Home::Switch => tr!("Cambiar de ventana"),
            Home::Launcher => tr!("Buscar en VEIL"),
        });
        let place = |a: [i32; 4]| v.screen(a);
        let naming = v.board.naming.is_some();
        let tiles = v.search.tiles();
        let chosen = if tiles {
            v.board.selected.filter(|i| *i < v.board.tiles.len())
        } else {
            v.search.selected.filter(|i| *i < v.search.rows.len())
        };
        if v.search.home != Home::Switch {
            let mut n = Node::new(Kind::Edit, tr!("Buscar"), place(v.box_area()), FIND);
            n.state = State::Text(v.search.query.clone());
            n.focus = chosen.is_none() && !naming;
            s.add("buscar", n)
        }
        let rows = &v.search.rows;
        let spots = v.spots();
        for (i, (area, target)) in spots.iter().enumerate() {
            let (kind, name, state) = match target {
                Target::Filter(scope) => {
                    let name = SCOPES
                        .iter()
                        .find(|x| x.0 == *scope)
                        .map_or("", |x| tr!(x.1));
                    let on = State::Chosen(*scope == v.search.scope);
                    (Kind::Tab, name.to_owned(), on)
                }
                Target::Prefix(sign) => {
                    let name = PREFIXES
                        .iter()
                        .find(|p| p.0 == *sign)
                        .map_or("", |p| tr!(p.1));
                    (Kind::Button, format!("{sign} {name}"), State::Plain)
                }
                Target::Rename => {
                    let now = v.board.naming.clone();
                    let state = now.map_or(State::Plain, State::Text);
                    let kind = if naming { Kind::Edit } else { Kind::Button };
                    (kind, tr!("Nombre de la carpeta").into(), state)
                }
                Target::Up => (
                    Kind::Button,
                    tr!("Volver a las aplicaciones").into(),
                    State::Plain,
                ),
                Target::Power(n) => {
                    let name = ["", tr!("Suspender"), tr!("Reiniciar"), tr!("Apagar")];
                    let name = name.get(*n).unwrap_or(&"");
                    let asked = v.confirm.as_ref().is_some_and(|c| c.0 == *target);
                    let name = if asked {
                        say!(
                            "¿{name}? Otra vez para confirmar",
                            "{name}? Again to confirm"
                        )
                    } else {
                        name.to_string()
                    };
                    (Kind::Button, name, State::Plain)
                }
                Target::Run(a) if !rows.iter().any(|r| r.action == *a) => {
                    let name = match a {
                        Action::Close => tr!("Cerrar"),
                        Action::Page(Page::Settings) => tr!("Ajustes"),
                        a => catalog::title(a).unwrap_or(tr!("Abrir")),
                    };
                    (Kind::Button, name.into(), State::Plain)
                }
                // Saltar a una letra tiene su tecla: Alt y la letra.
                Target::Run(_) | Target::Tile(..) | Target::Letters => continue,
            };
            let mut n = Node::new(kind, name, place(*area), i);
            n.focus = naming && *target == Target::Rename;
            n.state = state;
            s.add(uia::mark(target), n)
        }
        let find = |target: &Target| spots.iter().find(|x| x.1 == *target).map(|x| place(x.0));
        let mut add = |i: usize, name: String, help: &str, target: Target, id: u64| {
            let area = find(&target);
            let mut n = Node::new(Kind::Item, name, area.unwrap_or_default(), ROW + i);
            n.state = State::Chosen(chosen == Some(i));
            n.focus = chosen == Some(i) && !naming;
            n.help = help.into();
            n.away = area.is_none();
            s.add(id, n)
        };
        if tiles {
            for (i, t) in v.board.tiles.iter().enumerate() {
                let name = match &t.kind {
                    Tile::App(_) => t.name.clone(),
                    Tile::Folder(_) => {
                        say!(
                            "Carpeta {}, {} aplicaciones",
                            "Folder {}, {} apps",
                            t.name,
                            t.inside.len()
                        )
                    }
                };
                let target = Target::Tile(i, t.kind.clone());
                add(i, name, "", target, uia::mark(&t.kind))
            }
        } else {
            for (i, r) in rows.iter().enumerate() {
                let name = if r.detail.is_empty() {
                    r.title.clone()
                } else {
                    format!("{}, {}", r.title, r.detail)
                };
                let target = Target::Run(r.action.clone());
                add(i, name, r.verb(), target, uia::mark(&r.action))
            }
        }
        if rows.is_empty() && !tiles || !v.note.is_empty() {
            for (_, area, text) in loose(v.canvas.words(), &[]) {
                let area = place(area);
                let taken = |n: &Node| {
                    let ([x, y, w, h], [l, t, ..]) = (n.area, area);
                    (x..x + w).contains(&(l + 4)) && (y..y + h).contains(&(t + 4))
                };
                if !s.nodes.iter().any(taken) {
                    let n = Node::new(Kind::Text, text.clone(), area, TEXT);
                    s.add(("texto", text), n)
                }
            }
        }
        s
    }
    /// Cumple un pedido. Se arma la lista otra vez: entre la pregunta y el pedido pudo cambiar.
    fn obey(&mut self, order: Order) {
        let h = order.hwnd as HWND;
        let find = |s: Surface| s.find(order.id);
        if h == self.float || h == self.window {
            self.on(h == self.window, |ui| {
                if let Some(n) = find(ui.panel_surface()) {
                    ui.panel_order(n, order.what)
                }
            })
        } else if h == self.view.hwnd {
            if let Some(n) = find(self.view_surface()) {
                self.view_order(n, order.what)
            }
        } else if h == self.dock {
            if let Some(n) = find(self.dock_surface()) {
                self.reach_order(h, n.source, order.what)
            }
        } else if self.is_bar(h) {
            if let Some(n) = find(self.bar_surface(h)) {
                self.reach_order(h, n.source, order.what)
            }
        } else if h == self.menu.hwnd || h == self.menu.sub {
            let [root, child] = self.menu.surfaces(&self.c);
            let s = if h == self.menu.sub { child } else { root };
            if let Some(n) = s.and_then(find) {
                self.menu_order(h, n, order.what)
            }
        } else if self.island_surface().is_some_and(|s| s.0 == h) {
            self.island_order(order)
        } else if let Some((_, s)) = self.desk.surfaces().into_iter().find(|s| s.0 == h) {
            if let Some(n) = find(s) {
                self.desk_read(h, n.source, order.what)
            }
        } else if let Some((_, s)) = self.editor_surface() {
            if let Some(n) = find(s) {
                self.editor_order(n.source, order.what)
            }
        }
    }
    fn panel_order(&mut self, n: Node, what: Do) {
        let i = n.source;
        match what {
            Do::Focus => {
                if i < self.panel.hits.len() {
                    self.commit_text();
                    self.panel.keyboard = Some(i);
                    self.panel.reveal()
                }
                unsafe {
                    SetForegroundWindow(self.popup);
                }
                self.panel()
            }
            Do::Set(v) => {
                let track = self.panel.tracks.get(i.wrapping_sub(SLIDER));
                let Some(k) = track.map(|t| t.1) else { return };
                let Some((_, [_, min, max, _])) = self.level(k) else {
                    return;
                };
                self.panel.held = Some(k);
                self.panel.original_volume = self.level_of(k);
                self.sliding = Some((k, self.c.clone()));
                self.slide_to(k, ((v - min) / (max - min)) as f32);
                self.end_slide(true)
            }
            Do::Write(text) if i == FIND => {
                self.panel.find = text;
                self.panel.keyboard = None;
                self.panel()
            }
            Do::Write(text) => match self.panel.hits.get(i).map(|h| h.1.clone()) {
                Some(Action::Write(field)) => {
                    self.commit_text();
                    self.panel.editing = Some((field, text));
                    self.commit_text();
                    self.panel()
                }
                Some(Action::Find) => {
                    self.panel.find = text;
                    self.panel()
                }
                Some(Action::Agenda(agenda::Do::Page(agenda::board::Do::Field(slot)))) => {
                    self.board_write(slot, &text)
                }
                _ => {}
            },
            Do::Press | Do::Open(_) => {
                let Some((_, a)) = self.panel.hits.get(i).cloned() else {
                    return;
                };
                self.commit_text();
                self.action(a)
            }
        }
    }
    fn view_order(&mut self, n: Node, what: Do) {
        let row = n.source.checked_sub(ROW);
        match (what, row) {
            (Do::Write(text), _) if n.source == FIND => self.action(Action::Query(text)),
            (Do::Write(text), _) => {
                if let Some(name) = &mut self.view.board.naming {
                    *name = text.chars().take(crate::launcher::NAME).collect();
                    self.commit_name()
                }
            }
            (Do::Focus, row) => {
                self.focus_view();
                if let Some(i) = row {
                    if self.view.search.tiles() {
                        let height = self.view.frame().height();
                        self.view.board.select(i, height)
                    } else {
                        self.view.search.select(i)
                    }
                    self.draw_view()
                }
            }
            (_, Some(i)) if self.view.search.tiles() => {
                if let Some(kind) = self.view.board.tiles.get(i).map(|t| t.kind.clone()) {
                    self.tap(Target::Tile(i, kind))
                }
            }
            (_, Some(i)) => {
                if let Some(a) = self.view.search.rows.get(i).map(|r| r.action.clone()) {
                    self.tap(Target::Run(a))
                }
            }
            _ => {
                if let Some(t) = self.view.spots().get(n.source).map(|s| s.1.clone()) {
                    self.tap(t)
                }
            }
        }
    }
    /// Un pedido sobre la barra o el dock.
    fn reach_order(&mut self, h: HWND, i: usize, what: Do) {
        match what {
            Do::Focus => self.reach_at(h, i),
            Do::Press | Do::Open(_) => self.reach_press(h, i, false),
            Do::Set(_) | Do::Write(_) => {}
        }
    }
}
/// Punto del que cuelga lo que se abre: el control elegido con el teclado o el puntero.
pub fn anchor(ui: &Ui) -> POINT {
    ui.reach_point().unwrap_or_else(cursor)
}
