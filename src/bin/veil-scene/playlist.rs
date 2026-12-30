//! Qué video sigue y cuáles se saltan. Sin decodificador ni ventanas: se prueba con nombres.
use std::collections::HashMap;

/// Por qué un archivo no se puede ver.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// Ya no está donde estaba.
    Gone,
    /// Windows no deja leerlo.
    Locked,
    /// A Windows le falta el códec.
    Codec,
    /// Tiene sonido y nada que mostrar.
    Blind,
    /// Está cortado, o no es un video.
    Broken,
}
impl Fault {
    /// Cómo se lo cuenta a `veil.exe`, que lo dice en el idioma de la persona.
    pub fn code(self) -> &'static str {
        match self {
            Self::Gone => "falta",
            Self::Locked => "permiso",
            Self::Codec => "codec",
            Self::Blind => "mudo",
            Self::Broken => "roto",
        }
    }
    /// Desde el código de error de Windows.
    pub fn from(code: u32) -> Self {
        match code {
            // Archivo, ruta o unidad que ya no están.
            0x8007_0002 | 0x8007_0003 | 0x8007_000f | 0x8007_0015 | 0x8007_0035 => Self::Gone,
            0x8007_0005 | 0x8007_0020 => Self::Locked,
            // Sin decodificador para ese formato, o formato desconocido.
            0xc00d_5212 | 0xc00d_36b4 | 0xc00d_36be | 0xc00d_36d5 | 0xc00d_5213 => Self::Codec,
            _ => Self::Broken,
        }
    }
    /// Puede volver sin que la persona haga nada: una unidad que se conecta.
    fn passing(self) -> bool {
        matches!(self, Self::Gone | Self::Locked)
    }
}

