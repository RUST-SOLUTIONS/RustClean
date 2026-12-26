//! Motor de limpieza: qué se analiza, qué se considera apto y cómo se mueve,
//! se restaura o se elimina. No contiene nada de interfaz.
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Condvar, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};

pub const GROUPS: usize = 8;
pub const NAMES: [&str; GROUPS] = [
    "Temporales",
    "Navegadores",
    "Informes",
    "Gráficos",
    "Aplicaciones",
    "Windows",
    "Desarrollo",
    "Papelera",
];
/// Desarrollo y Papelera empiezan desactivadas: las elige el usuario.
pub const DEFAULT_MASK: i32 = 0b0011_1111;
pub const STORE: &str = "RustClean/Quarantine";
/// Ruta virtual del elemento único que representa la papelera.
pub const BIN: &str = "@Papelera";

const TEMP_DAYS: u64 = 2;

#[derive(Clone, Debug)]
pub struct Item {
    /// Ruta virtual: relativa a LOCALAPPDATA, o «@Raíz/…» para el resto.
    pub path: PathBuf,
    pub group: usize,
    pub bytes: u64,
    pub date: SystemTime,
    pub eligible: bool,
    pub selected: bool,
    /// Motivo por el que no es apto. Vacío si lo es.
    pub why: &'static str,
    /// Solo admite eliminación directa, sin cuarentena.
    pub direct: bool,
}
#[derive(Default)]
pub struct Report {
    pub rows: Vec<Item>,
    pub errors: usize,
    pub stopped: bool,
}

