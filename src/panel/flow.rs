use super::*;
pub(super) struct Flow {
    x: i32,
    y: i32,
    w: i32,
    gap: i32,
}
impl Flow {
    pub(super) fn new(x: i32, y: i32, w: i32, gap: i32) -> Self {
        Self { x, y, w, gap }
    }
    pub(super) fn row(&mut self, h: i32) -> Area {
        let row = [self.x, self.y, self.w, h];
        self.y += h + self.gap;
        row
    }
    pub(super) fn split(&mut self, h: i32, parts: &[f32]) -> Vec<Area> {
        let [x, y, w, _] = self.row(h);
        let space = w - self.gap * (parts.len() as i32 - 1);
        let total = parts.iter().sum::<f32>();
        let mut used = 0.;
        let mut prev = 0;
        parts
            .iter()
            .enumerate()
            .map(|(i, v)| {
                used += v;
                let edge = (space as f32 * used / total).round() as i32;
                let rect = [x + prev + i as i32 * self.gap, y, edge - prev, h];
                prev = edge;
                rect
            })
            .collect()
    }
    pub(super) fn grid(&mut self, cols: usize, h: i32, n: usize) -> Vec<Area> {
        let weights = vec![1.; cols];
        (0..n.div_ceil(cols))
            .flat_map(|_| self.split(h, &weights))
            .take(n)
            .collect()
    }
}
impl Panel {
    pub fn scroll_by(&mut self, v: i32) {
        self.scroll = (self.scroll + v).clamp(0, (self.total - self.height).max(0));
        self.scrolled = Some(std::time::Instant::now());
    }
    pub fn reveal(&mut self) {
        if let Some(index) = self.keyboard.filter(|i| self.list.contains(i)) {
            if let Some(([_, y, _, h], _)) = self.hits.get(index) {
                let delta = if *y < self.top {
                    *y - self.top
                } else {
                    (*y + *h - self.top - self.height).max(0)
                };
                if delta != 0 {
                    self.scroll_by(delta)
                }
            }
        }
    }
    pub fn fading(&mut self) -> bool {
        let old = |t: std::time::Instant, ms| t.elapsed().as_millis() > ms;
        let mark = self.mark.take_if(|m| old(m.1, 1000)).is_some();
        let notice = self.notice.take_if(|t| old(*t, 6000)).is_some();
        if mark || notice {
            return true;
        }
        if self.scrolled.is_some_and(|t| t.elapsed().as_millis() > 900) {
            self.scrolled = None;
            true
        } else {
            false
        }
    }
}
impl Painter<'_> {
    pub(super) fn begin_list(&mut self, top: i32, height: i32, total: i32) {
        self.p.top = top;
        self.p.height = height;
        self.p.total = total.max(0);
        self.p.scroll = self.p.scroll.min((total - height).max(0));
        self.p.list.start = self.p.hits.len();
        self.b.clip([0, top, self.b_w(), height]);
    }
    pub(super) fn end_list(&mut self) {
        self.p.list.end = self.p.hits.len();
        self.b.unclip();
        if self.p.total > self.p.height && (self.p.scrolled.is_some() || self.p.over_list) {
            let h = (self.p.height * self.p.height / self.p.total).max(14);
            let y =
                self.p.top + (self.p.height - h) * self.p.scroll / (self.p.total - self.p.height);
            self.b.rect(self.b_w() - 10, y, 4, h, 2, self.t.muted)
        }
    }
}
#[test]
fn flow_bounds() {
    let mut flow = Flow::new(12, 16, 323, 5);
    let cells = flow.grid(3, 26, 7);
    assert_eq!(cells.len(), 7);
    assert_eq!(cells[2][0] + cells[2][2], 335);
    assert_eq!(cells[6][1], 78);
}
