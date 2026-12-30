//! Lo que se pide de un widget desde su menú, desde Personalización o desde una placa.
use super::{
    live::{under, Face, Look},
    *,
};
use crate::{
    active,
    dialogs::Purpose,
    menu, menus, motion,
    panel::{section, Page, Pick, View},
    scene::Grant,
    stage::{self, Spec},
    system, Ui,
};

use windows_sys::Win32::Foundation::RECT;

impl Ui {
    pub fn desk_do(&mut self, what: Do) {
        let mut c = self.c.clone();
        match what {
            Do::Edit(id) => {
                let i = id.as_ref().and_then(|id| self.desk.index(id));
                let own = i.map(|i| self.desk.screen(i)).or(self.panel_screen);
                self.edit_desk(own.unwrap_or(self.screen.0), id.as_deref())
            }
            Do::Add(kind) => self.add_widget(kind),
            Do::Pick(id) => {
                self.panel.chosen = id;
                self.adjust(Action::Pick(Pick::Widget));
            }
            Do::Options(id) => {
                self.panel.widget = id;
                if !self.opened() || self.panel.page != Page::Settings {
                    self.open(Page::Settings)
                }
                self.panel.section = section::DESK;
                self.need_scenes();
                self.show(View::Widget)
            }
            Do::Remove(id) => {
                c.desk.retain(|s| s.id != id);
                if c.desk.len() == self.c.desk.len() {
                    return;
                }
                if self.panel.view == View::Widget {
                    self.panel.view = View::Rows
                }
                self.replace(c);
                if !self.opened() {
                    self.announce(tr!("Lo quité. Con «Deshacer» en Personalización vuelve."))
                }
            }
            Do::Set(id, v) => {
                if self.put_option(&mut c, &id, &v) {
                    self.save(c)
                }
            }
            Do::Nudge(id, delta) => {
                let (Some(s), Some(o)) = (self.panel.placed(&c), self.panel.option(&c, &id)) else {
                    return;
                };
                let now = s.value(&o).as_float().unwrap_or(o.min);
                let v = now + o.stride() * f64::from(delta);
                if self.put_option(&mut c, &id, &v.into()) {
                    self.save(c)
                }
            }
            Do::Folder(id) => self.ask_file(Purpose::WidgetFolder(self.panel.widget.clone(), id)),
            Do::AddLink(folder) => {
                self.ask_file(Purpose::WidgetLink(self.panel.widget.clone(), folder))
            }
            Do::DropLink(i) => {
                let Some(mut list) = self.links() else { return };
                if i < list.len() {
                    list.remove(i);
                    self.put_option(&mut c, "links", &Value::Array(list));
                    self.save(c)
                }
            }
            Do::Rest => self.rest_open(),
            Do::RestFolder => self.ask_file(Purpose::RestFolder),
            Do::Block(id) => {
                let list = &mut c.rest.blocks;
                match list.iter().position(|b| b == id) {
                    Some(i) => {
                        list.remove(i);
                    }
                    None => list.push(id.into()),
                }
                self.save(c)
            }
            Do::Saver => {
                self.panel.status = tr!("Preparando el protector…").into();
                self.panel();
                self.make_saver()
            }
        }
    }
    fn links(&self) -> Option<Vec<Value>> {
        let o = self.panel.option(&self.c, "links")?;
        self.panel.placed(&self.c)?.value(&o).as_array().cloned()
    }
    fn put_option(&self, c: &mut Config, id: &str, v: &Value) -> bool {
        let Some(o) = self.panel.option(c, id) else {
            return false;
        };
        let spot = c.desk.iter_mut().find(|s| s.id == self.panel.widget);
        spot.is_some_and(|s| {
            s.put(&o, v);
            true
        })
    }
    /// Lo elegido de una lista para el widget o para la vista de reposo.
    pub fn desk_picked(&mut self, pick: Pick, value: String) {
        let mut c = self.c.clone();
        match pick {
            Pick::RestScene => c.rest.scene = value,
            Pick::RestNote => c.rest.note = value,
            _ => {
                let Some(o) = self.panel.picked(&c) else {
                    return;
                };
                let v = if o.kind == "links" {
                    let mut list = self.links().unwrap_or_default();
                    list.push(value.into());
                    Value::Array(list)
                } else {
                    value.into()
                };
                self.put_option(&mut c, &o.id, &v);
            }
        }
        if c != self.c {
            self.save(c)
        }
    }
    /// Llegó la carpeta o el archivo que se pidió.
    pub fn desk_file(&mut self, purpose: Purpose, path: &Path) {
        let text = Value::String(path.to_string_lossy().into_owned());
        let mut c = self.c.clone();
        let widget = match &purpose {
            Purpose::WidgetFolder(id, _) | Purpose::WidgetLink(id, _) => Some(id.clone()),
            _ => None,
        };
        if let Some(id) = &widget {
            self.panel.widget.clone_from(id)
        }
        let mut status = "";
        match purpose {
            Purpose::WidgetFolder(_, id) => {
                self.put_option(&mut c, &id, &text);
            }
            Purpose::WidgetLink(..) => {
                let mut list = self.links().unwrap_or_default();
                if list.len() >= links::MOST {
                    status = tr!("Ese widget ya está lleno")
                } else {
                    list.push(text);
                    self.put_option(&mut c, "links", &Value::Array(list));
                }
            }
            _ => {
                c.rest.folder = path.to_string_lossy().into_owned();
                c.rest.background = "folder".into()
            }
        }
        if c != self.c {
            self.save(c)
        }
        self.open(Page::Settings);
        self.panel.section = section::DESK;
        self.show(widget.map_or(View::Rows, |_| View::Widget));
        if !status.is_empty() {
            self.panel.status = status.into();
            self.panel()
        }
    }
    /// Arrastrar un deslizador de las opciones: se ve en vivo y se guarda al soltar.
    pub fn slide_widget(&mut self, i: usize, part: f32) {
        let Some(kind) = self.panel.placed(&self.c).map(|s| s.kind.clone()) else {
            return;
        };
        if let Some(o) = options(&kind).get(i) {
            let v = o.min + (o.max - o.min) * f64::from(part);
            let mut c = self.c.clone();
            self.put_option(&mut c, &o.id, &v.into());
            self.c = c;
            self.desk_sync()
        }
    }
    /// Menú del clic derecho en un widget.
    pub fn desk_menu(&mut self, i: usize) {
        self.stop_typing(false);
        let tile = &self.desk.tiles[i];
        let spot = &tile.face.spot;
        let note = matches!(spot.kind.as_str(), "notes" | "tasks").then(|| notes::path(spot));
        let rows = menus::widget(&spot.id, note.as_deref(), &self.c);
        let (p, monitor) = (crate::cursor(), self.desk.screen(i));
        let from = menu::Origin {
            anchor: [p.x, p.y, 1, 1],
            side: menu::Side::Right,
            monitor,
            over: false,
        };
        self.open_menu("", rows, None, from)
    }
    /// Un widget dibujado sin su ventana, sobre algo de este color.
    pub fn desk_picture(&mut self, spot: &Spot, scale: f32, behind: u32) -> Canvas {
        let live = self.desk.index(&spot.id).map(|i| &self.desk.tiles[i].face);
        if let Some(face) = live.filter(|f| f.shows(spot, scale)) {
            let own = &face.canvas;
            let copy = Canvas::new(own.w, own.h);
            copy.clear();
            copy.place(own, [0, 0, own.w, own.h]);
            return copy;
        }
        let Some(mut face) = Face::new(spot.clone(), scale) else {
            return Canvas::new(1, 1);
        };
        let look = Look {
            c: &self.c,
            t: &self.t,
            now: system::now(),
            song: self.media.select(&self.c),
            load: self.desk.loads(),
            charge: load::charge(),
            calm: false,
            typing: false,
            live: false,
            behind,
            dock: 0,
            out: &self.desk.out,
        };
        face.draw(&look, &mut self.cache);
        face.canvas
    }
    /// El mismo dibujo con datos prestados, para una captura: sin las fotos ni el estado de nadie.
    #[cfg(debug_assertions)]
    pub fn desk_sample(&self, spot: &Spot, scale: f32) -> Canvas {
        let Some(mut face) = Face::new(spot.clone(), scale) else {
            return Canvas::new(1, 1);
        };
        face.portrait(&self.c, &self.t, &self.desk.out, true);
        face.canvas
    }
    /// La escena de un recuadro: con su propia carpeta de navegador, justo debajo de su widget.
    pub fn box_scene(
        &mut self,
        key: &str,
        id: &str,
        [x, y, w, h]: [i32; 4],
        scale: f32,
    ) -> Option<(Spec, Vec<String>, impl Fn(Grant) -> bool)> {
        self.need_scenes();
        let under = self.desk.tiles[self.desk.index(key)?].hwnd as isize;
        let k = self.panel.back.scenes.iter().find(|k| k.scene.id == id)?;
        let spec = Spec {
            id: k.scene.id.clone(),
            name: k.scene.name.clone(),
            dir: k.dir.clone(),
            place: "under",
            under,
            folder: format!("caja-{key}"),
            zones: vec![([x, y, w, h], scale)],
            clicks: false,
            rhythm: self.c.scenes.spectrum && k.scene.may(Grant::Spectrum),
            quiet: !motion::allowed(&self.c),
            english: !crate::lang::spanish(),
            develop: false,
        };
        let given: Vec<_> = [Grant::Media, Grant::System]
            .into_iter()
            .filter(|g| k.scene.may(*g))
            .collect();
        let options = stage::options(&self.c.scenes, &k.scene);
        Some((spec, options, move |g| given.contains(&g)))
    }
    /// El modo edición muestra los de su pantalla: los de verdad se van mientras tanto.
    pub fn desk_cover(&mut self) {
        let Some(on) = self.desk.edit.as_ref().map(|e| e.monitor) else {
            return;
        };
        for i in 0..self.desk.tiles.len() {
            if self.desk.screen(i) == on {
                self.desk.tiles[i].cover()
            }
        }
        self.desk_stages()
    }
    /// Dos veces por segundo, o al cambiar de ventana.
    pub fn desk_fast(&mut self) {
        self.desk_order();
        let (front, menu) = (active(), self.menu.hwnd as isize);
        let Some(e) = &mut self.desk.edit else { return };
        // Irse a otra ventana termina de editar, como tocar afuera de un menú.
        if front == e.hwnd as isize {
            e.seen = true
        } else if e.seen && front != 0 && front != menu {
            self.close_desk_edit(true)
        }
    }
    /// Los widgets de fábrica sobre un paisaje inventado, y el modo edición.
    pub fn preview_desk(&mut self) {
        let own = self.c.clone();
        let photo = ([640, 360], crate::draw::sample_photo([640, 360]));
        let song = Value::String("aurora".into());
        let apps = [
            r"C:\Windows\explorer.exe",
            r"C:\Windows\regedit.exe",
            r"C:\Windows",
        ];
        let apps = Value::Array(apps.map(Value::from).to_vec());
        self.desk.pretend();
        // Solo en una carpeta de prueba: lo escrito por la persona no se toca.
        if crate::paths::isolated() {
            let write = |id: &str, text: &str| {
                let _ = std::fs::create_dir_all(notes::folder());
                let _ = std::fs::write(notes::folder().join(format!("{id}.txt")), text);
            };
            write("notes", tr!("Ideas para el fin de semana\n\nProbar la escena nueva y ordenar las fotos del viaje."));
            write("tasks", tr!("- [x] Llamar al taller\n- [ ] Comprar pan y café\n- [ ] Pagar la luz\n- [ ] Regar las plantas\n"))
        }
        for (name, size, back) in [
            ("chicos", "small", "glass"),
            ("medianos", "medium", "glass"),
            ("grandes", "large", "solid"),
            ("texto", "medium", "text"),
        ] {
            let sheet = Canvas::new(1640, 1900);
            let all = RECT {
                left: 0,
                top: 0,
                right: sheet.w,
                bottom: sheet.h,
            };
            sheet.photo(&photo.1, photo.0, [0, 0, sheet.w, sheet.h], 0);
            let [mut x, mut y, mut tall] = [20, 20, 0];
            for kind in &KINDS {
                let mut spot = Spot {
                    size: size.into(),
                    ..sample(kind.id)
                };
                let own = [
                    ("back", back.into()),
                    ("scene", song.clone()),
                    ("links", apps.clone()),
                ];
                for (id, v) in own {
                    if let Some(o) = options(kind.id).into_iter().find(|o| o.id == id) {
                        spot.put(&o, &v)
                    }
                }
                let [w, h] = grid::Grid::size(spot.cells());
                if x + w > sheet.w - 20 {
                    (x, y, tall) = (20, y + tall + 16, 0)
                }
                let picture = self.desk_picture(&spot, 1., under(&photo, [x, y, w, h], all));
                sheet.place(&picture, [x, y, picture.w, picture.h]);
                x += picture.w + 16;
                tall = tall.max(picture.h)
            }
            sheet.save(&format!("widgets-{name}.preview.png"))
        }
        let place = [("clock", [0, 0], "large"), ("calendar", [0, 2], "medium")];
        let more = [("music", [4, 0], "large"), ("system", [2, 2], "medium")];
        self.c.desk = place
            .into_iter()
            .chain(more)
            .map(|(kind, cell, size)| Spot {
                cell,
                size: size.into(),
                ..sample(kind)
            })
            .collect();
        self.begin_desk_edit(self.screen.0, Some("calendar"));
        if let Some(e) = self.desk.edit.take() {
            let sheet = Canvas::new(e.canvas.w, e.canvas.h);
            let all = [0, 0, sheet.w, sheet.h];
            sheet.photo(&photo.1, photo.0, all, 0);
            sheet.place(&e.canvas, all);
            sheet.save("widgets-editar.preview.png")
        }
        // Sus filas en Personalización: la sección y las opciones de cada uno.
        self.panel.open(Page::Settings);
        self.fill_settings();
        self.panel.section = section::DESK;
        self.c.desk = KINDS.iter().map(|k| sample(k.id)).collect();
        for (i, (view, widget)) in [
            (View::Rows, ""),
            (View::Widget, "clock"),
            (View::Widget, "count"),
            (View::Widget, "links"),
            (View::Pick(Pick::Widget), "clock"),
            (View::Widget, "calendar"),
        ]
        .into_iter()
        .enumerate()
        {
            (self.panel.view, self.panel.widget) = (view, widget.into());
            self.panel.scroll = 0;
            self.card_layout();
            self.panel();
            assert_eq!(self.panel.labels.len(), self.panel.hits.len());
            self.card.save(&format!("escritorio-{i}.preview.png"));
            if i == 0 {
                self.panel.scroll_by(4000);
                self.panel();
                self.card.save("escritorio-fin.preview.png")
            }
        }
        self.panel.view = View::Rows;
        self.c = own
    }
    /// La configuración cambió, por la persona, por deshacer o por fuera.
    pub fn desk_changed(&mut self, before: &Config) {
        if (&before.desk, before.show_desk) != (&self.c.desk, self.c.show_desk) {
            self.desk_sync()
        } else {
            self.desk_repaint();
            if before.scenes != self.c.scenes {
                self.desk_stages()
            }
        }
    }
    /// Una pantalla se fue, volvió, cambió de tamaño o el dock le sacó lugar.
    pub fn desk_moved(&mut self) {
        let grids = self.desk_screens().1;
        if self.desk.grids == grids {
            return;
        }
        // Lo que se editaba era otra grilla.
        self.close_desk_edit(false);
        self.desk_sync()
    }
}
