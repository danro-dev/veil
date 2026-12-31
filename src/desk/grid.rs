//! La grilla del escritorio, en celdas y no en píxeles: sobrevive a otra resolución y a otra escala.
use windows_sys::Win32::Foundation::RECT;

/// Lado de una celda y separación, en unidades.
pub const CELL: i32 = 88;
pub const GAP: i32 = 12;
const STEP: i32 = CELL + GAP;
/// Aire contra los bordes de la pantalla.
const EDGE: i32 = 16;

/// Celdas de una pantalla. El origen está en píxeles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub columns: i32,
    pub rows: i32,
    pub scale: f32,
    /// Columnas a la izquierda del medio de la pantalla.
    left: i32,
    origin: [i32; 2],
}
impl Grid {
    /// `top` son los píxeles que ocupa la barra por dentro del área útil y `axis`, el medio de la
    /// pantalla: ahí va siempre una división, para que algo de dos celdas quede centrado como la
    /// isla. Un dock al costado le saca columnas a ese lado y no corre el medio.
    pub fn new(work: RECT, top: i32, scale: f32, axis: i32) -> Self {
        let units = |px: i32| (px as f32 / scale) as i32;
        let axis = axis.clamp(work.left, work.right.max(work.left));
        let half = |px: i32| ((units(px) - EDGE + GAP / 2) / STEP).max(0);
        let (left, right) = (half(axis - work.left), half(work.right - axis));
        let edge = (EDGE as f32 * scale).round() as i32;
        let start = match left + right {
            0 => work.left + edge,
            _ => axis - ((left * STEP - GAP / 2) as f32 * scale).round() as i32,
        };
        Self {
            columns: (left + right).max(1),
            rows: ((units(work.bottom - work.top - top) - 2 * EDGE + GAP) / STEP).max(1),
            scale,
            left,
            origin: [start, work.top + top + edge],
        }
    }
    /// Si algo de este tamaño queda, en esta celda, en el medio exacto de la pantalla.
    pub fn centered(&self, [x, _]: [i32; 2], [w, _]: [i32; 2]) -> bool {
        self.left > 0 && 2 * x + w == 2 * self.left
    }
    fn px(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }
    /// Unidades que mide un widget de estas celdas.
    pub fn size([w, h]: [i32; 2]) -> [i32; 2] {
        [w * STEP - GAP, h * STEP - GAP]
    }
    /// Rectángulo en pantalla.
    pub fn area(&self, [x, y]: [i32; 2], size: [i32; 2]) -> [i32; 4] {
        let [w, h] = Self::size(size);
        [
            self.origin[0] + self.px(x * STEP),
            self.origin[1] + self.px(y * STEP),
            self.px(w),
            self.px(h),
        ]
    }
    /// Celda más cercana para la esquina de algo que se lleva en la mano, sin salirse.
    pub fn near(&self, [x, y]: [i32; 2], size: [i32; 2]) -> [i32; 2] {
        let step = STEP as f32 * self.scale;
        let cell = |v: i32, from: i32| ((v - from) as f32 / step).round() as i32;
        self.hold([cell(x, self.origin[0]), cell(y, self.origin[1])], size)
    }
    pub fn hold(&self, [x, y]: [i32; 2], [w, h]: [i32; 2]) -> [i32; 2] {
        [
            x.clamp(0, (self.columns - w).max(0)),
            y.clamp(0, (self.rows - h).max(0)),
        ]
    }
    fn holds(&self, [x, y]: [i32; 2], [w, h]: [i32; 2]) -> bool {
        x >= 0 && y >= 0 && x + w <= self.columns && y + h <= self.rows
    }
    /// Hueco libre más cercano a una celda.
    pub fn free(&self, want: [i32; 2], size: [i32; 2], used: &[Block]) -> Option<[i32; 2]> {
        let want = self.hold(want, size);
        let far = |c: &[i32; 2]| {
            let [dx, dy] = [c[0] - want[0], c[1] - want[1]];
            (dx * dx + dy * dy, c[1], c[0])
        };
        (0..self.rows)
            .flat_map(|y| (0..self.columns).map(move |x| [x, y]))
            .filter(|c| self.holds(*c, size) && !used.iter().any(|u| hit(*u, (*c, size))))
            .min_by_key(far)
    }
}
/// Celda y tamaño.
pub type Block = ([i32; 2], [i32; 2]);
pub fn hit((a, sa): Block, (b, sb): Block) -> bool {
    (0..2).all(|i| a[i] < b[i] + sb[i] && b[i] < a[i] + sa[i])
}
/// Pone uno en una celda y corre un lugar a la izquierda a los que pisa. Falso si no hay lugar.
fn squeeze(out: &mut [Option<[i32; 2]>], wanted: &[Block], i: usize, at: [i32; 2]) -> bool {
    if at[0] < 0 {
        return false;
    }
    out[i] = Some(at);
    (0..wanted.len()).all(|j| match out[j] {
        Some(c) if j != i && hit((c, wanted[j].1), (at, wanted[i].1)) => {
            squeeze(out, wanted, j, [c[0] - 1, c[1]])
        }
        _ => true,
    })
}
/// Dónde va cada uno. El que entra en su celda se queda ahí; los demás, al hueco más cercano.
/// Lo pedido no se toca: con más lugar, cada uno vuelve solo.
pub fn settle(grid: &Grid, wanted: &[Block]) -> Vec<Option<[i32; 2]>> {
    let mut out = vec![None; wanted.len()];
    let taken = |out: &[Option<[i32; 2]>]| -> Vec<Block> {
        let all = out.iter().zip(wanted);
        all.filter_map(|(c, w)| Some(((*c)?, w.1))).collect()
    };
    for (i, &(cell, size)) in wanted.iter().enumerate() {
        if grid.holds(cell, size) && !taken(&out).iter().any(|u| hit(*u, (cell, size))) {
            out[i] = Some(cell)
        }
    }
    // Al que solo le falta la última columna estaba contra el borde: sigue contra el borde.
    for (i, &([x, y], size)) in wanted.iter().enumerate() {
        let at = [x - 1, y];
        if out[i].is_some() || x + size[0] != grid.columns + 1 || !grid.holds(at, size) {
            continue;
        }
        let mut next = out.clone();
        let fits = squeeze(&mut next, wanted, i, at) && {
            let all = taken(&next);
            (1..all.len()).all(|n| !all[..n].iter().any(|u| hit(*u, all[n])))
        };
        if fits {
            out = next
        }
    }
    for (i, &(cell, size)) in wanted.iter().enumerate() {
        if out[i].is_none() {
            out[i] = grid.free(cell, size, &taken(&out))
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn screen(w: i32, h: i32, scale: f32) -> Grid {
        let work = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        Grid::new(work, 0, scale, w / 2)
    }
    #[test]
    fn cells_do_not_touch() {
        for (w, h, scale) in [(1920, 1040, 1.), (1366, 728, 1.25), (3840, 2080, 1.5)] {
            let g = screen(w, h, scale);
            let [_, _, right, _] = g.area([0, 0], [1, 1]);
            let [next, ..] = g.area([1, 0], [1, 1]);
            assert!(next - g.origin[0] > right, "{scale}");
            let [x, y, cw, ch] = g.area([g.columns - 1, g.rows - 1], [1, 1]);
            assert!(x + cw <= w && y + ch <= h, "{scale}");
            // Dos celdas juntas miden lo mismo que una de dos, con un píxel de redondeo.
            let [_, _, two, _] = g.area([0, 0], [2, 1]);
            assert!((next + right - g.origin[0] - two).abs() <= 1, "{scale}");
        }
        // Una pantalla mínima tiene al menos una celda.
        assert_eq!(
            (screen(60, 60, 1.).columns, screen(60, 60, 1.).rows),
            (1, 1)
        );
    }
    #[test]
    fn the_middle_is_between_two_cells() {
        // Un widget de ancho par queda centrado al píxel en cualquier pantalla.
        for (w, scale) in [
            (1920, 1.),
            (1920, 1.25),
            (1920, 1.5),
            (1366, 1.),
            (2560, 1.),
            (3440, 1.25),
            (3840, 1.75),
        ] {
            let g = screen(w, 1040, scale);
            assert_eq!(g.columns % 2, 0, "{w} {scale}");
            for wide in [2, 4] {
                let [x, _, own, _] = g.area([g.columns / 2 - wide / 2, 0], [wide, 2]);
                assert!((2 * x + own - w).abs() <= 2, "{w} {scale} {wide}");
                assert!(g.centered([g.columns / 2 - wide / 2, 0], [wide, 2]));
                assert!(!g.centered([g.columns / 2, 0], [wide, 2]));
            }
            // El aire de los costados es el mismo.
            let [first, ..] = g.area([0, 0], [1, 1]);
            let [last, _, own, _] = g.area([g.columns - 1, 0], [1, 1]);
            assert!((first - (w - last - own)).abs() <= 2, "{w} {scale}");
            assert!(first >= (EDGE as f32 * scale) as i32 - 1);
        }
    }
    #[test]
    fn a_side_dock_keeps_the_middle() {
        let work = RECT {
            left: 90,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let g = Grid::new(work, 0, 1., 960);
        assert_eq!(g.columns, 17);
        let [x, _, w, _] = g.area([7, 0], [2, 2]);
        assert_eq!(2 * x + w, 1920);
        assert!(g.centered([7, 0], [2, 2]));
        let [first, ..] = g.area([0, 0], [1, 1]);
        assert!(first >= 90 + EDGE);
    }
    #[test]
    fn the_right_edge_stays_at_the_edge() {
        // Antes entraban 19 columnas y ahora 18: lo que estaba contra el borde sigue ahí, corre a
        // sus vecinos y no toca lo demás.
        let g = screen(1920, 1040, 1.);
        let was = [
            ([17, 0], [2, 2]),
            ([15, 0], [2, 2]),
            ([13, 1], [2, 1]),
            ([17, 2], [2, 1]),
            ([0, 0], [4, 2]),
            ([9, 0], [2, 2]),
        ];
        let at = settle(&g, &was);
        assert_eq!(at[0], Some([16, 0]));
        assert_eq!(at[1], Some([14, 0]));
        assert_eq!(at[2], Some([12, 1]));
        assert_eq!(at[3], Some([16, 2]));
        assert_eq!((at[4], at[5]), (Some([0, 0]), Some([9, 0])));
        // Una fila llena de punta a punta no tiene de dónde sacar lugar: nadie se encima.
        let full: Vec<Block> = (0..19).map(|x| ([x, 0], [1, 1])).collect();
        let at = settle(&g, &full);
        assert_eq!(at[18], Some([17, 1]));
        assert_eq!(
            at[..18],
            full[..18].iter().map(|b| Some(b.0)).collect::<Vec<_>>()
        );
    }
    #[test]
    fn collisions_move_the_last_one() {
        let g = screen(1920, 1040, 1.);
        let same = [([2, 2], [2, 2]), ([3, 3], [2, 2]), ([8, 2], [4, 2])];
        let at = settle(&g, &same);
        assert_eq!((at[0], at[2]), (Some([2, 2]), Some([8, 2])));
        let moved = at[1].unwrap();
        assert!(moved != [3, 3] && !hit((moved, [2, 2]), ([2, 2], [2, 2])));
        // El primero de la lista no manda sobre uno que ya está en su lugar.
        let out = [([90, 0], [2, 2]), ([16, 0], [2, 2])];
        let at = settle(&g, &out);
        assert_eq!(at[1], Some([16, 0]));
        assert!(at[0].is_some_and(|c| !hit((c, [2, 2]), ([16, 0], [2, 2]))));
    }
    #[test]
    fn smaller_screen_and_back() {
        let wanted = [([0, 0], [4, 2]), ([16, 8], [2, 2]), ([14, 0], [2, 1])];
        let big = screen(1920, 1040, 1.);
        let home = settle(&big, &wanted);
        let expected: Vec<_> = wanted.iter().map(|w| Some(w.0)).collect();
        assert_eq!(home, expected);
        let small = screen(1024, 700, 1.);
        let tight = settle(&small, &wanted);
        for (i, c) in tight.iter().enumerate() {
            let c = c.unwrap();
            assert!(small.holds(c, wanted[i].1), "{i}: {c:?}");
            for (j, d) in tight.iter().enumerate().filter(|(j, _)| *j != i) {
                assert!(!hit((c, wanted[i].1), (d.unwrap(), wanted[j].1)));
            }
        }
        assert_eq!(settle(&big, &wanted), home);
    }
    #[test]
    fn no_room_left() {
        let g = screen(220, 220, 1.);
        assert_eq!((g.columns, g.rows), (2, 2));
        let at = settle(&g, &[([0, 0], [2, 1]), ([0, 0], [2, 1]), ([0, 0], [1, 1])]);
        assert_eq!(at, [Some([0, 0]), Some([0, 1]), None]);
        assert_eq!(settle(&g, &[([0, 0], [4, 2])]), [None]);
        assert_eq!(g.near([400, -50], [1, 1]), [1, 0]);
    }
}
