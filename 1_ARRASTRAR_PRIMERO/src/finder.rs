//! Busca archivos grandes y duplicados en las carpetas personales.
//! No borra nada: solo compara. El borrado va siempre a la papelera.
use crate::engine::{plain, work_file};
use std::{
    collections::HashMap,
    fs::{self, File},
    hash::Hasher,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Mutex,
    },
    time::SystemTime,
};

pub const BIG: u64 = 100 << 20;
const DUP_MIN: u64 = 1 << 20;
const LIMIT: usize = 1000;
const EDGE: u64 = 64 << 10;

#[derive(Clone, Debug)]
pub struct Found {
    pub path: PathBuf,
    pub bytes: u64,
    pub date: SystemTime,
}
#[derive(Clone, Debug)]
pub struct Copy {
    pub extra: Found,
    /// Copia que se conserva.
    pub keep: PathBuf,
}
pub fn folders() -> Vec<PathBuf> {
    #[cfg(windows)]
    let mut v = crate::win::user_folders();
    #[cfg(not(windows))]
    let mut v: Vec<PathBuf> = ["Downloads", "Documents", "Desktop"]
        .iter()
        .filter_map(|d| Some(PathBuf::from(std::env::var_os("HOME")?).join(d)))
        .collect();
    v.sort();
    v.dedup();
    // Una carpeta incluida dentro de otra se recorrería dos veces.
    let all = v.clone();
    v.retain(|p| p.is_dir() && !all.iter().any(|o| o != p && p.starts_with(o)));
    v
}
/// Archivos que solo están en la nube: leerlos obligaría a descargarlos.
fn remote(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & (0x1000 | 0x40000 | 0x400000) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = m;
        false
    }
}
fn walk(roots: &[PathBuf], min: u64, cancel: &AtomicBool) -> Vec<Found> {
    let mut out = vec![];
    let mut stack = roots.to_vec();
    while let Some(d) = stack.pop() {
        let Ok(l) = fs::read_dir(&d) else { continue };
        for e in l.flatten() {
            if cancel.load(Ordering::Relaxed) {
                return vec![];
            }
            let Ok(m) = e.metadata() else { continue };
            if !plain(&m) {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_lowercase();
            if m.is_dir() {
                if !matches!(
                    name.as_str(),
                    ".git" | "node_modules" | "$recycle.bin" | "appdata"
                ) {
                    stack.push(e.path());
                }
            } else if m.is_file() && m.len() >= min && !remote(&m) {
                out.push(Found {
                    path: e.path(),
                    bytes: m.len(),
                    date: m.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                });
            }
        }
    }
    out
}
pub fn big(roots: &[PathBuf], min: u64, cancel: &AtomicBool) -> Vec<Found> {
    let mut v = walk(roots, min, cancel);
    v.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    v.truncate(LIMIT);
    v
}
/// Los shows, proyectos y documentos de trabajo nunca se proponen.
fn show_file(p: &Path) -> bool {
    let s = p.to_string_lossy().to_lowercase();
    let own = s.contains("avolites")
        || s.contains("titan")
        || s.contains("grandma")
        || s.contains("malighting")
        || s.contains("resolume");
    own || work_file(&s)
}
fn digest(p: &Path, bytes: u64, full: bool, cancel: &AtomicBool) -> io::Result<u128> {
    use std::collections::hash_map::DefaultHasher;
    let mut f = File::open(p)?;
    let (mut a, mut b) = (DefaultHasher::new(), DefaultHasher::new());
    b.write_u64(0x5275_7374_436c_6e21);
    let mut buf = vec![0u8; if full { 1 << 20 } else { EDGE as usize }];
    if full {
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            a.write(&buf[..n]);
            b.write(&buf[..n]);
        }
    } else {
        f.read_exact(&mut buf)?;
        a.write(&buf);
        f.seek(SeekFrom::Start(bytes - EDGE))?;
        f.read_exact(&mut buf)?;
        a.write(&buf);
    }
    Ok(((a.finish() as u128) << 64) | b.finish() as u128)
}
/// Agrupa por contenido usando varios hilos.
fn split(groups: Vec<Vec<Found>>, full: bool, cancel: &AtomicBool) -> Vec<Vec<Found>> {
    let list: Vec<(usize, Found)> = groups
        .into_iter()
        .enumerate()
        .flat_map(|(i, g)| g.into_iter().map(move |f| (i, f)))
        .collect();
    let next = AtomicUsize::new(0);
    let map: Mutex<HashMap<(usize, u128), Vec<Found>>> = Mutex::default();
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get().clamp(2, 4)) {
            s.spawn(|| {
                while let Some((g, f)) = list.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    if let Ok(h) = digest(&f.path, f.bytes, full, cancel) {
                        map.lock()
                            .unwrap()
                            .entry((*g, h))
                            .or_default()
                            .push(f.clone());
                    }
                }
            });
        }
    });
    let mut v = map.into_inner().unwrap().into_values().collect::<Vec<_>>();
    v.retain(|g| g.len() > 1);
    v
}
pub fn duplicates(roots: &[PathBuf], cancel: &AtomicBool) -> Vec<Copy> {
    let mut sizes: HashMap<u64, Vec<Found>> = HashMap::new();
    for f in walk(roots, DUP_MIN, cancel) {
        if !show_file(&f.path) {
            sizes.entry(f.bytes).or_default().push(f);
        }
    }
    let same = sizes.into_values().filter(|g| g.len() > 1).collect();
    let groups = split(split(same, false, cancel), true, cancel);
    if cancel.load(Ordering::Relaxed) {
        return vec![];
    }
    let mut out = vec![];
    for mut g in groups {
        // Se conserva la más antigua y, a igualdad, la de ruta más corta.
        g.sort_by(|a, b| {
            a.date
                .cmp(&b.date)
                .then_with(|| a.path.as_os_str().len().cmp(&b.path.as_os_str().len()))
                .then_with(|| a.path.cmp(&b.path))
        });
        let keep = g[0].path.clone();
        out.extend(g.into_iter().skip(1).map(|extra| Copy {
            extra,
            keep: keep.clone(),
        }));
    }
    out.sort_by(|a, b| {
        b.extra
            .bytes
            .cmp(&a.extra.bytes)
            .then_with(|| a.extra.path.cmp(&b.extra.path))
    });
    out.truncate(LIMIT);
    out
}
/// Comparación byte a byte. Se repite justo antes de enviar una copia a la papelera.
pub fn identical(a: &Path, b: &Path) -> io::Result<bool> {
    if fs::canonicalize(a)? == fs::canonicalize(b)? {
        return Ok(false);
    }
    let (mut x, mut y) = (File::open(a)?, File::open(b)?);
    if x.metadata()?.len() != y.metadata()?.len() {
        return Ok(false);
    }
    let (mut p, mut q) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    loop {
        let n = x.read(&mut p)?;
        if n == 0 {
            return Ok(true);
        }
        y.read_exact(&mut q[..n])?;
        if p[..n] != q[..n] {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rc-find-{n}-{}", crate::engine::batch()));
        fs::create_dir_all(d.join("sub")).unwrap();
        d
    }
    #[test]
    fn finds_real_copies_only() {
        let d = dir("dup");
        let mut data = vec![7u8; 3 << 20];
        for f in ["a.bin", "sub/b.bin", "show.d4z"] {
            fs::write(d.join(f), &data).unwrap();
        }
        // Mismo tamaño, principio y final: solo cambia un byte en el centro.
        data[1_500_000] = 8;
        fs::write(d.join("casi.bin"), &data).unwrap();
        fs::write(d.join("pequeño.txt"), b"x").unwrap();
        let old = SystemTime::now() - std::time::Duration::from_secs(9999);
        File::options()
            .write(true)
            .open(d.join("sub/b.bin"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        let r = duplicates(&[d.clone()], &AtomicBool::new(false));
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].keep.ends_with("b.bin") && r[0].extra.path.ends_with("a.bin"));
        assert!(identical(&r[0].keep, &r[0].extra.path).unwrap());
        assert!(!identical(&d.join("a.bin"), &d.join("casi.bin")).unwrap());
        assert!(!identical(&d.join("a.bin"), &d.join("a.bin")).unwrap());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn big_files_sorted() {
        let d = dir("big");
        for (f, n) in [("uno", 5000), ("sub/dos", 9000), ("tres", 10)] {
            fs::write(d.join(f), vec![0u8; n]).unwrap();
        }
        let r = big(&[d.clone()], 1000, &AtomicBool::new(false));
        assert_eq!(r.iter().map(|f| f.bytes).collect::<Vec<_>>(), [9000, 5000]);
        assert!(big(&[d.clone()], 1, &AtomicBool::new(true)).is_empty());
        fs::remove_dir_all(d).unwrap();
    }
}