/// Carpetas del sistema sobre las que trabaja el motor.
#[derive(Clone, Debug)]
pub struct Places {
    pub local: PathBuf,
    pub roots: Vec<(&'static str, PathBuf)>,
    pub admin: bool,
    /// Archivos que Windows ya se ha negado a borrar en esta sesión.
    pub refused: std::sync::Arc<Mutex<HashSet<PathBuf>>>,
}
impl Places {
    pub fn system(admin: bool) -> Option<Self> {
        let local = base()?;
        let mut roots = vec![];
        #[cfg(windows)]
        {
            for (tag, var) in [
                ("@Roaming", "APPDATA"),
                ("@Home", "USERPROFILE"),
                ("@Data", "ProgramData"),
                ("@Windows", "SystemRoot"),
            ] {
                if let Some(p) = std::env::var_os(var).map(PathBuf::from) {
                    if p.is_absolute() && p.parent().is_some() {
                        roots.push((tag, p));
                    }
                }
            }
            if let Some(p) = local.parent() {
                roots.push(("@Low", p.join("LocalLow")));
            }
        }
        #[cfg(not(windows))]
        if let Some(h) = std::env::var_os("HOME").map(PathBuf::from) {
            roots.push(("@Roaming", h.join(".config")));
        }
        Some(Self {
            local,
            roots,
            admin,
            refused: Default::default(),
        })
    }
    /// Convierte una ruta virtual en la ruta real del disco.
    pub fn real(&self, virt: &Path) -> Option<PathBuf> {
        if !virt.components().all(|c| matches!(c, Component::Normal(_))) {
            return None;
        }
        let first = virt.iter().next()?.to_str().unwrap_or("");
        if !first.starts_with('@') {
            return Some(self.local.join(virt));
        }
        let (_, root) = self.roots.iter().find(|(t, _)| *t == first)?;
        Some(root.join(virt.strip_prefix(first).ok()?))
    }
    fn root_of(&self, virt: &Path) -> Option<&Path> {
        let first = virt.iter().next()?.to_str().unwrap_or("");
        if !first.starts_with('@') {
            return Some(&self.local);
        }
        self.roots
            .iter()
            .find(|(t, _)| *t == first)
            .map(|(_, p)| p.as_path())
    }
}
pub fn base() -> Option<PathBuf> {
    #[cfg(windows)]
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    #[cfg(not(windows))]
    let p = PathBuf::from(std::env::var_os("HOME")?).join(".local/share");
    (p.is_absolute() && p.parent().and_then(Path::parent).is_some()).then_some(p)
}

/// Descarta enlaces y puntos de reanálisis.
pub fn plain(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !m.is_symlink()
}
fn ordinary(p: &Path) -> bool {
    p.is_absolute()
        && p.components().all(|c| !matches!(c, Component::ParentDir))
        && p.ancestors()
            .all(|a| fs::symlink_metadata(a).is_ok_and(|m| plain(&m)))
}

// ───────────────────────────── Reglas ─────────────────────────────

/// Carpetas de caché que Chromium, Electron y WebView2 vuelven a crear solas.
const CACHES: [&str; 11] = [
    "Cache",
    "Code Cache",
    "GPUCache",
    "ShaderCache",
    "GrShaderCache",
    "GraphiteDawnCache",
    "DawnCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "CachedData",
    "CachedExtensionVSIXs",
];
/// Carpeta de datos de cada navegador Chromium y su ejecutable.
const CHROMIUM: [(&str, &str); 8] = [
    ("Google/Chrome/User Data", "chrome.exe"),
    ("Microsoft/Edge/User Data", "msedge.exe"),
    ("BraveSoftware/Brave-Browser/User Data", "brave.exe"),
    ("Vivaldi/User Data", "vivaldi.exe"),
    ("Chromium/User Data", "chrome.exe"),
    ("Opera Software/Opera Stable", "opera.exe"),
    ("Opera Software/Opera GX Stable", "opera.exe"),
    ("Yandex/YandexBrowser/User Data", "browser.exe"),
];
const FIREFOX: &str = "Mozilla/Firefox/Profiles";
/// Carpetas fijas: ruta, categoría y días mínimos sin cambios.
const FIXED: [(&str, usize, u64); 36] = [
    ("Temp", 0, TEMP_DAYS),
    ("@Windows/Temp", 0, TEMP_DAYS),
    ("CrashDumps", 2, 14),
    ("Microsoft/Windows/WER", 2, 14),
    ("@Data/Microsoft/Windows/WER", 2, 14),
    ("@Windows/Minidump", 2, 14),
    ("@Windows/LiveKernelReports", 2, 14),
    ("D3DSCache", 3, 14),
    ("NVIDIA/DXCache", 3, 14),
    ("NVIDIA/GLCache", 3, 14),
    ("NVIDIA/OptixCache", 3, 14),
    ("@Low/NVIDIA/PerDriverVersion/DXCache", 3, 14),
    ("@Low/NVIDIA/PerDriverVersion/GLCache", 3, 14),
    ("AMD/DxCache", 3, 14),
    ("AMD/DxcCache", 3, 14),
    ("AMD/Dx9Cache", 3, 14),
    ("AMD/GLCache", 3, 14),
    ("AMD/VkCache", 3, 14),
    ("Intel/ShaderCache", 3, 14),
    ("@Low/Intel/ShaderCache", 3, 14),
    ("@Roaming/Adobe/Common/Media Cache Files", 4, 30),
    ("@Roaming/Adobe/Common/Media Cache", 4, 30),
    ("Microsoft/Windows/INetCache", 5, 2),
    ("Microsoft/Windows/Explorer", 5, 0),
    ("@Windows/SoftwareDistribution/Download", 5, 10),
    ("@Windows/Logs/CBS", 5, 14),
    ("npm-cache/_cacache", 6, 7),
    ("npm-cache/_logs", 6, 7),
    ("@Roaming/npm-cache/_cacache", 6, 7),
    ("pip/cache", 6, 7),
    ("Yarn/Cache", 6, 7),
    ("pnpm-cache", 6, 7),
    ("electron/Cache", 6, 7),
    ("electron-builder/Cache", 6, 7),
    ("NuGet/v3-cache", 6, 7),
    ("go-build", 6, 7),
];

struct Rule {
    group: usize,
    days: u64,
    /// Carpeta de datos del programa que debe estar cerrado.
    owner: Option<PathBuf>,
}
fn lower(p: &Path) -> String {
    p.to_string_lossy().to_lowercase().replace('\\', "/")
}
/// Programas de espectáculo y datos propios: nunca se tocan.
pub fn guarded(virt: &Path) -> bool {
    let p = lower(virt);
    [
        "avolites",
        "avocontrol",
        "titan",
        "grandma",
        "malighting",
        "gma3",
        "resolume",
        "vmix",
        "stage ready",
        "stageready",
        "rustclean",
    ]
    .iter()
    .any(|w| p.contains(w))
}
/// Trabajos que alguien puede haber abierto desde un ZIP o un correo.
pub fn work_file(name: &str) -> bool {
    let ext = name.rsplit_once('.').map(|x| x.1).unwrap_or("");
    matches!(
        ext.to_lowercase().as_str(),
        "d4z"
            | "d4"
            | "show"
            | "avc"
            | "vmix"
            | "srf"
            | "c2p"
            | "gdtf"
            | "mvr"
            | "als"
            | "rpp"
            | "flp"
            | "ptx"
            | "cpr"
            | "logicx"
            | "prproj"
            | "aep"
            | "drp"
            | "psd"
            | "ai"
            | "indd"
            | "blend"
            | "dwg"
            | "vwx"
            | "skp"
            | "doc"
            | "docx"
            | "xls"
            | "xlsx"
            | "ppt"
            | "pptx"
            | "odt"
            | "ods"
            | "asd"
            | "wbk"
            | "xlsb"
            | "pst"
            | "ost"
            | "kdbx"
    )
}
fn is_cache(s: Option<&str>) -> bool {
    s.is_some_and(|s| CACHES.contains(&s))
}
/// Clasifica una ruta virtual sin tocar el disco.
fn rule(virt: &Path) -> Option<Rule> {
    if virt == Path::new(BIN) {
        return Some(Rule {
            group: 7,
            days: 0,
            owner: None,
        });
    }
    if virt == Path::new("@Windows/MEMORY.DMP") {
        return Some(Rule {
            group: 2,
            days: 14,
            owner: None,
        });
    }
    for (dir, group, days) in FIXED {
        if virt.starts_with(dir) {
            return Some(Rule {
                group,
                days,
                owner: None,
            });
        }
    }
    let part = |p: &Path, n: usize| p.iter().nth(n).and_then(|s| s.to_str()).map(String::from);
    let owned = |group, owner: PathBuf| {
        Some(Rule {
            group,
            days: 0,
            owner: Some(owner),
        })
    };
    for (dir, _) in CHROMIUM {
        if let Ok(p) = virt.strip_prefix(dir) {
            // Caché general o la de cada perfil.
            return (is_cache(part(p, 0).as_deref()) || is_cache(part(p, 1).as_deref()))
                .then(|| owned(1, dir.into()))
                .flatten();
        }
    }
    if let Ok(p) = virt.strip_prefix(FIREFOX) {
        let profile = part(p, 0)?;
        return matches!(part(p, 1).as_deref(), Some("cache2" | "startupCache"))
            .then(|| owned(1, Path::new(FIREFOX).join(profile)))
            .flatten();
    }
    // Aplicaciones Electron: %APPDATA%\<Programa>\Cache y similares.
    if let Ok(p) = virt.strip_prefix("@Roaming") {
        let app = part(p, 0)?;
        if is_cache(part(p, 1).as_deref()) {
            return owned(4, Path::new("@Roaming").join(app));
        }
        if app == "Microsoft"
            && part(p, 1).as_deref() == Some("Teams")
            && is_cache(part(p, 2).as_deref())
        {
            return owned(4, "@Roaming/Microsoft/Teams".into());
        }
        return None;
    }
    if virt.to_string_lossy().starts_with('@') {
        return None;
    }
    let first = part(virt, 0)?;
    if first == "Packages" {
        let inside = virt.iter().skip(2).collect::<PathBuf>();
        return (inside.starts_with("TempState") || inside.starts_with("AC/INetCache")).then_some(
            Rule {
                group: 5,
                days: 7,
                owner: None,
            },
        );
    }
    // Programas con WebView2 o Chromium propio dentro de LOCALAPPDATA.
    for data in ["EBWebView", "User Data", "htmlcache"] {
        if part(virt, 1).as_deref() == Some(data)
            && (is_cache(part(virt, 2).as_deref()) || is_cache(part(virt, 3).as_deref()))
        {
            return owned(4, Path::new(&first).join(data));
        }
    }
    None
}
/// Filtro final por archivo. `busy` indica que su programa está abierto.
fn verdict(virt: &Path, rule: &Rule, age: u64, busy: bool) -> &'static str {
    let Some(name) = virt.file_name().and_then(|s| s.to_str()) else {
        return "Nombre no legible";
    };
    if guarded(virt) {
        return "Excluido por seguridad";
    }
    let low = name.to_lowercase();
    if rule.group == 0 && work_file(&low) {
        return "Archivo de trabajo";
    }
    if virt.starts_with("Microsoft/Windows/Explorer")
        && !((low.starts_with("thumbcache_") || low.starts_with("iconcache_"))
            && low.ends_with(".db"))
    {
        return "Excluido por seguridad";
    }
    if virt.starts_with("@Windows/Logs/CBS") && !low.starts_with("cbspersist_") {
        return "Registro actual";
    }
    if busy {
        // Con el programa abierto solo se aceptan bloques de caché antiguos.
        let hex = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit());
        let block = low.len() == 8
            && low.strip_prefix("f_").is_some_and(hex)
            && virt
                .parent()
                .is_some_and(|p| p.ends_with("Cache_Data") || p.ends_with("Cache"));
        let entry = low.len() == 40
            && hex(&low)
            && virt.parent().is_some_and(|p| p.ends_with("cache2/entries"));
        return if (block || entry) && age >= 7 {
            ""
        } else {
            "Programa abierto"
        };
    }
    if age < rule.days {
        return "Reciente";
    }
    ""
}

