//! Programas, actualizaciones, inicio, discos y búsqueda de archivos.
use crate::{chrome, finder, lang::tr};
use std::{path::PathBuf, process::Command, sync::atomic::AtomicBool};

/// Lo que hace el botón de cada fila.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    None,
    /// Identificador de WinGet.
    Update(String),
    /// Programa, parámetros y clave de registro que debe desaparecer.
    Uninstall {
        file: String,
        params: String,
        machine: bool,
        key: String,
    },
    /// Interruptor de inicio: el mismo que usa el Administrador de tareas.
    Startup {
        machine: bool,
        list: &'static str,
        value: String,
        enable: bool,
    },
    /// A la papelera. `keep` es la copia idéntica que se conserva.
    Recycle {
        path: PathBuf,
        keep: Option<PathBuf>,
    },
    /// Copia de Chrome: carpeta entera y archivo que la identifica.
    /// `data`: es un perfil, con datos de una persona o de una app.
    Chrome { dir: PathBuf, proof: PathBuf, data: bool },
    /// Volver a abrir RustClean como administrador en esta misma página.
    Elevate,
    /// Unidad («C:») que optimiza la herramienta de Windows.
    Optimize(String),
    /// Punto de restauración del sistema.
    RestorePoint,
}
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub detail: String,
    pub button: &'static str,
    pub act: Act,
    pub used: i32,
    pub bytes: u64,
    /// Lo que enseña «Mostrar» cuando la fila no se puede quitar.
    pub place: Option<PathBuf>,
    /// Interruptor de inicio: activado o no. Da color a la fila.
    pub on: Option<bool>,
    /// Dónde puede estar su icono, por orden de preferencia.
    pub sources: Vec<(String, i32)>,
    pub icon: Option<crate::Pixels>,
    /// Entra en «Quitar antiguas».
    pub stale: bool,
}
impl Entry {
    fn new(name: String, detail: String, button: &'static str, act: Act) -> Self {
        Self {
            name: name.trim().into(),
            detail: detail.trim().into(),
            button,
            act,
            used: -1,
            bytes: 0,
            place: None,
            stale: false,
            on: None,
            sources: vec![],
            icon: None,
        }
    }
    /// Archivo que se puede mostrar en su carpeta.
    pub fn file(&self) -> Option<&PathBuf> {
        match &self.act {
            Act::Recycle { path, .. } => Some(path),
            Act::Chrome { dir, .. } => Some(dir),
            _ => self.place.as_ref(),
        }
    }
}
/// Fila sin pantalla, solo para confirmar y ejecutar.
pub fn restore_point() -> Entry {
    Entry::new(tr("Punto de restauración").into(), String::new(), "", Act::RestorePoint)
}
/// Página en la que se abre: «--pagina=12».
pub const PAGE: &str = "--pagina=";
pub type List = Result<Vec<Entry>, String>;