/// La tanda de videos y por cuál va.
#[derive(Default)]
pub struct Playlist {
    files: Vec<String>,
    order: Vec<usize>,
    at: usize,
    shuffled: bool,
    seed: u64,
    bad: HashMap<String, Fault>,
    /// Fallos seguidos, para no dar vueltas para siempre en una unidad desconectada.
    misses: usize,
}
impl Playlist {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }
    /// Cambia la tanda. `keep` es lo que ya se ve, o donde había quedado: si sigue estando, sigue
    /// siendo el actual. Devuelve si lo es.
    pub fn set(&mut self, files: Vec<String>, shuffled: bool, keep: Option<&str>) -> bool {
        if files != self.files {
            self.bad.clear();
        }
        self.files = files;
        self.shuffled = shuffled;
        self.misses = 0;
        self.deal();
        let at = |p: &Self, file: &str| p.order.iter().position(|i| same(&p.files[*i], file));
        let kept = keep.and_then(|file| at(self, file));
        if let (true, Some(i)) = (shuffled, kept) {
            // Al azar, lo que ya se ve pasa a ser el primero de la vuelta.
            self.order.swap(0, i);
            self.at = 0;
        } else {
            self.at = kept.unwrap_or(0);
        }
        kept.is_some()
    }
    pub fn len(&self) -> usize {
        self.files.len()
    }
    pub fn now(&self) -> Option<&str> {
        self.order.get(self.at).map(|i| self.files[*i].as_str())
    }
    /// Lugar del actual en la carpeta, para decir «3 de 25».
    pub fn place(&self) -> usize {
        self.order.get(self.at).copied().unwrap_or(0)
    }
    fn good(&self, i: usize) -> bool {
        !self.bad.contains_key(&key(&self.files[i]))
    }
    /// El actual es el único que se puede ver: se repite.
    pub fn alone(&self) -> bool {
        let now = self.order.get(self.at);
        !self.order.iter().any(|i| Some(i) != now && self.good(*i))
    }
    /// Pasa al siguiente que se pueda ver. Al terminar la vuelta empieza otra.
    pub fn follow(&mut self) -> Option<&str> {
        let n = self.order.len();
        if self.misses >= n {
            return None;
        }
        for _ in 0..n {
            if self.at + 1 >= n {
                self.round()
            } else {
                self.at += 1
            }
            if self.good(self.order[self.at]) {
                return self.now();
            }
        }
        None
    }
    /// El siguiente empieza otra vuelta: buen momento para ver si la carpeta cambió.
    pub fn ending(&self) -> bool {
        self.at + 1 >= self.order.len()
    }
    pub fn differs(&self, files: &[String], shuffled: bool) -> bool {
        self.files != files || self.shuffled != shuffled
    }
    /// Otra vuelta: se vuelve a mezclar, sin empezar por el que recién terminó.
    fn round(&mut self) {
        let last = self.order.get(self.at).copied();
        self.bad.retain(|_, f| !f.passing());
        self.deal();
        if self.order.len() > 1 && self.order.first().copied() == last {
            let end = self.order.len() - 1;
            self.order.swap(0, end)
        }
        self.at = 0
    }
    fn deal(&mut self) {
        self.order = (0..self.files.len()).collect();
        self.at = 0;
        if !self.shuffled {
            return;
        }
        for i in (1..self.order.len()).rev() {
            self.seed = self
                .seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.order.swap(i, (self.seed >> 33) as usize % (i + 1))
        }
    }
    /// Este no se pudo ver: no se lo vuelve a abrir.
    pub fn fail(&mut self, file: &str, why: Fault) {
        self.bad.insert(key(file), why);
        self.misses += 1
    }
    /// Este se ve bien.
    pub fn good_one(&mut self, file: &str) {
        self.bad.remove(&key(file));
        self.misses = 0
    }
}
fn key(file: &str) -> String {
    file.to_lowercase()
}
pub fn same(a: &str, b: &str) -> bool {
    a == b || key(a) == key(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    fn names(n: usize) -> Vec<String> {
        (0..n).map(|i| format!(r"C:\v\{i}.mp4")).collect()
    }
    #[test]
    fn in_order_and_around() {
        let mut p = Playlist::new(7);
        assert!(!p.set(names(3), false, None));
        assert_eq!(p.now(), Some(r"C:\v\0.mp4"));
        let round: Vec<_> = (0..4).map(|_| p.follow().unwrap().to_owned()).collect();
        assert_eq!(
            round,
            [r"C:\v\1.mp4", r"C:\v\2.mp4", r"C:\v\0.mp4", r"C:\v\1.mp4"]
        );
        // Al volver sigue por donde había quedado, aunque la ruta cambie de mayúsculas.
        assert!(p.set(names(3), false, Some(r"c:\V\2.MP4")));
        assert_eq!((p.now(), p.place()), (Some(r"C:\v\2.mp4"), 2));
        // Si ese ya no está, empieza por el primero.
        assert!(!p.set(names(2), false, Some(r"C:\v\2.mp4")));
        assert_eq!(p.now(), Some(r"C:\v\0.mp4"));
    }
    #[test]
    fn shuffled_shows_every_one_before_repeating() {
        for seed in 0..40 {
            let mut p = Playlist::new(seed);
            assert!(p.set(names(9), true, Some(r"C:\v\4.mp4")));
            assert_eq!(p.place(), 4, "lo que ya se veía sigue");
            let mut last = p.now().unwrap().to_owned();
            let mut seen = HashSet::from([last.clone()]);
            for turn in 1..36 {
                if turn % 9 == 0 {
                    assert_eq!(seen.len(), 9);
                    seen.clear()
                }
                let next = p.follow().unwrap().to_owned();
                assert_ne!(next, last, "nunca dos veces seguidas");
                seen.insert(next.clone());
                last = next
            }
        }
    }
    #[test]
    fn broken_ones_are_skipped() {
        let mut p = Playlist::new(1);
        p.set(names(4), false, None);
        let skip = |p: &mut Playlist, why| {
            let file = p.now().unwrap().to_owned();
            p.fail(&file, why);
            p.follow().map(str::to_owned)
        };
        assert_eq!(skip(&mut p, Fault::Broken).as_deref(), Some(r"C:\v\1.mp4"));
        assert_eq!(skip(&mut p, Fault::Codec).as_deref(), Some(r"C:\v\2.mp4"));
        p.good_one(r"C:\v\2.mp4");
        assert!(!p.alone());
        assert_eq!(p.follow(), Some(r"C:\v\3.mp4"));
        // La vuelta siguiente no pasa por los que ya fallaron.
        assert_eq!(p.follow(), Some(r"C:\v\2.mp4"));
        assert_eq!(p.follow(), Some(r"C:\v\3.mp4"));
        assert_eq!(skip(&mut p, Fault::Blind).as_deref(), Some(r"C:\v\2.mp4"));
        assert!(p.alone(), "queda uno solo: se repite");
        assert_eq!(p.follow(), Some(r"C:\v\2.mp4"));
    }
    #[test]
    fn a_missing_drive_does_not_spin() {
        let mut p = Playlist::new(1);
        p.set(names(3), false, None);
        let mut tries = 0;
        while let Some(file) = p.now().map(str::to_owned) {
            tries += 1;
            assert!(tries <= 3);
            p.fail(&file, Fault::Gone);
            if p.follow().is_none() {
                break;
            }
        }
        assert_eq!(tries, 3);
        // Una unidad que vuelve se vuelve a intentar en la vuelta siguiente.
        p.set(names(2), false, None);
        p.fail(r"C:\v\0.mp4", Fault::Gone);
        assert_eq!(p.follow(), Some(r"C:\v\1.mp4"));
        p.good_one(r"C:\v\1.mp4");
        assert_eq!(p.follow(), Some(r"C:\v\0.mp4"));
        let mut none = Playlist::new(1);
        none.set(vec![], true, None);
        assert_eq!((none.now(), none.len()), (None, 0));
        assert_eq!(none.follow(), None);
        let mut one = Playlist::new(1);
        one.set(names(1), true, None);
        assert!(one.alone() && one.follow() == Some(r"C:\v\0.mp4"));
    }
    #[test]
    fn what_windows_says() {
        for (code, fault) in [
            (0x8007_0002, Fault::Gone),
            (0x8007_0005, Fault::Locked),
            (0xc00d_5212, Fault::Codec),
            (0xc00d_36c4, Fault::Broken),
            (0x8000_4005, Fault::Broken),
        ] {
            assert_eq!(Fault::from(code), fault, "{code:x}");
        }
    }
}