// ─────────────────────── Programas en uso ───────────────────────

/// Comprueba si otro proceso tiene abierto el archivo.
#[cfg(windows)]
pub fn locked(p: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    match fs::OpenOptions::new().read(true).share_mode(0).open(p) {
        Ok(_) => false,
        // Infracción de uso compartido, bloqueo o borrado pendiente.
        Err(e) => matches!(e.raw_os_error(), Some(32 | 33 | 5 | 303)),
    }
}
#[cfg(not(windows))]
pub fn locked(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n == "lockfile") && p.exists()
}
/// Pregunta a Windows si dejaría borrar el archivo, sin tocarlo. Pide permiso de
/// borrado y de escritura: lo segundo falla con programas y librerías en marcha.
#[cfg(windows)]
pub fn deletable(p: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    match fs::OpenOptions::new()
        .access_mode(0x0001_0000 | 0x2)
        .share_mode(7)
        .open(p)
    {
        Ok(_) => true,
        Err(e) => !matches!(e.raw_os_error(), Some(5 | 32 | 33 | 303)),
    }
}
#[cfg(not(windows))]
pub fn deletable(_: &Path) -> bool {
    true
}
#[cfg(windows)]
fn processes() -> HashSet<String> {
    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        exe: [u16; 260],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
        fn Process32FirstW(h: isize, e: *mut Entry) -> i32;
        fn Process32NextW(h: isize, e: *mut Entry) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    let mut set = HashSet::new();
    unsafe {
        let h = CreateToolhelp32Snapshot(2, 0);
        if h == -1 {
            return set;
        }
        let mut e: Entry = std::mem::zeroed();
        e.size = std::mem::size_of::<Entry>() as u32;
        let mut ok = Process32FirstW(h, &mut e);
        while ok != 0 {
            let n = e.exe.iter().position(|c| *c == 0).unwrap_or(260);
            set.insert(String::from_utf16_lossy(&e.exe[..n]).to_lowercase());
            ok = Process32NextW(h, &mut e);
        }
        CloseHandle(h);
    }
    set
}
#[cfg(not(windows))]
fn processes() -> HashSet<String> {
    HashSet::new()
}
/// Recuerda qué programas están abiertos durante una operación.
struct Busy {
    running: HashSet<String>,
    seen: Mutex<HashMap<PathBuf, bool>>,
}
impl Busy {
    fn new() -> Self {
        Self {
            running: processes(),
            seen: Mutex::default(),
        }
    }
    fn check(&self, places: &Places, owner: Option<&Path>) -> bool {
        let Some(owner) = owner else { return false };
        if let Some(v) = self.seen.lock().unwrap().get(owner) {
            return *v;
        }
        let v = self.probe(places, owner);
        self.seen.lock().unwrap().insert(owner.into(), v);
        v
    }
    fn probe(&self, places: &Places, owner: &Path) -> bool {
        if let Some((_, exe)) = CHROMIUM.iter().find(|(d, _)| owner == Path::new(d)) {
            if self.running.contains(*exe) {
                return true;
            }
        }
        if owner.starts_with(FIREFOX) {
            if self.running.contains("firefox.exe") {
                return true;
            }
            return places
                .real(&Path::new("@Roaming").join(owner).join("parent.lock"))
                .is_some_and(|p| p.exists() && locked(&p));
        }
        if let Some(app) = owner.file_name().and_then(|s| s.to_str()) {
            if self
                .running
                .contains(&format!("{}.exe", app.to_lowercase()))
            {
                return true;
            }
        }
        let Some(dir) = places.real(owner) else {
            return true;
        };
        [
            "lockfile",
            "Local Storage/leveldb/LOCK",
            "Default/Local Storage/leveldb/LOCK",
            "Session Storage/LOCK",
            "Cache/Cache_Data/data_0",
            "Default/Cache/Cache_Data/data_0",
            "GPUCache/data_0",
            "Default/GPUCache/data_0",
        ]
        .iter()
        .map(|f| dir.join(f))
        .any(|p| p.exists() && locked(&p))
    }
}

// ───────────────────────────── Análisis ─────────────────────────────

