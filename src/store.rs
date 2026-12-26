//! Ajustes e historial que se conservan entre sesiones.
use std::{fs, path::PathBuf};

pub struct Saved {
    pub mask: i32,
    pub freed: u64,
    /// Sin valor hasta que se guarda: entonces se usa el idioma de Windows.
    pub english: Option<bool>,
    /// 0 preguntar, 1 cuarentena, 2 eliminar.
    pub mode: i32,
    pub motion: bool,
    pub log: Vec<String>,
}
fn dir() -> Option<PathBuf> {
    Some(crate::engine::base()?.join("RustClean"))
}
pub fn load() -> Saved {
    let mut s = Saved {
        mask: crate::engine::DEFAULT_MASK,
        freed: 0,
        english: None,
        mode: 0,
        motion: true,
        log: vec![],
    };
    let Some(d) = dir() else { return s };
    for l in fs::read_to_string(d.join("ajustes.txt"))
        .unwrap_or_default()
        .lines()
    {
        match l.split_once('=') {
            Some(("categorias", v)) => {
                s.mask = v
                    .parse()
                    .ok()
                    .filter(|m| (0..1 << crate::engine::GROUPS).contains(m))
                    .unwrap_or(s.mask)
            }
            Some(("liberado", v)) => s.freed = v.parse().unwrap_or(0),
            Some(("idioma", v)) => s.english = Some(v == "en"),
            Some(("limpieza", v)) => {
                s.mode = v.parse().ok().filter(|m| (0..3).contains(m)).unwrap_or(0)
            }
            Some(("animaciones", v)) => s.motion = v != "0",
            _ => (),
        }
    }
    s.log = fs::read_to_string(d.join("historial.txt"))
        .unwrap_or_default()
        .lines()
        .take(100)
        .map(String::from)
        .collect();
    s
}
/// Escribe en un archivo nuevo y lo cambia de golpe: un corte no deja datos a medias.
fn put(name: &str, body: &str) {
    let Some(d) = dir() else { return };
    let tmp = d.join(format!("{name}.nuevo"));
    if fs::create_dir_all(&d).is_ok() && fs::write(&tmp, body).is_ok() {
        let _ = fs::rename(tmp, d.join(name));
    }
}
pub fn save_settings(s: &Saved) {
    put(
        "ajustes.txt",
        &format!(
            "categorias={}\nliberado={}\nidioma={}\nlimpieza={}\nanimaciones={}\n",
            s.mask,
            s.freed,
            if s.english == Some(true) { "en" } else { "es" },
            s.mode,
            u8::from(s.motion)
        ),
    );
}
pub fn save_log(log: &[String]) {
    let lines: Vec<_> = log
        .iter()
        .take(100)
        .map(|l| l.replace('\n', " · "))
        .collect();
    put("historial.txt", &lines.join("\n"));
}
pub fn clock() -> String {
    #[cfg(windows)]
    return crate::win::clock();
    #[cfg(not(windows))]
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut m: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut m);
        format!(
            "{:02}/{:02}/{} {:02}:{:02}",
            m.tm_mday,
            m.tm_mon + 1,
            m.tm_year + 1900,
            m.tm_hour,
            m.tm_min
        )
    }
}