/// Separa el programa de sus parámetros en una orden de desinstalación.
#[cfg(any(windows, test))]
fn split_command(cmd: &str) -> Option<(String, String)> {
    let cmd = cmd.trim();
    if let Some(rest) = cmd.strip_prefix('"') {
        let (file, params) = rest.split_once('"')?;
        return (!file.is_empty()).then(|| (file.into(), params.trim().into()));
    }
    let low = cmd.to_ascii_lowercase();
    let mut from = 0;
    let mut options = vec![];
    while let Some(i) = low[from..].find(".exe") {
        let end = from + i + 4;
        if low[end..].is_empty() || low[end..].starts_with([' ', '\t', '/']) {
            options.push((cmd[..end].to_string(), cmd[end..].trim().to_string()));
        }
        from = end;
    }
    // Sin comillas puede haber varias lecturas: vale la que existe en el disco.
    if let Some(i) = options.iter().position(|o| PathBuf::from(&o.0).is_file()) {
        return Some(options.swap_remove(i));
    }
    if !options.is_empty() {
        return Some(options.swap_remove(0));
    }
    let (file, params) = cmd.split_once(' ').unwrap_or((cmd, ""));
    (!file.is_empty()).then(|| (file.into(), params.trim().into()))
}
/// Los paquetes MSI suelen registrar /I (modificar): se pide /X (desinstalar).
#[cfg(any(windows, test))]
fn uninstall_command(cmd: &str, msi: bool, key: &str) -> Option<(String, String)> {
    let guid = key.len() == 38 && key.starts_with('{') && key.ends_with('}');
    if msi && guid {
        return Some(("msiexec.exe".into(), format!("/X{key}")));
    }
    split_command(cmd)
}
/// Icono registrado: «C:\\App\\app.exe,0», con o sin comillas ni número.
#[cfg(any(windows, test))]
fn icon_source(s: &str) -> Option<(String, i32)> {
    let s = s.trim();
    let (path, index) = match s.rsplit_once(',') {
        Some((p, n)) if n.trim().parse::<i32>().is_ok() => (p, n.trim().parse().unwrap_or(0)),
        _ => (s, 0),
    };
    let path = path.trim().trim_matches('"').trim();
    // Una carpeta de red apagada dejaría la búsqueda esperando.
    (!path.is_empty() && !path.starts_with("\\\\")).then(|| (path.into(), index))
}
/// Windows Installer guarda sus productos con el GUID desordenado a su manera.
#[cfg(any(windows, test))]
fn packed(guid: &str) -> Option<String> {
    let h: Vec<char> = guid.chars().filter(char::is_ascii_hexdigit).collect();
    if h.len() != 32 || guid.len() != 38 {
        return None;
    }
    let mut out = String::new();
    let mut at = 0;
    for n in [8, 4, 4, 2, 2, 2, 2, 2, 2, 2, 2] {
        out.extend(h[at..at + n].iter().rev());
        at += n;
    }
    Some(out)
}
/// Programa principal de una carpeta: el que se llama como la aplicación.
#[cfg(any(windows, test))]
fn main_exe(dir: &std::path::Path, name: &str) -> Option<String> {
    let flat = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let name = flat(name);
    let mut best: Option<(usize, String)> = None;
    for e in std::fs::read_dir(dir).ok()?.flatten().take(400) {
        let p = e.path();
        if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
            continue;
        }
        let stem = flat(&p.file_stem()?.to_string_lossy());
        if stem.len() >= 3 && name.contains(&stem) && best.as_ref().is_none_or(|b| stem.len() > b.0) {
            best = Some((stem.len(), p.display().to_string()));
        }
    }
    best.map(|b| b.1)
}
/// Carga los iconos de la lista. Va aparte porque lee un archivo por programa.
pub fn load_icons(list: &mut [Entry], side: u32, cancel: &AtomicBool) {
    for e in list {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        #[cfg(windows)]
        {
            e.icon = e.sources.iter().find_map(|(p, i)| crate::win::icon(p, *i, side));
        }
        #[cfg(not(windows))]
        let _ = (&e.sources, side);
    }
}
/// Primer byte par: activado. Impar: desactivado.
#[cfg(any(windows, test))]
fn approved(data: Option<&[u8]>) -> bool {
    data.and_then(|d| d.first()).is_none_or(|b| b % 2 == 0)
}
#[cfg(any(windows, test))]
fn approval(enable: bool, time: u64) -> [u8; 12] {
    let mut d = [0u8; 12];
    d[0] = if enable { 2 } else { 3 };
    if !enable {
        d[4..].copy_from_slice(&time.to_le_bytes());
    }
    d
}
/// Versión real del programa. Fuera de Windows no se puede leer.
fn exe_version(p: &std::path::Path) -> Option<chrome::Version> {
    #[cfg(windows)]
    return crate::win::version(p);
    #[cfg(not(windows))]
    {
        let _ = p;
        None
    }
}
fn spots() -> Option<chrome::Spots> {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_dir());
    let mut apps: Vec<_> = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|n| var(n))
        .collect();
    apps.sort();
    apps.dedup();
    let home = var("USERPROFILE").or_else(|| var("HOME"))?;
    Some(chrome::Spots {
        local: var("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData").join("Local")),
        roaming: var("APPDATA").unwrap_or_else(|| home.join("AppData").join("Roaming")),
        home,
        apps,
    })
}
/// Copias de Chrome. Con `deep` se miran además las carpetas personales.
pub fn chromes(deep: bool, cancel: &AtomicBool) -> List {
    let spots = spots().ok_or_else(|| tr("No se encontraron las carpetas personales.").to_string())?;
    let mut list = if deep {
        chrome::loose(&finder::folders(), &exe_version, cancel)
    } else {
        chrome::quick(&spots, &exe_version, cancel)
    };
    chrome::weigh(&mut list, cancel);
    chrome::sort(&mut list);
    Ok(list
        .into_iter()
        .map(|f| {
            use chrome::Kind;
            // Las carpetas de programas solo las cambia un administrador.
            let shut = f.spare() && spots.apps.iter().any(|a| f.dir.starts_with(a)) && !admin();
            let what = match f.kind {
                Kind::Main => tr("Tu Chrome").to_string(),
                Kind::Old => tr("Versión vieja de Chrome").into(),
                Kind::Aside => tr("Chrome viejo escondido").into(),
                Kind::OldData => tr("Datos del Chrome viejo").into(),
                Kind::Other => tr("Otra edición de Chrome").into(),
                Kind::Window => tf!(
                    "Ventana propia de {}",
                    "Private window of {}",
                    f.dir.strip_prefix(&spots.local).or(f.dir.strip_prefix(&spots.roaming)).unwrap_or(&f.dir).display()
                ),
                _ if f.headless => tr("Chrome sin ventana").into(),
                _ => tr("Chrome oculto").into(),
            };
            let why = match f.kind {
                Kind::Main => tr("es el que usas, no se toca").to_string(),
                _ if shut => tr("hace falta permiso de administrador").into(),
                _ if f.busy && f.spare() => tr("abierto ahora, ciérralo para quitarlo").into(),
                Kind::Old => tr("quedó de una actualización").into(),
                Kind::Aside => tr("carpeta renombrada, Windows ya no lo usa").into(),
                Kind::OldData => tr("puede tener marcadores y contraseñas").into(),
                Kind::Window => match f.used.map(|t| t.elapsed().unwrap_or_default().as_secs() / 86400) {
                    Some(0) => tr("usada hoy").into(),
                    Some(1) => tr("usada hace 1 día").into(),
                    Some(d) => tf!("usada hace {d} días", "used {d} days ago"),
                    None => tr("perfil de una app").into(),
                },
                Kind::Other => tr("quítala desde Desinstalador").into(),
                Kind::Tool(t) if f.stale => tf!("de {t}, hay otra más nueva", "from {t}, there is a newer one"),
                Kind::Tool(t) => tf!("de {t}, puede hacerle falta", "from {t}, it may still need it"),
                Kind::Loose => tr("descargado suelto").into(),
            };
            let act = if shut {
                Act::Elevate
            } else if f.removable() {
                Act::Chrome { dir: f.dir.clone(), proof: f.proof.clone(), data: matches!(f.kind, Kind::OldData | Kind::Window) }
            } else {
                Act::None
            };
            let button = match act {
                Act::None => "",
                Act::Elevate => tr("Dar permiso"),
                _ => tr("A la papelera"),
            };
            let mut e = Entry::new(
                format!("{what}  {}", chrome::show(&f.version)),
                format!("{}  ·  {why}  ·  {}", super::size(f.bytes), middle(&f.dir, 58)),
                button,
                act,
            );
            e.stale = f.stale && matches!(e.act, Act::Chrome { .. });
            // Solo suma lo que se puede recuperar.
            e.bytes = if e.act == Act::None { 0 } else { f.bytes };
            e.place = Some(f.dir);
            e
        })
        .collect())
}
/// Recorta por el centro: se ven la unidad y el nombre del archivo.
fn middle(p: &std::path::Path, max: usize) -> String {
    let c: Vec<char> = p.display().to_string().chars().collect();
    if c.len() <= max {
        return c.into_iter().collect();
    }
    let head = max / 4;
    let tail = max - head - 1;
    format!(
        "{}…{}",
        c[..head].iter().collect::<String>(),
        c[c.len() - tail..].iter().collect::<String>()
    )
}
fn search(page: i32, cancel: &AtomicBool) -> List {
    if page == 12 {
        return chromes(false, cancel);
    }
    let folders = finder::folders();
    if folders.is_empty() {
        return Err(tr("No se encontraron las carpetas personales.").into());
    }
    let days = |t: std::time::SystemTime| t.elapsed().unwrap_or_default().as_secs() / 86400;
    let name = |p: &PathBuf| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    Ok(if page == 9 {
        finder::big(&folders, finder::BIG, cancel)
            .into_iter()
            .map(|f| {
                let mut e = Entry::new(
                    name(&f.path),
                    tf!(
                        "{}  ·  {} días  ·  {}",
                        "{}  ·  {} days  ·  {}",
                        super::size(f.bytes),
                        days(f.date),
                        f.path.parent().unwrap_or(&f.path).display()
                    ),
                    tr("A la papelera"),
                    Act::Recycle {
                        path: f.path,
                        keep: None,
                    },
                );
                e.bytes = f.bytes;
                e
            })
            .collect()
    } else {
        finder::duplicates(&folders, cancel)
            .into_iter()
            .map(|c| {
                let f = c.extra;
                let mut e = Entry::new(
                    name(&f.path),
                    tf!(
                        "{}  ·  {}  ·  se conserva {}",
                        "{}  ·  {}  ·  keeping {}",
                        super::size(f.bytes),
                        middle(f.path.parent().unwrap_or(&f.path), 34),
                        middle(&c.keep, 44)
                    ),
                    tr("A la papelera"),
                    Act::Recycle {
                        path: f.path,
                        keep: Some(c.keep),
                    },
                );
                e.bytes = f.bytes;
                e
            })
            .collect()
    })
}
#[cfg(any(windows, test))]
fn valid(id: &str) -> bool {
    id.len() < 200
        && id.contains('.')
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-+".contains(&c))
        && !id.ends_with("...")
}
#[cfg(any(windows, test))]
fn args(page: i32, id: &str) -> Result<Vec<&str>, String> {
    if !valid(id) || page != 6 {
        return Err(tr("Identificador de WinGet no válido.").into());
    }
    Ok(vec![
        "upgrade",
        "--id",
        id,
        "--exact",
        "--source",
        "winget",
        // Todo oculto. La licencia la acepta el usuario en el panel de RustClean.
        "--silent",
        "--disable-interactivity",
        "--accept-package-agreements",
        "--accept-source-agreements",
    ])
}
/// Avance de una actualización: fase y porcentaje (−1 si no se conoce).
pub type Step = (&'static str, f32);
/// Interpreta la salida de WinGet sin depender del idioma de Windows.
#[cfg(any(windows, test))]
#[derive(Default)]
struct Track {
    phase: u8,
}
#[cfg(any(windows, test))]
impl Track {
    fn line(&mut self, line: &str) -> Option<Step> {
        let line = line.trim();
        // Los adornos giratorios de la consola no aportan nada.
        if line.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
            return None;
        }
        let low = line.to_lowercase();
        let mut percent = percentage(line);
        if low.contains("http://") || low.contains("https://") {
            self.phase = 1;
            percent = None;
        } else if low.contains("hash") {
            self.phase = 2;
            percent = None;
        } else if percent.is_none() && self.phase == 2 {
            self.phase = 3;
        } else if percent.is_some() && self.phase == 0 {
            self.phase = 1;
        }
        let name = match self.phase {
            0 => "Preparando",
            1 => "Descargando",
            2 => "Comprobando el archivo",
            _ => "Instalando",
        };
        Some((tr(name), percent.unwrap_or(-1.)))
    }
}
/// Lee «43 %» o «12.5 MB / 80.0 MB» al final de una línea.
#[cfg(any(windows, test))]
fn percentage(line: &str) -> Option<f32> {
    let number = |s: &str| s.replace(',', ".").parse::<f32>().ok();
    if let Some((left, _)) = line.rsplit_once('%') {
        let n = left
            .trim_end()
            .rsplit(|c: char| !c.is_ascii_digit())
            .next()?;
        return number(n).filter(|n| *n <= 100.);
    }
    let (left, right) = line.rsplit_once(" / ")?;
    let amount = |mut w: Vec<&str>| {
        let unit = match w.pop()?.to_uppercase().as_str() {
            "B" => 1.,
            "KB" => 1024.,
            "MB" => 1048576.,
            "GB" => 1073741824.,
            _ => return None,
        };
        Some(number(w.pop()?)? * unit)
    };
    let done = amount(left.split_whitespace().collect())?;
    let total = amount(right.split_whitespace().take(2).collect())?;
    (total > 0.).then(|| (done / total * 100.).clamp(0., 100.))
}
/// Explica los códigos de WinGet que se pueden resolver.
#[cfg(any(windows, test))]
fn winget_error(code: u32) -> String {
    match code {
        0x8A150008 | 0x8A150107 => tr("No se pudo descargar. Revisa la conexión.").into(),
        0x8A150011 => tr("La descarga no coincide con la original y se ha descartado.").into(),
        0x8A15002B => tr("Ya no hay una versión nueva para este equipo.").into(),
        0x8A150056 => tr("Este programa no se puede actualizar como administrador. Abre RustClean de forma normal.").into(),
        0x8A150101 | 0x8A150103 | 0x8A150111 => tr("El programa está abierto. Ciérralo y vuelve a intentarlo.").into(),
        0x8A150102 => tr("Hay otra instalación en marcha. Espera a que termine.").into(),
        0x8A150105 => tr("No hay espacio suficiente en el disco.").into(),
        0x8A15010A | 0x8A15010B => tr("Reinicia el equipo y vuelve a intentarlo.").into(),
        0x8A15010C => tr("Operación cancelada.").into(),
        0x8A15010F => tr("Una norma de tu empresa impide instalarlo.").into(),
        0x8A150114 => tr("Este programa no admite actualizarse así. Usa su propio actualizador.").into(),
        _ => tf!(
            "La actualización no se completó (código 0x{code:08X}).",
            "The update did not complete (code 0x{code:08X})."
        ),
    }
}
#[cfg(any(windows, test))]
fn parse(text: &str, page: i32) -> List {
    let lines: Vec<_> = text.lines().collect();
    let mut result = Vec::new();
    let mut cols = Vec::new();
    let mut table = false;
    for (i, s) in lines.iter().enumerate() {
        let line = s.trim_end();
        if i > 0 && line.len() > 10 && line.chars().all(|c| c == '-') {
            let header = lines[i - 1].trim_end().rsplit('\r').next().unwrap_or("");
            let mut gap = true;
            cols = header
                .chars()
                .enumerate()
                .filter_map(|(n, c)| {
                    let new = gap && !c.is_whitespace();
                    gap = c.is_whitespace();
                    new.then_some(n)
                })
                .collect();
            table = cols.len() >= 3;
            continue;
        }
        if !table || line.is_empty() {
            continue;
        }
        let chars: Vec<_> = line.chars().collect();
        if chars.len() <= cols[2]
            || !chars[cols[1] - 1].is_whitespace()
            || !chars[cols[2] - 1].is_whitespace()
        {
            continue;
        }
        let field = |k: usize| -> String {
            let a = cols[k];
            let b = cols
                .get(k + 1)
                .copied()
                .unwrap_or(chars.len())
                .min(chars.len());
            if a >= b {
                return String::new();
            }
            chars[a..b].iter().collect::<String>().trim().to_string()
        };
        let (name, id, version) = (field(0), field(1), field(2));
        if !valid(&id) || name.is_empty() || version.is_empty() || line.contains('�') {
            continue;
        }
        let next = if cols.len() > 3 {
            field(3)
        } else {
            String::new()
        };
        let next = if next == "winget" { "" } else { &next };
        if page == 6 && next.is_empty() {
            continue;
        }
        let detail = if next.is_empty() {
            format!("{version}   ·   {id}")
        } else {
            format!("{version}   →   {next}   ·   {id}")
        };
        result.push(Entry::new(name, detail, tr("Actualizar"), Act::Update(id)));
    }
    if result.is_empty() {
        return Err(tr("No se pudieron leer paquetes completos de WinGet. Prueba de nuevo o abre Configuración.").into());
    }
    result.sort_by_key(|e| e.name.to_lowercase());
    Ok(result)
}
fn drive(name: &str, total: u64, free: u64) -> Option<Entry> {
    if total == 0 || free > total {
        return None;
    }
    let used = ((total - free) as f64 * 100. / total as f64).round() as i32;
    let mut e = Entry::new(
        name.into(),
        tf!(
            "{} libres de {}   ·   {used} % usado",
            "{} free of {}   ·   {used}% used",
            super::size(free),
            super::size(total)
        ),
        "",
        Act::None,
    );
    e.used = used;
    Some(e)
}
#[cfg(windows)]
fn winget() -> Result<Command, String> {
    let p = super::engine::base()
        .ok_or(tr("Falta LOCALAPPDATA."))?
        .join("Microsoft/WindowsApps/winget.exe");
    if !p.exists() {
        return Err(tr("WinGet no disponible. Revisa Instalador de aplicación y los alias de ejecución de Windows.").into());
    }
    Ok(Command::new(p))
}
#[cfg(windows)]
fn run_read(mut cmd: Command) -> Result<(u32, String), String> {
    use std::{
        io::Read,
        os::windows::process::CommandExt,
        process::Stdio,
        time::{Duration, Instant},
    };
    let mut child = cmd
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            tf!(
                "Windows no pudo iniciar la consulta. {e}",
                "Windows could not start the query. {e}"
            )
        })?;
    let mut out = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = out.read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).to_string()
    });
    let start = Instant::now();
    loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok((
                s.code().unwrap_or(-1) as u32,
                reader.join().unwrap_or_default(),
            ));
        }
        if start.elapsed() > Duration::from_secs(75) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(tr(
                "La consulta tardó más de 75 s. Revisa la conexión y vuelve a intentarlo.",
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(100))
    }
}
#[cfg(windows)]
const UNINSTALL: [(bool, &str); 3] = [
    (
        true,
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ),
    (
        true,
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ),
    (
        false,
        "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ),
];
#[cfg(windows)]
fn hive(machine: bool) -> isize {
    if machine {
        crate::win::HKLM
    } else {
        crate::win::HKCU
    }
}
#[cfg(windows)]
fn programs() -> Vec<Entry> {
    use crate::win::Key;
    let mut out: Vec<Entry> = vec![];
    for (machine, root) in UNINSTALL {
        let Some(k) = Key::open(hive(machine), root) else {
            continue;
        };
        for id in k.children() {
            let key = format!("{root}\\{id}");
            let Some(k) = Key::open(hive(machine), &key) else {
                continue;
            };
            let Some(name) = k.string("DisplayName") else {
                continue;
            };
            // Componentes internos y parches: Windows tampoco los muestra.
            if k.number("SystemComponent") == Some(1) || k.string("ParentKeyName").is_some() {
                continue;
            }
            let msi = k.number("WindowsInstaller") == Some(1);
            let cmd = k.string("UninstallString").unwrap_or_default();
            let locked = k.number("NoRemove") == Some(1);
            let act = match uninstall_command(&cmd, msi, &id) {
                Some((file, params)) if !locked => Act::Uninstall {
                    file,
                    params,
                    machine,
                    key,
                },
                _ => Act::None,
            };
            let bytes = u64::from(k.number("EstimatedSize").unwrap_or(0)) * 1024;
            let mut info = vec![];
            info.extend(k.string("DisplayVersion"));
            info.extend(k.string("Publisher"));
            if bytes > 0 {
                info.push(super::size(bytes));
            }
            let button = if act == Act::None {
                ""
            } else {
                tr("Desinstalar")
            };
            let mut e = Entry::new(name, info.join("   ·   "), button, act);
            e.bytes = bytes;
            e.sources.extend(k.string("DisplayIcon").and_then(|s| icon_source(&s)));
            if let Some(code) = packed(&id) {
                let product = if machine {
                    format!("SOFTWARE\\Classes\\Installer\\Products\\{code}")
                } else {
                    format!("Software\\Microsoft\\Installer\\Products\\{code}")
                };
                e.sources.extend(
                    Key::open(hive(machine), &product)
                        .and_then(|k| k.string("ProductIcon"))
                        .and_then(|s| icon_source(&s)),
                );
            }
            if let Some(dir) = k.string("InstallLocation").and_then(|s| icon_source(&s)) {
                e.sources.extend(main_exe(std::path::Path::new(&dir.0), &e.name).map(|p| (p, 0)));
            }
            if !out.iter().any(|o| o.name == e.name && o.detail == e.detail) {
                out.push(e);
            }
        }
    }
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}
#[cfg(windows)]
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";
#[cfg(windows)]
fn startup() -> Vec<Entry> {
    use crate::win::Key;
    let mut out = vec![];
    let mut add = |machine: bool, list: &'static str, value: String, what: String| {
        let on = approved(
            Key::open(hive(machine), &format!("{APPROVED}\\{list}"))
                .and_then(|k| k.raw(&value))
                .map(|r| r.1)
                .as_deref(),
        );
        // Aviso de entradas que apuntan a un programa que ya no existe.
        let gone = split_command(&what)
            .map(|(f, _)| PathBuf::from(f))
            .is_some_and(|p| p.is_absolute() && !p.exists());
        let detail = format!(
            "{}{}   ·   {what}",
            if gone {
                tr("El programa ya no existe   ·   ")
            } else {
                ""
            },
            if machine {
                tr("Todo el equipo")
            } else {
                tr("Tu usuario")
            },
        );
        let name = value.trim_end_matches(".lnk").to_string();
        let name = if name.is_empty() {
            tr("(sin nombre)").into()
        } else {
            name
        };
        let mut e = Entry::new(
            name,
            detail,
            if on { tr("Desactivar") } else { tr("Activar") },
            Act::Startup {
                machine,
                list,
                value,
                enable: !on,
            },
        );
        e.on = Some(on);
        out.push(e);
    };
    for (machine, path, list) in [
        (
            false,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            "Run",
        ),
        (
            true,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
            "Run",
        ),
        (
            true,
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
            "Run32",
        ),
    ] {
        if let Some(k) = Key::open(hive(machine), path) {
            for v in k.names() {
                let what = k.string(&v).unwrap_or_default();
                add(machine, list, v, what);
            }
        }
    }
    for (machine, var) in [(false, "APPDATA"), (true, "ProgramData")] {
        let Some(root) = std::env::var_os(var).map(PathBuf::from) else {
            continue;
        };
        let dir = root.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if f.path().is_file() && !name.eq_ignore_ascii_case("desktop.ini") {
                add(machine, "StartupFolder", name, tr("Carpeta Inicio").into());
            }
        }
    }
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}
#[cfg(windows)]
fn updates() -> List {
    let mut cmd = winget()?;
    cmd.args([
        "list",
        "--source",
        "winget",
        "--disable-interactivity",
        "--upgrade-available",
    ]);
    let (code, text) = run_read(cmd)?;
    if code == 0x8a150014 {
        return Ok(vec![]);
    }
    if code != 0 {
        return Err(tf!("No se pudieron consultar las actualizaciones (0x{code:08X}). Revisa la conexión y actualiza «Instalador de aplicación» en Microsoft Store.", "Updates could not be checked (0x{code:08X}). Check your connection and update App Installer in Microsoft Store."));
    }
    parse(&text, 6)
}
#[cfg(windows)]
pub fn inventory(page: i32, cancel: &AtomicBool) -> List {
    match page {
        5 => Ok(programs()),
        6 => updates(),
        7 => Ok(startup()),
        8 => Ok(crate::win::drives()
            .into_iter()
            .filter_map(|(root, label, total, free)| {
                let mut e = drive(&format!("{root}  {label}"), total, free)?;
                let unit = root.trim_end_matches('\\');
                if crate::win::fixed(unit) {
                    let slow = crate::win::spins(unit);
                    e.act = Act::Optimize(unit.into());
                    e.button = if slow == Some(true) { tr("Desfragmentar") } else { tr("Optimizar") };
                    if let Some(slow) = slow {
                        e.detail = format!("{}   ·   {}", if slow { tr("Disco duro") } else { "SSD" }, e.detail);
                    }
                }
                Some(e)
            })
            .collect()),
        _ => search(page, cancel),
    }
}
#[cfg(windows)]
fn explorer() -> Result<Command, String> {
    let root = std::env::var_os("SystemRoot").ok_or(tr("No se encontró Windows"))?;
    Ok(Command::new(PathBuf::from(root).join("explorer.exe")))
}
#[cfg(windows)]
pub fn settings(page: i32) -> Result<(), String> {
    let uri = match page {
        5 | 6 => "ms-settings:appsfeatures",
        7 => "ms-settings:startupapps",
        8 => "ms-settings:storagesense",
        _ => "shell:RecycleBinFolder",
    };
    explorer()?
        .arg(uri)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
/// Abre la carpeta con el archivo marcado.
#[cfg(windows)]
pub fn reveal(p: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    explorer()?
        .raw_arg(format!("/select,\"{}\"", p.display()))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
/// Vuelve a abrir RustClean con permisos de administrador.
#[cfg(windows)]
pub fn elevate(page: i32) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args = format!("{} {PAGE}{page}", crate::win::RELAY);
    crate::win::launch(&exe.to_string_lossy(), &args, Some("runas"), false).map(|_| ())
}
#[cfg(windows)]
pub fn admin() -> bool {
    crate::win::admin()
}
#[cfg(windows)]
pub fn apply(row: &Entry, report: &dyn Fn(Step)) -> Result<String, String> {
    use crate::win::{self, Key};
    match &row.act {
        Act::None => Err(tr("Sin acción disponible.").into()),
        Act::Update(id) => {
            use std::{io::Read, os::windows::process::CommandExt, process::Stdio};
            report((tr("Preparando"), -1.));
            let mut child = winget()?
                .args(args(6, id)?)
                // Sin ventana de consola: el avance se ve en RustClean.
                .creation_flags(0x08000000)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?;
            let mut out = child.stdout.take().unwrap();
            let (mut track, mut line, mut buf) = (Track::default(), vec![], [0u8; 512]);
            while let Ok(n @ 1..) = out.read(&mut buf) {
                for b in &buf[..n] {
                    if matches!(b, b'\r' | b'\n') {
                        if let Some(step) = track.line(&String::from_utf8_lossy(&line)) {
                            report(step);
                        }
                        line.clear();
                    } else {
                        line.push(*b);
                    }
                }
            }
            let code = child
                .wait()
                .map_err(|e| e.to_string())?
                .code()
                .unwrap_or(-1) as u32;
            match code {
                0 => Ok(tr("Actualizado correctamente.").into()),
                0x8A150109 => Ok(tr("Actualizado. Reinicia el equipo para terminar.").into()),
                _ => Err(winget_error(code)),
            }
        }
        Act::Uninstall {
            file,
            params,
            machine,
            key,
        } => {
            // La entrada tiene que seguir siendo la misma que se mostró.
            if !programs().iter().any(|x| x.act == row.act) {
                return Err(tr("El programa ha cambiado. Actualiza la lista.").into());
            }
            win::launch(file, params, None, true)?;
            Ok(if Key::open(hive(*machine), key).is_none() {
                tr("El programa se ha desinstalado.").into()
            } else {
                tr("El programa sigue registrado. Si su asistente está abierto, termínalo y pulsa Actualizar lista.").into()
            })
        }
        Act::Startup {
            machine,
            list,
            value,
            enable,
        } => {
            let path = format!("{APPROVED}\\{list}");
            Key::create(hive(*machine), &path)
                .and_then(|k| k.set_binary(value, &approval(*enable, win::filetime())))
                .map_err(|e| {
                    if e.raw_os_error() == Some(5) {
                        tr("Esta entrada es de todo el equipo. Abre RustClean como administrador para cambiarla.").to_string()
                    } else {
                        tf!("Windows no aceptó el cambio. {e}", "Windows rejected the change. {e}")
                    }
                })?;
            Ok(if *enable {
                tr("Se abrirá al iniciar Windows.")
            } else {
                tr("Ya no se abrirá al iniciar Windows. Puedes volver a activarlo aquí.")
            }
            .into())
        }
        Act::Recycle { path, keep } => {
            check_copy(path, keep.as_deref())?;
            win::recycle(path)?;
            Ok(tr("Enviado a la papelera de Windows.").into())
        }
        Act::Elevate => Err(tr("Sin acción disponible.").into()),
        Act::Optimize(unit) => optimize(unit, report),
        Act::RestorePoint => {
            report((tr("Guardando el estado de Windows"), -1.));
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let verb = (!admin()).then_some("runas");
            match win::launch(&exe.to_string_lossy(), win::POINT, verb, true)? {
                0 => Ok(tr("Punto de restauración creado. Lo encontrarás en Restaurar sistema de Windows.").into()),
                1058 => Err(tr("Windows tiene desactivada la protección del sistema. Actívala en Protección del sistema y vuelve a intentarlo.").into()),
                112 => Err(tr("No hay espacio suficiente en el disco.").into()),
                code => Err(tf!(
                    "Windows no pudo crear el punto de restauración (código {code}).",
                    "Windows could not create the restore point (code {code})."
                )),
            }
        }
        Act::Chrome { dir, proof, .. } => {
            let spots = spots().ok_or_else(|| tr("No se encontraron las carpetas personales.").to_string())?;
            chrome::still(&spots, dir, proof, &exe_version).map_err(tr)?;
            win::recycle(dir)?;
            Ok(tr("Enviado a la papelera de Windows.").into())
        }
    }
}
/// Optimiza una unidad con la herramienta de Windows, que elige según el disco:
/// desfragmenta los mecánicos y envía TRIM a los SSD.
#[cfg(windows)]
fn optimize(unit: &str, report: &dyn Fn(Step)) -> Result<String, String> {
    use std::{io::Read, os::windows::process::CommandExt, process::Stdio};
    let exe = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into()))
        .join("System32")
        .join("defrag.exe");
    if !exe.is_file() {
        return Err(tr("Esta edición de Windows no incluye el optimizador de discos.").into());
    }
    report((tr("Optimizando"), -1.));
    let code = if admin() {
        let mut child = Command::new(exe)
            .args([unit, "/O", "/U"])
            // Sin ventana de consola: el avance se ve en RustClean.
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut out = child.stdout.take().unwrap();
        let (mut line, mut buf) = (String::new(), [0u8; 256]);
        while let Ok(n @ 1..) = out.read(&mut buf) {
            // Puede venir en 16 bits: los ceros sobran para leer cifras.
            for b in buf[..n].iter().filter(|b| **b != 0) {
                line.push(*b as char);
                if *b == b'%' {
                    if let Some(p) = last_number(&line) {
                        report((tr("Optimizando"), p));
                    }
                    line.clear();
                }
            }
        }
        child.wait().map_err(|e| e.to_string())?.code().unwrap_or(-1) as u32
    } else {
        crate::win::launch_hidden(&exe.to_string_lossy(), &format!("{unit} /O"), "runas")?
    };
    if code == 0 {
        Ok(tr("Unidad optimizada.").into())
    } else {
        Err(tf!(
            "Windows no pudo optimizar la unidad (0x{code:X}).",
            "Windows could not optimize the drive (0x{code:X})."
        ))
    }
}
/// El número que hay justo antes del «%», entre 0 y 100.
#[cfg(any(windows, test))]
fn last_number(s: &str) -> Option<f32> {
    let s = s.trim_end_matches('%').trim_end();
    let digits: String = s.chars().rev().take_while(char::is_ascii_digit).collect();
    let n: f32 = digits.chars().rev().collect::<String>().parse().ok()?;
    (n <= 100.).then_some(n)
}
/// Antes de retirar un duplicado se comprueba que la otra copia existe y es idéntica.
fn check_copy(path: &std::path::Path, keep: Option<&std::path::Path>) -> Result<(), String> {
    let Some(keep) = keep else { return Ok(()) };
    match finder::identical(path, keep) {
        Ok(true) => Ok(()),
        Ok(false) => Err(tr("Los archivos ya no son iguales. No se ha borrado nada.").into()),
        Err(e) => Err(tf!(
            "No se pudo comprobar la otra copia. No se ha borrado nada. {e}",
            "The other copy could not be checked. Nothing was deleted. {e}"
        )),
    }
}
#[cfg(not(windows))]
pub fn inventory(page: i32, cancel: &AtomicBool) -> List {
    if page >= 9 {
        return search(page, cancel);
    }
    if page == 7 {
        let mut v = vec![];
        for dir in [
            PathBuf::from("/etc/xdg/autostart"),
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/autostart"),
        ] {
            if let Ok(files) = std::fs::read_dir(&dir) {
                for f in files.flatten() {
                    if f.path().extension().is_some_and(|ext| ext == "desktop") {
                        v.push(info(
                            &f.file_name().to_string_lossy(),
                            &dir.display().to_string(),
                        ))
                    }
                }
            }
        }
        return Ok(v);
    }
    if page == 6 {
        return Err(tr("Las actualizaciones requieren WinGet en Windows.").into());
    }
    if page == 5 {
        let entries = std::fs::read_dir("/usr/share/applications").map_err(|e| e.to_string())?;
        let mut list = Vec::new();
        for f in entries.flatten() {
            let p = f.path();
            if !p.extension().is_some_and(|s| s == "desktop") {
                continue;
            }
            let Ok(body) = std::fs::read_to_string(&p) else {
                continue;
            };
            if body
                .lines()
                .any(|l| l == "NoDisplay=true" || l == "Hidden=true")
            {
                continue;
            }
            if let Some(name) = body.lines().find_map(|l| l.strip_prefix("Name=")) {
                list.push(info(name, &f.file_name().to_string_lossy()))
            }
        }
        list.sort_by_key(|e| e.name.to_lowercase());
        return Ok(list);
    }
    let out = Command::new("df")
        .args(["-B1", "--output=target,size,avail", "."])
        .output()
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut f = line.split_whitespace();
            drive(f.next()?, f.next()?.parse().ok()?, f.next()?.parse().ok()?)
        })
        .collect())
}
#[cfg(not(windows))]
pub fn settings(_: i32) -> Result<(), String> {
    Err(tr("Solo disponible en Windows").into())
}
#[cfg(not(windows))]
pub fn reveal(_: &std::path::Path) -> Result<(), String> {
    settings(0)
}
#[cfg(not(windows))]
pub fn elevate(_: i32) -> Result<(), String> {
    settings(0)
}
#[cfg(not(windows))]
pub fn admin() -> bool {
    false
}
#[cfg(not(windows))]
pub fn apply(row: &Entry, _: &dyn Fn(Step)) -> Result<String, String> {
    if let Act::Recycle { path, keep } = &row.act {
        check_copy(path, keep.as_deref())?;
    }
    settings(0).map(|_| String::new())
}
#[cfg(not(windows))]
fn info(name: &str, detail: &str) -> Entry {
    Entry::new(name.into(), detail.into(), "", Act::None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defrag_progress() {
        assert_eq!(last_number("\r\tDesfragmentando: 37%"), Some(37.));
        assert_eq!(last_number("5 %"), Some(5.));
        assert_eq!(last_number("sin cifra %"), None);
        assert_eq!(last_number("999%"), None);
    }
    #[test]
    fn icons() {
        assert_eq!(icon_source(r#""C:\A\b.exe",0"#), Some((r"C:\A\b.exe".into(), 0)));
        assert_eq!(icon_source(r"C:\A, B\b.exe"), Some((r"C:\A, B\b.exe".into(), 0)));
        assert_eq!(icon_source(r"C:\A\b.dll,-101"), Some((r"C:\A\b.dll".into(), -101)));
        assert_eq!(icon_source(r"\\nas\x.ico"), None);
        assert_eq!(icon_source(""), None);
        assert_eq!(
            packed("{90160000-008C-0000-1000-0000000FF1CE}").as_deref(),
            Some("00006109C80000000100000000F01FEC")
        );
        assert_eq!(packed("7-Zip"), None);
        let d = std::env::temp_dir().join(format!("rc-icon-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in ["unins000.exe", "obs.exe", "crash.exe"] {
            std::fs::write(d.join(n), "x").unwrap();
        }
        assert!(main_exe(&d, "OBS Studio").unwrap().ends_with("obs.exe"));
        assert!(main_exe(&d, "Otra cosa").is_none());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn ids() {
        for s in [
            "--all",
            "*",
            "App.…",
            "X.Y && cmd",
            "App.B...",
            "A;B",
            "../a",
            "",
            "foo bar",
        ] {
            assert!(!valid(s))
        }
        assert!(valid("Vendor.App+"))
    }
    #[test]
    fn actions() {
        assert_eq!(args(6, "Vendor.App").unwrap()[0], "upgrade");
        assert_eq!(args(6, "Vendor.App").unwrap()[2], "Vendor.App");
        assert!(args(5, "Vendor.App").is_err());
        assert!(args(8, "Vendor.App").is_err());
    }
    #[test]
    fn hidden_update_progress() {
        let a = args(6, "Vendor.App").unwrap();
        assert!(a.contains(&"--silent") && a.contains(&"--disable-interactivity"));
        assert!(!a.contains(&"--interactive"));
        assert_eq!(percentage("  ██████▒▒▒▒  12.5 MB / 50.0 MB"), Some(25.));
        assert_eq!(percentage("███▒ 1,00 GB / 2,00 GB"), Some(50.));
        assert_eq!(percentage("  ████  43%"), Some(43.));
        assert_eq!(percentage("Found VLC / Player"), None);
        let mut t = Track::default();
        let all: Vec<_> = [
            "   - ",
            "Encontrado VLC [VideoLAN.VLC] Versión 3.0.21",
            "Descargando https://get.videolan.org/vlc.exe",
            "  ██████▒▒▒▒  10.0 MB / 40.0 MB",
            "El hash del instalador se verificó correctamente",
            "Iniciando instalación de paquete...",
        ]
        .iter()
        .filter_map(|l| t.line(l))
        .collect();
        assert_eq!(
            all,
            [
                ("Preparando", -1.),
                ("Descargando", -1.),
                ("Descargando", 25.),
                ("Comprobando el archivo", -1.),
                ("Instalando", -1.)
            ]
        );
        assert!(winget_error(0x8A150101).contains("abierto"));
        assert!(winget_error(0x8A150999).contains("8A150999"));
    }
    #[test]
    fn spanish() {
        let s="Cargando\rNombre          Id              Versión    Disponible\r\n------------------------------------------------------\r\nEditor útil     Vendor.Editor   1.0        1.2\r\nMal             Vendor.Edi…     1          2\r\n";
        let r = parse(s, 6).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].act, Act::Update("Vendor.Editor".into()));
        assert!(r[0].detail.contains("1.2"));
    }
    #[test]
    fn english() {
        let s="Name            Id              Version\n---------------------------------------\nSome Editor     Dev.Editor      3.2\n";
        assert_eq!(parse(s, 5).unwrap()[0].name, "Some Editor");
        assert!(parse(s, 6).is_err());
        assert!(parse("No results", 5).is_err());
    }
    #[test]
    fn free_space() {
        assert_eq!(drive("C:", 100, 21).unwrap().used, 79);
        assert!(drive("", 0, 0).is_none());
    }
    #[test]
    fn uninstall_commands() {
        let c = |s| split_command(s).unwrap();
        let p = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            c(r#""C:\Program Files\App\unins000.exe" /SILENT"#),
            p(r"C:\Program Files\App\unins000.exe", "/SILENT")
        );
        assert_eq!(
            c(r"C:\Program Files\My.exe App\un.exe /x"),
            p(r"C:\Program Files\My.exe", r"App\un.exe /x")
        );
        assert_eq!(c(r"C:\Mis cosas\un.EXE"), p(r"C:\Mis cosas\un.EXE", ""));
        assert_eq!(c("MsiExec.exe /I{A}"), p("MsiExec.exe", "/I{A}"));
        assert!(split_command("").is_none() && split_command("\"\"").is_none());
        let g = "{12345678-1234-1234-1234-123456789012}";
        assert_eq!(
            uninstall_command(&format!("MsiExec.exe /I{g}"), true, g).unwrap(),
            p("msiexec.exe", &format!("/X{g}"))
        );
    }
    #[test]
    fn startup_switch() {
        assert!(approved(None) && approved(Some(&[2, 0])) && approved(Some(&[6])));
        assert!(!approved(Some(&[3, 0])) && !approved(Some(&[7])));
        assert!(approved(Some(&approval(true, 9))));
        let d = approval(false, 0x0102);
        assert!(!approved(Some(&d)));
        assert_eq!((d[4], d[5]), (2, 1));
    }
}