fn subdirs(p: &Path) -> Vec<String> {
    fs::read_dir(p)
        .map(|l| {
            l.flatten()
                .filter(|e| e.metadata().is_ok_and(|m| m.is_dir() && plain(&m)))
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default()
}
/// Lista de carpetas que se recorrerán para las categorías activas.
fn sources(places: &Places, mask: i32) -> Vec<PathBuf> {
    let on = |g: usize| mask & (1 << g) != 0;
    let mut out: Vec<PathBuf> = vec![];
    for (dir, group, _) in FIXED {
        if on(group) && (places.admin || !needs_admin(Path::new(dir))) {
            out.push(dir.into());
        }
    }
    let caches = |out: &mut Vec<PathBuf>, owner: &Path| {
        let Some(real) = places.real(owner) else {
            return;
        };
        for a in subdirs(&real) {
            if is_cache(Some(&a)) {
                out.push(owner.join(&a));
            } else {
                for b in CACHES {
                    if real.join(&a).join(b).is_dir() {
                        out.push(owner.join(&a).join(b));
                    }
                }
            }
        }
    };
    if on(1) {
        for (dir, _) in CHROMIUM {
            caches(&mut out, Path::new(dir));
        }
        let root = Path::new(FIREFOX);
        if let Some(real) = places.real(root) {
            for p in subdirs(&real) {
                for c in ["cache2", "startupCache"] {
                    out.push(root.join(&p).join(c));
                }
            }
        }
    }
    if on(4) {
        let root = Path::new("@Roaming");
        if let Some(real) = places.real(root) {
            let mut apps: Vec<PathBuf> = subdirs(&real).iter().map(|a| root.join(a)).collect();
            apps.push(root.join("Microsoft/Teams"));
            for app in apps {
                let Some(dir) = places.real(&app) else {
                    continue;
                };
                // Rasgos de un perfil de Chromium o Electron.
                if ["Local State", "Preferences", "Local Storage"]
                    .iter()
                    .any(|f| dir.join(f).exists())
                {
                    for c in CACHES {
                        out.push(app.join(c));
                    }
                }
            }
        }
        for app in subdirs(&places.local) {
            for data in ["EBWebView", "User Data", "htmlcache"] {
                caches(&mut out, &Path::new(&app).join(data));
            }
        }
    }
    if on(5) {
        for p in subdirs(&places.local.join("Packages")) {
            for c in ["TempState", "AC/INetCache"] {
                out.push(Path::new("Packages").join(&p).join(c));
            }
        }
    }
    out.retain(|v| {
        rule(v.join("x").as_path()).is_some_and(|r| on(r.group))
            && places.real(v).is_some_and(|p| p.exists())
    });
    out.sort();
    out.dedup();
    out
}
fn needs_admin(virt: &Path) -> bool {
    virt.starts_with("@Windows") || virt.starts_with("@Data")
}
/// Días desde el último cambio o, en Windows, desde que se creó si es posterior.
/// Los archivos recién extraídos suelen conservar una fecha de cambio antigua.
fn age(m: &fs::Metadata, date: SystemTime) -> u64 {
    #[cfg(windows)]
    let date = m.created().map_or(date, |c| c.max(date));
    #[cfg(not(windows))]
    let _ = m;
    date.elapsed().unwrap_or_default().as_secs() / 86400
}
/// Subcarpeta de Temp a la que pertenece un archivo. Se trata como un bloque.
fn unit(virt: &Path) -> Option<PathBuf> {
    for t in ["@Windows/Temp", "Temp"] {
        if let Ok(p) = virt.strip_prefix(t) {
            if p.components().count() > 1 {
                return Some(Path::new(t).join(p.iter().next()?));
            }
        }
    }
    None
}
fn original(rel: &Path) -> Option<&Path> {
    let batch = rel.iter().next()?.to_str()?;
    if batch.len() < 15 || !batch.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let path = rel.strip_prefix(batch).ok()?;
    if guarded(path) || needs_admin(path) || path == Path::new(BIN) {
        return None;
    }
    rule(path)?;
    Some(path)
}

struct Queue {
    jobs: Vec<(PathBuf, PathBuf)>,
    active: usize,
}
#[derive(Default)]
struct Part {
    rows: Vec<Item>,
    errors: usize,
}
/// Recorre las carpetas en paralelo. Usa los datos que ya da el listado del
/// directorio, sin volver a abrir cada archivo.
pub fn read(
    places: &Places,
    mask: i32,
    vault: bool,
    cancel: &AtomicBool,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Report {
    let mut res = Report::default();
    if !ordinary(&places.local) {
        res.errors = 1;
        return res;
    }
    let busy = Busy::new();
    let mut jobs = vec![];
    if vault {
        let store = places.local.join(STORE);
        if store.exists() {
            if ordinary(&store) {
                jobs.push((store, PathBuf::new()));
            } else {
                res.errors += 1;
            }
        }
    } else {
        for v in sources(places, mask) {
            let real = places.real(&v).unwrap();
            if ordinary(&real) {
                jobs.push((real, v));
            } else {
                res.errors += 1;
            }
        }
    }
    let queue = Mutex::new(Queue { jobs, active: 0 });
    let bell = Condvar::new();
    let count = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(2, |n| n.get())
        .clamp(2, 8);
    let work = || {
        let mut part = Part::default();
        loop {
            let (dir, virt) = {
                let mut q = queue.lock().unwrap();
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        bell.notify_all();
                        return part;
                    }
                    if let Some(j) = q.jobs.pop() {
                        q.active += 1;
                        break j;
                    }
                    if q.active == 0 {
                        bell.notify_all();
                        return part;
                    }
                    q = bell.wait(q).unwrap();
                }
            };
            let mut found = vec![];
            visit(
                places, vault, &busy, &dir, &virt, cancel, &count, progress, &mut part, &mut found,
            );
            let mut q = queue.lock().unwrap();
            q.active -= 1;
            q.jobs.append(&mut found);
            bell.notify_all();
        }
    };
    std::thread::scope(|s| {
        let list: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        for t in list {
            if let Ok(mut p) = t.join() {
                res.rows.append(&mut p.rows);
                res.errors += p.errors;
            } else {
                res.errors += 1;
            }
        }
    });
    res.stopped = cancel.load(Ordering::Relaxed);
    if !vault && !res.stopped {
        if mask & 4 != 0 && places.admin {
            single(places, Path::new("@Windows/MEMORY.DMP"), &mut res);
        }
        if mask & 128 != 0 {
            let (bytes, items) = bin_size();
            if items > 0 {
                res.rows.push(Item {
                    path: BIN.into(),
                    group: 7,
                    bytes,
                    date: SystemTime::now(),
                    eligible: true,
                    selected: false,
                    why: "",
                    direct: true,
                });
            }
        }
        protect_units(places, &mut res.rows);
    }
    res.rows
        .sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    res
}
fn single(places: &Places, virt: &Path, res: &mut Report) {
    let (Some(p), Some(r)) = (places.real(virt), rule(virt)) else {
        return;
    };
    if let Ok(m) = fs::symlink_metadata(p) {
        if let Some(i) = item(virt, virt, &m, &r, false, false) {
            res.rows.push(i);
        }
    }
}
fn item(
    path: &Path,
    src: &Path,
    m: &fs::Metadata,
    r: &Rule,
    vault: bool,
    busy: bool,
) -> Option<Item> {
    let date = m.modified().ok()?;
    let mut why = if vault {
        ""
    } else {
        verdict(src, r, age(m, date), busy)
    };
    if why.is_empty() && m.permissions().readonly() {
        why = "Solo lectura";
    }
    Some(Item {
        path: path.into(),
        group: r.group,
        bytes: m.len(),
        date,
        eligible: why.is_empty(),
        selected: false,
        why,
        direct: needs_admin(src),
    })
}
#[allow(clippy::too_many_arguments)]
fn visit(
    places: &Places,
    vault: bool,
    busy: &Busy,
    dir: &Path,
    virt: &Path,
    cancel: &AtomicBool,
    count: &AtomicUsize,
    progress: &(dyn Fn(usize, usize) + Sync),
    part: &mut Part,
    found: &mut Vec<(PathBuf, PathBuf)>,
) {
    let list = match fs::read_dir(dir) {
        Ok(l) => l,
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                part.errors += 1;
            }
            return;
        }
    };
    if let Some(r) = rule(virt) {
        progress(r.group, count.load(Ordering::Relaxed));
    }
    for e in list {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let Ok(e) = e else {
            part.errors += 1;
            continue;
        };
        let m = match e.metadata() {
            Ok(m) => m,
            Err(e) => {
                part.errors += usize::from(e.kind() != io::ErrorKind::NotFound);
                continue;
            }
        };
        if !plain(&m) {
            continue;
        }
        let path = virt.join(e.file_name());
        if m.is_dir() {
            found.push((e.path(), path));
            continue;
        }
        if !m.is_file() {
            continue;
        }
        let src = if vault {
            match original(&path) {
                Some(p) => p,
                None => {
                    part.errors += 1;
                    continue;
                }
            }
        } else {
            &path
        };
        let Some(r) = rule(src) else { continue };
        let open = !vault && busy.check(places, r.owner.as_deref());
        let Some(mut i) = item(&path, src, &m, &r, vault, open) else {
            part.errors += 1;
            continue;
        };
        if !vault
            && i.eligible
            && (places.refused.lock().unwrap().contains(&path) || !deletable(&e.path()))
        {
            i.eligible = false;
            i.why = "En uso o protegido por Windows";
        }
        let g = i.group;
        part.rows.push(i);
        let n = count.fetch_add(1, Ordering::Relaxed) + 1;
        if n % 256 == 0 {
            progress(g, n);
        }
    }
}
/// Una subcarpeta de Temp es apta entera o no lo es: basta un archivo reciente,
/// de trabajo o en uso para conservarla completa.
fn protect_units(places: &Places, rows: &mut [Item]) {
    let mut keep: HashMap<PathBuf, &'static str> = HashMap::new();
    for r in rows.iter().filter(|r| r.group == 0) {
        let Some(u) = unit(&r.path) else { continue };
        if keep.contains_key(&u) {
            continue;
        }
        if !r.eligible {
            keep.insert(u, r.why);
            continue;
        }
        let ext = r
            .path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let probe = matches!(
            ext.as_str(),
            "exe" | "dll" | "node" | "pyd" | "asar" | "pak" | "db" | "lock" | "log" | "sqlite"
        );
        if probe && places.real(&r.path).is_some_and(|p| locked(&p)) {
            keep.insert(u, "En uso");
        }
    }
    for r in rows.iter_mut().filter(|r| r.group == 0 && r.eligible) {
        if let Some(why) = unit(&r.path).and_then(|u| keep.get(&u).copied()) {
            r.eligible = false;
            r.why = why;
        }
    }
}

