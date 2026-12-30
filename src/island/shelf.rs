//! El estante: archivos que se dejan a mano un rato. Se guarda dónde están, no una copia, y nada de
//! eso queda en el disco.
use super::{drop, Tab};
use crate::{files, shell, Ui};
use std::path::Path;

const MOST: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Open(usize),
    Copy(usize),
    /// En su carpeta.
    Show(usize),
    Drop(usize),
    Clear,
}
#[derive(Default)]
pub struct Shelf {
    /// La ruta y si el archivo sigue ahí.
    files: Vec<(String, bool)>,
}
/// Preguntar por un archivo de la red puede tardar segundos: esos se dan por presentes.
fn present(path: &str) -> bool {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    const REMOTE: u32 = 4;
    let Some(root) = path.get(..3).filter(|r| r.ends_with(":\\")) else {
        return true;
    };
    let kind = unsafe { GetDriveTypeW(crate::wide(root).as_ptr()) };
    kind == REMOTE || Path::new(path).exists()
}
impl Shelf {
    pub fn files(&self) -> &[(String, bool)] {
        &self.files
    }
    /// Los nuevos van adelante. Uno que ya estaba vuelve al principio.
    pub fn add(&mut self, new: Vec<String>) {
        for path in new.into_iter().rev() {
            self.files.retain(|f| !f.0.eq_ignore_ascii_case(&path));
            self.files.insert(0, (path, true))
        }
        self.files.truncate(MOST)
    }
    pub fn look(&mut self) {
        for f in &mut self.files {
            f.1 = present(&f.0)
        }
    }
}
impl Ui {
    pub fn shelf_do(&mut self, what: Do) {
        let at = |i: usize| self.island.shelf.files.get(i).cloned();
        match what {
            Do::Open(i) => {
                if let Some((path, true)) = at(i) {
                    self.island_close();
                    return shell::launch(&path);
                }
            }
            Do::Show(i) => {
                if let Some((path, true)) = at(i) {
                    self.island_close();
                    return files::reveal(&path);
                }
            }
            Do::Copy(i) => {
                if let Some((path, true)) = at(i) {
                    let text = match drop::copy(&path) {
                        true => tr!("Archivo copiado"),
                        false => tr!("No se pudo copiar"),
                    };
                    self.tell("\u{e8c8}", text, None)
                }
            }
            Do::Drop(i) => {
                if i < self.island.shelf.files.len() {
                    self.island.shelf.files.remove(i);
                }
            }
            Do::Clear => self.island.shelf.files.clear(),
        }
        self.island.shelf.look();
        self.island_changed()
    }
    /// Soltaron archivos sobre la isla.
    pub fn shelf_add(&mut self, files: Vec<String>) {
        if files.is_empty() {
            return;
        }
        self.island.shelf.add(files);
        self.island_open(Some(Tab::Shelf), false)
    }
}
#[test]
fn the_shelf_has_an_end() {
    let mut s = Shelf::default();
    s.add((0..60).map(|i| format!(r"C:\nada\{i}.txt")).collect());
    assert_eq!(
        (s.files.len(), s.files[0].0.as_str()),
        (MOST, r"C:\nada\0.txt")
    );
    s.add(vec![r"c:\NADA\5.txt".into(), r"C:\nuevo.txt".into()]);
    let first: Vec<_> = s.files.iter().take(3).map(|f| f.0.as_str()).collect();
    assert_eq!(first, [r"c:\NADA\5.txt", r"C:\nuevo.txt", r"C:\nada\0.txt"]);
    assert_eq!(
        s.files.iter().filter(|f| f.0.ends_with(r"\5.txt")).count(),
        1
    );
    s.look();
    assert!(s.files.iter().all(|f| !f.1));
    assert!(present(r"\\servidor\carpeta\archivo"));
}
