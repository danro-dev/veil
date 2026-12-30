//! La isla para quien usa un lector de pantalla.
use super::{paint::Face, window::View};
use crate::{
    reader::loose,
    uia::{self, Do, Kind, Node, Order, State, Surface},
    Ui,
};
use windows_sys::Win32::Foundation::HWND;

const TEXT: usize = 1 << 19;

fn surface(v: &View) -> Surface {
    let mut s = Surface::new(tr!("Isla"));
    let layer = v.layer();
    let nodes = layer.out.hits.iter().enumerate().map(|(i, h)| {
        let mut n = Node::new(h.kind, h.name.clone(), h.area, i);
        n.state = h.state.clone();
        n.focus = v.focus == Some(i);
        n
    });
    let nodes: Vec<Node> = nodes.collect();
    // Un control que ocupa todo no es dueño de los textos que tiene encima.
    let whole = |n: &Node| n.area[2] >= layer.size[0] - 2 && n.area[3] >= layer.size[1] - 2;
    let small: Vec<Node> = nodes.iter().filter(|n| !whole(n)).cloned().collect();
    let texts = match v.face {
        Face::Open(_) => loose(layer.canvas.words(), &small),
        _ => vec![],
    };
    for mut n in nodes {
        let what = uia::mark(&layer.out.hits[n.source].what);
        n.area = v.on_screen(n.area);
        s.add(what, n)
    }
    for (_, area, text) in texts {
        let n = Node::new(Kind::Text, text, v.on_screen(area), TEXT);
        s.add(("texto", area[0], area[1]), n)
    }
    s
}
impl Ui {
    pub fn island_surface(&self) -> Option<(HWND, Surface)> {
        let v = self.island.view.as_ref()?;
        Some((v.hwnd, surface(v)))
    }
    pub fn island_order(&mut self, order: Order) {
        let Some((_, s)) = self.island_surface() else {
            return;
        };
        let Some(n) = s.find(order.id).filter(|n| n.source < TEXT) else {
            return;
        };
        match order.what {
            Do::Focus => self.island_focus(Some(n.source)),
            Do::Write(text) => self.island_text(&text),
            Do::Set(to) => {
                if let State::Range(_) = n.state {
                    self.island_seek_to(to)
                }
            }
            Do::Press | Do::Open(_) => self.island_hit(n.source),
        }
    }
}