// ───────────────────────────── Papelera ─────────────────────────────

#[cfg(windows)]
fn bin_size() -> (u64, u64) {
    #[repr(C)]
    struct Info {
        size: u32,
        bytes: i64,
        items: i64,
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHQueryRecycleBinW(root: *const u16, info: *mut Info) -> i32;
    }
    let mut i = Info {
        size: std::mem::size_of::<Info>() as u32,
        bytes: 0,
        items: 0,
    };
    if unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut i) } != 0 {
        return (0, 0);
    }
    (i.bytes.max(0) as u64, i.items.max(0) as u64)
}
#[cfg(windows)]
fn bin_empty() -> io::Result<()> {
    #[link(name = "shell32")]
    extern "system" {
        fn SHEmptyRecycleBinW(hwnd: isize, root: *const u16, flags: u32) -> i32;
    }
    // Sin confirmación, progreso ni sonido: la confirmación la pide RustClean.
    let hr = unsafe { SHEmptyRecycleBinW(0, std::ptr::null(), 7) };
    if hr == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Windows no vació la papelera (0x{hr:08X})"
        )))
    }
}
#[cfg(not(windows))]
fn bin_size() -> (u64, u64) {
    (0, 0)
}
#[cfg(not(windows))]
fn bin_empty() -> io::Result<()> {
    Err(io::Error::other("Solo disponible en Windows"))
}

// ───────────────────────────── Cambios ─────────────────────────────

