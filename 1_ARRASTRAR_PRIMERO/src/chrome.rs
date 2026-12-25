//! Busca copias de Chrome: versiones viejas, instalaciones apartadas en
//! carpetas renombradas, las que descargan otras herramientas y los perfiles
//! propios de las apps que abren su ventana con Chrome o Edge.
//! No borra nada: solo clasifica y vuelve a comprobar.
use crate::engine::{deletable, guarded, locked, plain};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::SystemTime,
};

/// Versión en números, para ordenar: 131.0.6778.86.
pub type Version = Vec<u64>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Chrome instalado que se abre a diario. No se puede quitar desde aquí.
    Main,
    /// Otra edición instalada (Beta, Canary, Chromium): va por el desinstalador.
    Other,
    /// Versión anterior que quedó dentro de la carpeta del Chrome instalado.
    Old,
    /// Chrome entero en una carpeta renombrada («~Google»). Windows ya no lo usa.
    Aside,
    /// Datos de ese Chrome apartado: puede haber marcadores y contraseñas.
    OldData,
    /// Perfil propio de una app que abre su ventana con Chrome o Edge.
    Window,
    /// Descargada por una herramienta conocida, que puede volver a bajarla.
    Tool(&'static str),
    /// Paquete suelto de Chrome de pruebas en una carpeta personal.
    Loose,
}
#[derive(Clone, Debug)]
pub struct Found {
    /// Carpeta completa de la copia.
    pub dir: PathBuf,
    /// Archivo que demuestra que es una copia y si está en uso.
    pub proof: PathBuf,
    pub kind: Kind,
    pub version: Version,
    pub headless: bool,
    pub bytes: u64,
    /// Última vez que se usó, en los perfiles.
    pub used: Option<SystemTime>,
    /// Hay otra más nueva del mismo origen.
    pub stale: bool,
    pub busy: bool,
}
impl Found {
    /// Sobra o se puede volver a bajar, aunque ahora esté abierta.
    pub fn spare(&self) -> bool {
        !matches!(self.kind, Kind::Main | Kind::Other)
    }
    pub fn removable(&self) -> bool {
        !self.busy && self.spare()
    }
}
/// Carpetas donde se busca.
#[derive(Clone, Default)]
pub struct Spots {
    pub home: PathBuf,
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub apps: Vec<PathBuf>,
}
fn name(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
/// «131.0.6778.86» entero, sin nada más.
fn exact(s: &str) -> Option<Version> {
    let v: Option<Version> = s.split('.').map(|n| n.parse().ok()).collect();
    v.filter(|v| v.len() == 4)
}
/// Versión escrita en el nombre de alguna carpeta: «win64-131.0.6778.86», «chromium-1148».
fn written(dir: &Path) -> Version {
    let n = name(dir);
    n.split(['-', '_'])
        .rev()
        .find_map(|x| exact(x).or_else(|| x.parse().ok().map(|n| vec![n])))
        .unwrap_or_default()
}
/// La misma carpeta sin la versión: separa Chrome, Chromium y sus variantes.
fn product(dir: &Path) -> PathBuf {
    let n = name(dir);
    dir.with_file_name(format!("{}*", n.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.')))
}
pub fn show(v: &Version) -> String {
    v.iter().map(u64::to_string).collect::<Vec<_>>().join(".")
}
/// Paquetes oficiales: carpeta con todo dentro y nada más.
fn package(dir: &Path) -> bool {
    matches!(
        name(dir).as_str(),
        "chrome-win"
            | "chrome-win32"
            | "chrome-win64"
            | "chrome-headless-shell-win32"
            | "chrome-headless-shell-win64"
            | "chrome-headless-shell-win"
    )
}
fn program(n: &str) -> Option<bool> {
    match n {
        "chrome.exe" | "chromium.exe" => Some(false),
        "chrome-headless-shell.exe" | "headless_shell.exe" => Some(true),
        _ => None,
    }
}
/// Carpetas que hay justo dentro, sin enlaces.
fn inside(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.metadata().is_ok_and(|m| m.is_dir() && plain(&m)))
        .map(|e| e.path())
        .collect()
}
fn has_profile(dir: &Path) -> bool {
    ["User Data", "Data", "Default", "profile"].iter().any(|n| dir.join(n).is_dir())
}
/// Carpeta de datos completa de un navegador de la familia de Chrome.
fn is_data(dir: &Path) -> bool {
    dir.join("Local State").is_file() && dir.join("Default").is_dir()
}
/// Un programa en marcha se puede leer, pero no abrir para escribir.
fn in_use(proof: &Path) -> bool {
    locked(proof) || !deletable(proof)
}
/// Un perfil abierto mantiene bloqueado su «lockfile».
fn data_in_use(dir: &Path) -> bool {
    locked(&dir.join("lockfile"))
}
/// «~Google», «Google.old», «Google_bak»: alguien apartó la carpeta original.
fn renamed(vendor: &str) -> bool {
    vendor != "google" && vendor.trim_matches(|c: char| !c.is_ascii_alphabetic()).starts_with("google")
}
fn known(home: &Path, local: &Path) -> Vec<(&'static str, PathBuf)> {
    // Carpeta que contiene una subcarpeta por versión.
    let c = home.join(".cache");
    let mut out = vec![("Playwright", local.join("ms-playwright"))];
    for x in ["chrome", "chrome-headless-shell", "chromium"] {
        out.push(("Puppeteer", c.join("puppeteer").join(x)));
    }
    for x in ["chrome", "chrome-headless-shell"] {
        out.push(("Selenium", c.join("selenium").join(x).join("win64")));
    }
    out.push(("Pyppeteer", local.join("pyppeteer").join("pyppeteer").join("local-chromium")));
    out
}
/// Programa de Chrome en la carpeta de una versión o en la del paquete.
fn tool_exe(dir: &Path) -> Option<PathBuf> {
    let here = |d: &Path| {
        fs::read_dir(d).ok()?.flatten().map(|e| e.path()).find(|p| program(&name(p)).is_some() && p.is_file())
    };
    here(dir).or_else(|| inside(dir).iter().filter(|d| package(d)).find_map(|d| here(d)))
}
fn measure(dir: &Path, cancel: &AtomicBool) -> u64 {
    let (mut sum, mut stack) = (0, vec![dir.to_path_buf()]);
    while let Some(d) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            match e.metadata() {
                Ok(m) if !plain(&m) => (),
                Ok(m) if m.is_dir() => stack.push(e.path()),
                Ok(m) => sum += m.len(),
                _ => (),
            }
        }
    }
    sum
}
/// Versiones sobrantes dentro de «Application»: anteriores a la que está activa.
fn leftovers(app: &Path, active: &dyn Fn(&Path) -> Option<Version>) -> Vec<(PathBuf, Version)> {
    // Con una actualización a medias, la carpeta «vieja» sigue siendo la que se usa.
    if app.join("new_chrome.exe").exists() {
        return vec![];
    }
    let Some(now) = active(&app.join("chrome.exe")) else {
        return vec![];
    };
    // Sin la carpeta de la versión activa no hay nada claro: mejor no tocar.
    if !app.join(show(&now)).is_dir() {
        return vec![];
    }
    fs::read_dir(app)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.metadata().is_ok_and(|m| m.is_dir() && plain(&m)))
        .filter_map(|e| {
            let v = exact(&e.file_name().to_string_lossy())?;
            (v < now && e.path().join("chrome.dll").is_file()).then(|| (e.path(), v))
        })
        .collect()
}
fn found(dir: PathBuf, proof: PathBuf, kind: Kind, version: Version) -> Found {
    let data = matches!(kind, Kind::OldData | Kind::Window);
    Found {
        headless: program(&name(&proof)) == Some(true),
        bytes: 0,
        busy: if data { data_in_use(&dir) } else { in_use(&proof) },
        used: data.then(|| fs::metadata(&proof).and_then(|m| m.modified()).ok()).flatten(),
        stale: kind == Kind::Old,
        dir,
        proof,
        kind,
        version,
    }
}
/// Sitios conocidos: no recorre el disco, así que responde al momento.
pub fn quick(s: &Spots, active: &dyn Fn(&Path) -> Option<Version>, cancel: &AtomicBool) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    // Chrome instalados: el de siempre y los que están en carpetas renombradas.
    for root in s.apps.iter().chain([&s.local]) {
        for vendor in inside(root) {
            let v = name(&vendor);
            let aside = renamed(&v);
            if !(aside || v == "google" || v == "chromium") {
                continue;
            }
            for dir in inside(&vendor).into_iter().chain([vendor.clone()]) {
                let app = dir.join("Application");
                let exe = app.join("chrome.exe");
                if !exe.is_file() {
                    continue;
                }
                let version = active(&exe).unwrap_or_default();
                if aside {
                    out.push(found(dir, exe, Kind::Aside, version));
                    continue;
                }
                for (d, v) in leftovers(&app, active) {
                    let proof = d.join("chrome.dll");
                    out.push(found(d, proof, Kind::Old, v));
                }
                let main = v == "google" && name(&dir) == "chrome";
                out.push(found(app, exe, if main { Kind::Main } else { Kind::Other }, version));
            }
        }
    }
    // Sin un Chrome normal instalado, el apartado podría ser el único que hay.
    let main = out.iter().any(|f| f.kind == Kind::Main);
    for f in out.iter_mut().filter(|f| f.kind == Kind::Aside) {
        f.stale = main;
        if !main {
            f.kind = Kind::Other;
        }
    }
    // Perfiles: AppData\Local\X, X\Y y X\Y\Z.
    for root in [&s.local, &s.roaming] {
        for a in inside(root) {
            let v = name(&a);
            if matches!(v.as_str(), "temp" | "packages" | "microsoft" | "google" | "ms-playwright") {
                continue;
            }
            let mut level = vec![a];
            for _ in 0..3 {
                let mut next = vec![];
                for d in level {
                    if cancel.load(Ordering::Relaxed) {
                        return vec![];
                    }
                    if is_data(&d) {
                        let n = name(&d);
                        let old = renamed(&v);
                        // «User Data» es el perfil de un navegador instalado y «EBWebView»,
                        // el de un programa: esos no son ventanas sueltas.
                        if old || !matches!(n.as_str(), "user data" | "ebwebview") {
                            let proof = d.join("Local State");
                            out.push(found(d, proof, if old { Kind::OldData } else { Kind::Window }, vec![]));
                        }
                    } else {
                        next.extend(inside(&d));
                    }
                }
                level = next;
            }
        }
    }
    for (tool, root) in known(&s.home, &s.local) {
        for dir in inside(&root) {
            let Some(exe) = tool_exe(&dir) else { continue };
            // Para enseñarla: la de la carpeta o, si solo hay un número interno, la real.
            let mut version = written(&dir);
            if version.len() != 4 {
                version = active(&exe).unwrap_or(version);
            }
            out.push(found(dir, exe, Kind::Tool(tool), version));
        }
    }
    // De cada herramienta solo la más nueva puede seguir haciendo falta.
    // Se comparan por el nombre de la carpeta y solo dentro del mismo producto.
    let mut newest: HashMap<PathBuf, Version> = HashMap::new();
    for f in out.iter().filter(|f| matches!(f.kind, Kind::Tool(_))) {
        let v = newest.entry(product(&f.dir)).or_default();
        *v = written(&f.dir).max(v.clone());
    }
    for f in out.iter_mut().filter(|f| matches!(f.kind, Kind::Tool(_))) {
        let own = written(&f.dir);
        f.stale = !own.is_empty() && own < newest[&product(&f.dir)];
    }
    sort(&mut out);
    out
}
/// Paquetes de Chrome de pruebas descargados a mano en las carpetas personales.
pub fn loose(personal: &[PathBuf], active: &dyn Fn(&Path) -> Option<Version>, cancel: &AtomicBool) -> Vec<Found> {
    let (mut out, mut stack) = (vec![], personal.to_vec());
    while let Some(d) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return vec![];
        }
        if package(&d) {
            if let Some(exe) = tool_exe(&d).filter(|_| !guarded(&d) && !has_profile(&d)) {
                let version = active(&exe).unwrap_or_default();
                out.push(found(d, exe, Kind::Loose, version));
            }
            continue;
        }
        stack.extend(inside(&d).into_iter().filter(|p| !matches!(name(p).as_str(), ".git" | "node_modules" | "$recycle.bin")));
    }
    out
}
pub fn sort(list: &mut [Found]) {
    let rank = |f: &Found| match f.kind {
        Kind::Main => 0,
        Kind::Aside => 1,
        Kind::Old => 2,
        Kind::OldData => 3,
        Kind::Tool(_) if f.stale => 4,
        Kind::Tool(_) | Kind::Loose => 5,
        Kind::Window => 6,
        Kind::Other => 7,
    };
    list.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.bytes.cmp(&a.bytes)));
}
/// Mide cada carpeta, varias a la vez.
pub fn weigh(list: &mut [Found], cancel: &AtomicBool) {
    let next = Mutex::new(list.iter_mut());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let Some(f) = next.lock().ok().and_then(|mut n| n.next()) else { break };
                f.bytes = measure(&f.dir, cancel);
            });
        }
    });
}
/// Se repite justo antes de quitarla: sigue siendo la misma copia y no se usa.
pub fn still(
    s: &Spots,
    dir: &Path,
    proof: &Path,
    active: &dyn Fn(&Path) -> Option<Version>,
) -> Result<(), &'static str> {
    let gone = "Esta copia ha cambiado. Actualiza la lista.";
    if !proof.is_file() || !proof.starts_with(dir) || !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && plain(&m)) {
        return Err(gone);
    }
    let go = AtomicBool::new(false);
    let f = if package(dir) && !dir.starts_with(&s.local) {
        loose(&[dir.to_path_buf()], active, &go).pop()
    } else {
        quick(s, active, &go).into_iter().find(|f| f.dir == dir && f.proof == proof)
    };
    match f {
        Some(f) if f.removable() => Ok(()),
        Some(f) if f.spare() => Err("Esta copia está abierta. Cierra Chrome o el programa que la usa."),
        _ => Err(gone),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn put(p: PathBuf) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, [7u8; 1000]).unwrap();
    }
    fn setup(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rc-chrome-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn v131(_: &Path) -> Option<Version> {
        exact("131.0.6778.86")
    }
    #[test]
    fn classifies() {
        let d = setup("tipos");
        let s = Spots {
            home: d.join("Users/ana"),
            local: d.join("Users/ana/AppData/Local"),
            roaming: d.join("Users/ana/AppData/Roaming"),
            apps: vec![d.join("Program Files"), d.join("Program Files (x86)")],
        };
        let app = d.join("Program Files/Google/Chrome/Application");
        put(app.join("chrome.exe"));
        for v in ["129.0.1.1", "131.0.6778.86", "132.0.1.1"] {
            put(app.join(v).join("chrome.dll"));
        }
        // Tal como estaba en un equipo real: Chrome apartado con «~» y sus datos.
        put(d.join("Program Files/~Google/Chrome/Application/chrome.exe"));
        put(d.join("Program Files/~Google/Chrome/Application/147.0.7727.56/chrome.dll"));
        put(d.join("Program Files (x86)/~Google/Update/x"));
        for x in [
            "~Google/Chrome/User Data",
            "Google/Chrome/User Data",
            "Microsoft/Edge/User Data",
            "Yandex/YandexBrowser/User Data",
            "OtraApp/EBWebView",
            "SHOW_PREP_FULL_Edge",
            "AVOcontrol/avocontrol-sonda-window",
        ] {
            put(s.local.join(x).join("Local State"));
            put(s.local.join(x).join("Default/Preferences"));
        }
        for x in [
            ".cache/puppeteer/chrome/win64-120.0.1.1/chrome-win64/chrome.exe",
            ".cache/puppeteer/chrome/win64-131.0.1.1/chrome-win64/chrome.exe",
            ".cache/puppeteer/chrome-headless-shell/win64-120.0.1.1/chrome-headless-shell-win64/chrome-headless-shell.exe",
            ".cache/puppeteer/chromium/win64-1200000/chrome-win/chrome.exe",
            ".cache/selenium/chrome/win64/130.0.1.1/chrome.exe",
            "AppData/Local/ms-playwright/chromium_tip_of_tree-1300/chrome-win/chrome.exe",
            "AppData/Local/ms-playwright/chromium-1100/chrome-win/chrome.exe",
            "AppData/Local/ms-playwright/chromium-1148/chrome-win/chrome.exe",
            "Downloads/chrome-win64/chrome.exe",
            "Downloads/con perfil/chrome-win64/chrome.exe",
            "Downloads/con perfil/chrome-win64/User Data/x",
            "Downloads/Titan cosas/chrome-win64/chrome.exe",
            "Downloads/app/node_modules/puppeteer/.local-chromium/win64-1/chrome-win/chrome.exe",
        ] {
            put(s.home.join(x));
        }
        let go = AtomicBool::new(false);
        let mut r = quick(&s, &v131, &go);
        let mut extra = loose(&[s.home.join("Downloads")], &v131, &go);
        assert_eq!(extra.len(), 1);
        assert!(extra[0].dir.ends_with("Downloads/chrome-win64"));
        r.append(&mut extra);
        let get = |s: &str| r.iter().find(|f| f.dir.ends_with(s)).unwrap_or_else(|| panic!("{s}"));
        assert_eq!(r[0].kind, Kind::Main);
        assert!(!r[0].removable());
        assert_eq!(get("~Google/Chrome").kind, Kind::Aside);
        assert!(get("~Google/Chrome").stale);
        assert_eq!(get("~Google/Chrome/User Data").kind, Kind::OldData);
        assert!(!get("~Google/Chrome/User Data").stale);
        let windows: Vec<_> = r.iter().filter(|f| f.kind == Kind::Window).collect();
        assert_eq!(windows.len(), 2);
        assert!(windows.iter().all(|f| !f.stale));
        assert_eq!(get("129.0.1.1").kind, Kind::Old);
        // Ni la activa ni una más nueva.
        assert!(!r.iter().any(|f| f.dir.ends_with("131.0.6778.86") || f.dir.ends_with("132.0.1.1")));
        assert!(get("chrome/win64-120.0.1.1").stale);
        assert!(!get("win64-131.0.1.1").stale);
        assert!(!get("chrome-headless-shell/win64-120.0.1.1").stale);
        assert_eq!(get("win64/130.0.1.1").kind, Kind::Tool("Selenium"));
        assert!(get("chromium-1100").stale && !get("chromium-1148").stale);
        assert!(!get("chromium_tip_of_tree-1300").stale && !get("win64-1200000").stale);
        for f in &r {
            assert_eq!(still(&s, &f.dir, &f.proof, &v131).is_ok(), f.removable(), "{:?}", f.dir);
        }
        assert!(still(&s, &s.local.join("Google/Chrome/User Data"), &s.local.join("Google/Chrome/User Data/Local State"), &v131).is_err());
        // Si se quita el Chrome normal, el apartado deja de ofrecerse.
        fs::remove_file(app.join("chrome.exe")).unwrap();
        let r = quick(&s, &v131, &go);
        assert!(r.iter().all(|f| f.kind != Kind::Aside));
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn half_update() {
        let d = setup("medias");
        let app = d.join("Google/Chrome/Application");
        put(app.join("chrome.exe"));
        put(app.join("129.0.1.1/chrome.dll"));
        // Falta la carpeta de la versión activa.
        assert!(leftovers(&app, &v131).is_empty());
        put(app.join("131.0.6778.86/chrome.dll"));
        assert_eq!(leftovers(&app, &v131).len(), 1);
        assert!(leftovers(&app, &|_| None).is_empty());
        put(app.join("new_chrome.exe"));
        assert!(leftovers(&app, &v131).is_empty());
        let _ = fs::remove_dir_all(d);
    }
}