/// Convierte a UTF-16 con prefijo de ruta larga.
#[cfg(windows)]
pub fn wide(p: &Path) -> Vec<u16> {
    let s = p.to_string_lossy();
    if s.contains('\u{FFFD}') {
        use std::os::windows::ffi::OsStrExt;
        return p.as_os_str().encode_wide().chain([0]).collect();
    }
    let s = s.replace('/', "\\");
    let s = if s.starts_with("\\\\") {
        s
    } else {
        format!("\\\\?\\{s}")
    };
    s.encode_utf16().chain([0]).collect()
}
#[cfg(windows)]
fn exclusive(src: &Path, dst: &Path) -> io::Result<()> {
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileW(a: *const u16, b: *const u16) -> i32;
    }
    let (a, b) = (wide(src), wide(dst));
    if unsafe { MoveFileW(a.as_ptr(), b.as_ptr()) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
#[cfg(target_os = "linux")]
fn exclusive(src: &Path, dst: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let a = CString::new(src.as_os_str().as_bytes())?;
    let b = CString::new(dst.as_os_str().as_bytes())?;
    if unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            a.as_ptr(),
            libc::AT_FDCWD,
            b.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    } != 0
    {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
pub fn batch() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .to_string()
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    /// Mover a cuarentena.
    Store = 1,
    /// Devolver a su sitio.
    Restore = 2,
    /// Borrar de la cuarentena.
    Purge = 3,
    /// Borrar directamente del origen y liberar espacio.
    Delete = 5,
}
/// Aplica una operación a varios archivos y ordena las carpetas al terminar.
pub struct Job<'a> {
    places: &'a Places,
    op: Op,
    batch: String,
    busy: Busy,
    safe: HashSet<PathBuf>,
    touched: HashSet<PathBuf>,
}
impl<'a> Job<'a> {
    pub fn new(places: &'a Places, op: Op) -> Self {
        Self {
            places,
            op,
            batch: batch(),
            busy: Busy::new(),
            safe: HashSet::new(),
            touched: HashSet::new(),
        }
    }
    /// Comprueba una vez por carpeta que toda la ruta es normal, sin enlaces.
    fn sound(&mut self, dir: &Path) -> bool {
        if self.safe.contains(dir) {
            return true;
        }
        let ok = ordinary(dir);
        if ok {
            self.safe.insert(dir.into());
        }
        ok
    }
    pub fn apply(&mut self, r: &Item) -> io::Result<()> {
        let res = self.change(r);
        if let Err(e) = &res {
            if matches!(self.op, Op::Store | Op::Delete)
                && matches!(e.raw_os_error(), Some(5 | 32 | 33 | 303))
            {
                self.places.refused.lock().unwrap().insert(r.path.clone());
            }
        }
        res
    }
    fn change(&mut self, r: &Item) -> io::Result<()> {
        let reject = || io::Error::other("Ruta o archivo no válido");
        if !r.eligible || !r.selected {
            return Err(reject());
        }
        let from_vault = matches!(self.op, Op::Restore | Op::Purge);
        if r.direct && self.op != Op::Delete {
            return Err(io::Error::other("Solo admite eliminación directa"));
        }
        if r.path == Path::new(BIN) {
            return if from_vault {
                Err(reject())
            } else {
                bin_empty()
            };
        }
        let store = self.places.local.join(STORE);
        let rel = if from_vault {
            original(&r.path).ok_or_else(reject)?
        } else {
            &r.path
        };
        let home = self.places.real(rel).ok_or_else(reject)?;
        let src = if from_vault {
            if !r
                .path
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
            {
                return Err(reject());
            }
            store.join(&r.path)
        } else {
            home.clone()
        };
        let rule = rule(rel).ok_or_else(reject)?;
        let parent = src.parent().ok_or_else(reject)?.to_owned();
        if !self.sound(&parent) {
            return Err(reject());
        }
        let m = fs::symlink_metadata(&src)?;
        if !plain(&m)
            || !m.is_file()
            || m.permissions().readonly()
            || m.len() != r.bytes
            || m.modified()? != r.date
        {
            return Err(io::Error::other("El archivo ha cambiado desde el análisis"));
        }
        if !from_vault {
            let open = self.busy.check(self.places, rule.owner.as_deref());
            let why = verdict(rel, &rule, age(&m, r.date), open);
            if !why.is_empty() {
                return Err(io::Error::other(why));
            }
        }
        match self.op {
            Op::Purge | Op::Delete => fs::remove_file(&src)?,
            Op::Store | Op::Restore => {
                let (root, dst) = if self.op == Op::Store {
                    (
                        self.places.local.clone(),
                        store.join(&self.batch).join(&r.path),
                    )
                } else {
                    (
                        self.places.root_of(rel).ok_or_else(reject)?.to_owned(),
                        home,
                    )
                };
                self.prepare(&root, dst.parent().ok_or_else(reject)?)?;
                exclusive(&src, &dst)?;
            }
        }
        // Solo se retiran carpetas vacías de Temp o de la propia cuarentena.
        if from_vault || unit(rel).is_some() {
            self.touched.insert(parent);
        }
        Ok(())
    }
    /// Crea la carpeta de destino paso a paso, rechazando enlaces.
    fn prepare(&mut self, root: &Path, dir: &Path) -> io::Result<()> {
        if self.safe.contains(dir) && dir.is_dir() {
            return Ok(());
        }
        let bad = || io::Error::other("Carpeta de destino no válida");
        let mut p = root.to_owned();
        for part in dir.strip_prefix(root).map_err(|_| bad())?.iter() {
            p.push(part);
            if !p.try_exists()? {
                fs::create_dir(&p)?;
            }
            let m = fs::symlink_metadata(&p)?;
            if !plain(&m) || !m.is_dir() {
                return Err(bad());
            }
        }
        if !self.sound(dir) {
            return Err(bad());
        }
        Ok(())
    }
    /// Retira las carpetas que han quedado vacías.
    pub fn finish(self) {
        let mut stops = vec![
            self.places.local.join(STORE),
            self.places.local.join("Temp"),
        ];
        if let Some(p) = self.places.real(Path::new("@Windows/Temp")) {
            stops.push(p);
        }
        for dir in &self.touched {
            let mut d = dir.as_path();
            while stops.iter().any(|s| d.starts_with(s) && d != s) {
                // remove_dir solo borra carpetas vacías.
                if fs::remove_dir(d).is_err() {
                    break;
                }
                let Some(up) = d.parent() else { break };
                d = up;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    struct Sandbox(PathBuf, Places);
    impl Sandbox {
        fn new() -> Self {
            static N: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "rc-test-{}-{}-{}",
                std::process::id(),
                batch(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(dir.join("Local")).unwrap();
            let roots = [
                ("@Roaming", "Roaming"),
                ("@Low", "LocalLow"),
                ("@Home", "Home"),
                ("@Windows", "Windows"),
                ("@Data", "ProgramData"),
            ]
            .map(|(t, d)| (t, dir.join(d)))
            .to_vec();
            let p = Places {
                local: dir.join("Local"),
                roots,
                admin: true,
                refused: Default::default(),
            };
            Self(dir, p)
        }
        fn put(&self, virt: &str, days: u64) -> PathBuf {
            let p = self.1.real(Path::new(virt)).unwrap();
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            let f = fs::File::create(&p).unwrap();
            f.set_len(65536).unwrap();
            let t = SystemTime::now() - Duration::from_secs(days * 86400 + 60);
            let times = fs::FileTimes::new().set_modified(t);
            #[cfg(windows)]
            let times = std::os::windows::fs::FileTimesExt::set_created(times, t);
            f.set_times(times).unwrap();
            p
        }
        fn mask(&self, m: i32, v: bool) -> Report {
            read(&self.1, m, v, &AtomicBool::new(false), &|_, _| {})
        }
        fn scan(&self, v: bool) -> Report {
            self.mask(127, v)
        }
        fn pick(&self, v: bool) -> Item {
            let mut i = self.scan(v).rows.remove(0);
            i.selected = true;
            i
        }
        fn run(&self, op: Op, i: &Item) -> io::Result<()> {
            let mut j = Job::new(&self.1, op);
            let r = j.apply(i);
            j.finish();
            r
        }
        fn ok(&self, virt: &str) -> bool {
            self.scan(false)
                .rows
                .iter()
                .any(|r| r.path == Path::new(virt) && r.eligible)
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn protects_recent_and_work_files() {
        let d = Sandbox::new();
        d.put("Temp/live.tmp", 1);
        for p in ["Temp/avolites.tmp", "Temp/gira.d4z", "Temp/project.show"] {
            d.put(p, 40);
        }
        let r = d.scan(false);
        assert_eq!(r.rows.len(), 4);
        assert!(r.rows.iter().all(|i| !i.eligible && !i.why.is_empty()));
    }
    #[test]
    fn temp_folder_is_all_or_nothing() {
        let d = Sandbox::new();
        d.put("Temp/old/a.dll", 30);
        d.put("Temp/old/sub/b.txt", 30);
        d.put("Temp/mixed/a.bin", 30);
        d.put("Temp/mixed/now.log", 0);
        d.put("Temp/mail/a.txt", 30);
        d.put("Temp/mail/bolo.d4z", 30);
        assert!(d.ok("Temp/old/a.dll") && d.ok("Temp/old/sub/b.txt"));
        assert!(!d.ok("Temp/mixed/a.bin") && !d.ok("Temp/mail/a.txt"));
    }
    #[test]
    fn categories_and_mask() {
        let d = Sandbox::new();
        let list = [
            "Temp/a.tmp",
            "Microsoft/Edge/User Data/Profile 2/Cache/Cache_Data/f_012345",
            "CrashDumps/app.dmp",
            "NVIDIA/GLCache/a.bin",
            "@Roaming/discord/Code Cache/js/x",
            "Microsoft/Windows/INetCache/IE/a.js",
            "npm-cache/_cacache/content/x",
        ];
        for p in list {
            d.put(p, 31);
        }
        d.put("@Roaming/discord/Preferences", 1);
        let r = d.scan(false);
        assert_eq!(r.rows.len(), 7, "{:?}", r.rows);
        assert!(r.rows.iter().all(|i| i.eligible && !i.selected));
        for (g, p) in list.iter().enumerate() {
            let r = d.mask(1 << g, false);
            assert_eq!(r.rows.len(), 1, "{p}");
            assert_eq!((r.rows[0].group, &*r.rows[0].path), (g, Path::new(p)));
        }
    }
    #[test]
    fn never_offers_personal_data() {
        let d = Sandbox::new();
        for p in [
            "Google/Chrome/User Data/Default/History",
            "Google/Chrome/User Data/Default/Login Data",
            "Google/Chrome/User Data/Default/Network/Cookies",
            "Google/Chrome/User Data/Default/IndexedDB/x/1",
            "Mozilla/Firefox/Profiles/ab/places.sqlite",
            "@Roaming/discord/Local Storage/leveldb/1.ldb",
            "@Roaming/Avolites/Cache/x",
            "@Roaming/Cualquiera/Cache/sin-perfil",
            "Microsoft/Windows/Explorer/otros.dat",
            "@Windows/System32/a.dll",
            "@Windows/Logs/CBS/CBS.log",
            "Packages/App/LocalState/datos.db",
            "Documentos/a.tmp",
        ] {
            d.put(p, 400);
        }
        let r = d.scan(false);
        assert!(r.rows.iter().all(|i| !i.eligible), "{:?}", r.rows);
    }
    #[test]
    fn open_program_protects_its_cache() {
        let d = Sandbox::new();
        let u = "BraveSoftware/Brave-Browser/User Data";
        d.put(&format!("{u}/Default/Cache/Cache_Data/index"), 0);
        d.put(&format!("{u}/Default/Cache/Cache_Data/f_00000a"), 20);
        assert_eq!(d.scan(false).rows.iter().filter(|r| r.eligible).count(), 2);
        let i = {
            let mut r = d.scan(false).rows;
            r.retain(|r| r.path.ends_with("index"));
            r[0].selected = true;
            r.remove(0)
        };
        let lock = d.put(&format!("{u}/lockfile"), 0);
        #[cfg(windows)]
        let hold = {
            use std::os::windows::fs::OpenOptionsExt;
            fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&lock)
                .unwrap()
        };
        let r = d.scan(false);
        let ok: Vec<_> = r.rows.iter().filter(|r| r.eligible).collect();
        assert_eq!(ok.len(), 1);
        assert!(ok[0].path.ends_with("f_00000a"));
        // Abierto después del análisis: tampoco se toca.
        assert!(d.run(Op::Delete, &i).is_err());
        #[cfg(windows)]
        drop(hold);
        let _ = lock;
    }
    #[test]
    fn age_limits() {
        let v = |p: &str, a| verdict(Path::new(p), &rule(Path::new(p)).unwrap(), a, false);
        assert_eq!(v("CrashDumps/test.dmp", 13), "Reciente");
        assert_eq!(v("CrashDumps/test.dmp", 14), "");
        assert_eq!(v("D3DSCache/x/test.val", 13), "Reciente");
        assert!(rule(Path::new("Chrome/Cookies")).is_none());
        assert!(rule(Path::new("Tempo/x")).is_none());
        assert!(rule(Path::new("@Windows/System32/x")).is_none());
    }
    #[test]
    fn restore_roundtrip_all_roots() {
        for p in [
            "Temp/test.tmp",
            "Temp/carpeta/uno.txt",
            "@Low/NVIDIA/PerDriverVersion/DXCache/a.nvph",
        ] {
            let d = Sandbox::new();
            let real = d.put(p, 20);
            d.run(Op::Store, &d.pick(false)).unwrap();
            assert!(!real.exists() && d.scan(false).rows.is_empty());
            assert_eq!(d.scan(true).rows.len(), 1);
            d.run(Op::Restore, &d.pick(true)).unwrap();
            assert!(real.exists());
            assert_eq!(d.pick(false).bytes, 65536);
            // La cuarentena no deja carpetas vacías.
            let q = d.1.local.join(STORE);
            assert_eq!(fs::read_dir(q).unwrap().count(), 0);
        }
    }
    #[test]
    fn direct_delete_frees_and_tidies() {
        let d = Sandbox::new();
        let p = d.put("Temp/viejo/dentro/a.txt", 9);
        d.run(Op::Delete, &d.pick(false)).unwrap();
        assert!(!p.exists());
        assert!(!d.1.local.join("Temp/viejo").exists());
        assert!(d.1.local.join("Temp").exists());
        assert!(d.scan(true).rows.is_empty());
    }
    #[test]
    fn system_files_are_never_quarantined() {
        let d = Sandbox::new();
        let p = d.put("@Windows/SoftwareDistribution/Download/a.cab", 30);
        let i = d.pick(false);
        assert!(i.direct);
        assert!(d.run(Op::Store, &i).is_err() && p.exists());
        // Un archivo colocado a mano en la cuarentena no vuelve a Windows.
        let q =
            d.1.local
                .join(STORE)
                .join("123456789012345678/@Windows/Temp");
        fs::create_dir_all(&q).unwrap();
        fs::write(q.join("mal.exe"), b"x").unwrap();
        assert!(d.scan(true).rows.is_empty());
        d.run(Op::Delete, &i).unwrap();
        assert!(!p.exists());
    }
    #[test]
    fn without_admin_skips_system() {
        let mut d = Sandbox::new();
        d.put("@Windows/Temp/a.tmp", 30);
        assert_eq!(d.scan(false).rows.len(), 1);
        d.1.admin = false;
        assert!(d.scan(false).rows.is_empty());
    }
    #[test]
    fn reads_quarantine_from_0_4() {
        let d = Sandbox::new();
        let q = d.1.local.join(STORE).join("1766000000000000000/Temp");
        fs::create_dir_all(&q).unwrap();
        fs::write(q.join("viejo.tmp"), b"hola").unwrap();
        d.run(Op::Restore, &d.pick(true)).unwrap();
        assert!(d.1.local.join("Temp/viejo.tmp").exists());
    }
    #[test]
    fn conflicts_keep_both() {
        let d = Sandbox::new();
        d.put("Temp/test.tmp", 9);
        d.run(Op::Store, &d.pick(false)).unwrap();
        d.put("Temp/test.tmp", 0);
        assert!(d.run(Op::Restore, &d.pick(true)).is_err());
        assert!(d.1.local.join("Temp/test.tmp").exists());
        assert_eq!(d.scan(true).rows.len(), 1);
    }
    #[test]
    fn reject_changed_or_unselected() {
        let d = Sandbox::new();
        d.put("Temp/test.tmp", 9);
        let i = d.pick(false);
        assert!(d.run(Op::Store, &d.scan(false).rows[0]).is_err());
        d.put("Temp/test.tmp", 0);
        assert!(d.run(Op::Store, &i).is_err());
        assert!(d.run(Op::Delete, &i).is_err());
        assert!(d.scan(true).rows.is_empty());
    }
    #[test]
    fn purge_vault_only() {
        let d = Sandbox::new();
        d.put("Temp/test.tmp", 8);
        let r = d.pick(false);
        assert!(d.run(Op::Purge, &r).is_err());
        d.run(Op::Store, &r).unwrap();
        d.run(Op::Purge, &d.pick(true)).unwrap();
        assert!(d.scan(true).rows.is_empty());
    }
    #[test]
    fn cancellation() {
        let d = Sandbox::new();
        d.put("Temp/a.tmp", 10);
        let r = read(&d.1, 127, false, &AtomicBool::new(true), &|_, _| {});
        assert!(r.stopped && r.rows.is_empty());
    }
    #[test]
    fn refused_files_are_not_offered_again() {
        let d = Sandbox::new();
        d.put("CrashDumps/a.dmp", 30);
        d.put("CrashDumps/b.dmp", 30);
        d.1.refused
            .lock()
            .unwrap()
            .insert("CrashDumps/a.dmp".into());
        assert!(!d.ok("CrashDumps/a.dmp") && d.ok("CrashDumps/b.dmp"));
    }
    #[cfg(windows)]
    #[test]
    fn open_files_are_not_offered() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = Sandbox::new();
        let p = d.put("CrashDumps/a.dmp", 30);
        let i = d.pick(false);
        let hold = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&p)
            .unwrap();
        assert!(!d.ok("CrashDumps/a.dmp"));
        // Abierto entre el análisis y la limpieza: se rechaza y se recuerda.
        assert!(d.run(Op::Delete, &i).is_err() && p.exists());
        drop(hold);
        assert!(!d.ok("CrashDumps/a.dmp"));
    }
    #[cfg(windows)]
    #[test]
    fn fresh_extraction_is_recent() {
        // Fecha de cambio antigua pero creado ahora mismo.
        let d = Sandbox::new();
        let p = d.1.local.join("Temp/extraido.bin");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        let f = fs::File::create(&p).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(900 * 86400))
            .unwrap();
        let m = f.metadata().unwrap();
        if m.created().unwrap() <= m.modified().unwrap() {
            // Wine no conserva la fecha de creación: solo tiene sentido en Windows.
            println!("OMITIDA: el sistema no guarda la fecha de creación");
            return;
        }
        drop(f);
        assert!(!d.ok("Temp/extraido.bin"));
    }
    #[cfg(unix)]
    #[test]
    fn no_link_traversal() {
        let d = Sandbox::new();
        let out = Sandbox::new();
        out.put("Temp/else.tmp", 33);
        std::os::unix::fs::symlink(out.1.local.join("Temp"), d.1.local.join("Temp")).unwrap();
        assert!(d.scan(false).rows.is_empty());
        d.put("CrashDumps/test.dmp", 31);
        std::os::unix::fs::symlink(&out.0, d.1.local.join("RustClean")).unwrap();
        assert!(d.run(Op::Store, &d.pick(false)).is_err());
    }
    /// Medida de velocidad: `cargo test --release -- --ignored speed --nocapture`
    #[test]
    #[ignore]
    fn speed() {
        let d = Sandbox::new();
        for i in 0..40000 {
            let p =
                d.1.local
                    .join(format!("Temp/d{}/s{}/f{i}.bin", i % 200, i % 7));
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, b"x").unwrap();
        }
        let t = std::time::Instant::now();
        let r = d.scan(false);
        println!("{} archivos en {:?}", r.rows.len(), t.elapsed());
    }
}
