//! Llamadas directas a Windows. Sustituyen a PowerShell y son inmediatas.
use crate::lang::tr;
use std::{io, path::Path, ptr::null_mut};

pub type Hkey = isize;
pub const HKCU: Hkey = 0x8000_0001u32 as i32 as isize;
pub const HKLM: Hkey = 0x8000_0002u32 as i32 as isize;
const READ: u32 = 0x20019;
const WRITE: u32 = 0x20006;

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(k: Hkey, sub: *const u16, o: u32, sam: u32, out: *mut Hkey) -> i32;
    fn RegCreateKeyExW(
        k: Hkey,
        sub: *const u16,
        r: u32,
        class: *const u16,
        o: u32,
        sam: u32,
        sec: *const u8,
        out: *mut Hkey,
        disp: *mut u32,
    ) -> i32;
    fn RegCloseKey(k: Hkey) -> i32;
    fn RegEnumKeyExW(
        k: Hkey,
        i: u32,
        name: *mut u16,
        n: *mut u32,
        r: *mut u32,
        c: *mut u16,
        cn: *mut u32,
        t: *mut u64,
    ) -> i32;
    fn RegEnumValueW(
        k: Hkey,
        i: u32,
        name: *mut u16,
        n: *mut u32,
        r: *mut u32,
        kind: *mut u32,
        data: *mut u8,
        len: *mut u32,
    ) -> i32;
    fn RegQueryValueExW(
        k: Hkey,
        name: *const u16,
        r: *mut u32,
        kind: *mut u32,
        data: *mut u8,
        len: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        k: Hkey,
        name: *const u16,
        r: u32,
        kind: u32,
        data: *const u8,
        len: u32,
    ) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetDiskFreeSpaceExW(p: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    fn GetVolumeInformationW(
        root: *const u16,
        name: *mut u16,
        n: u32,
        serial: *mut u32,
        comp: *mut u32,
        flags: *mut u32,
        fs: *mut u16,
        fsn: u32,
    ) -> i32;
    fn SetErrorMode(m: u32) -> u32;
    fn ExpandEnvironmentStringsW(src: *const u16, dst: *mut u16, n: u32) -> u32;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    fn GetExitCodeProcess(h: isize, code: *mut u32) -> i32;
    fn CloseHandle(h: isize) -> i32;
    fn GetSystemTimeAsFileTime(t: *mut u64);
    fn GetUserDefaultUILanguage() -> u16;
    fn GetLocalTime(t: *mut [u16; 8]);
}
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(r: *const u8, f: u32) -> i32;
    fn CoTaskMemFree(p: *mut u16);
}
#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> i32;
    fn ShellExecuteExW(i: *mut Exec) -> i32;
    fn SHFileOperationW(o: *mut FileOp) -> i32;
    fn SHGetKnownFolderPath(id: *const Guid, f: u32, t: isize, out: *mut *mut u16) -> i32;
}
#[repr(C)]
struct Exec {
    size: u32,
    mask: u32,
    hwnd: isize,
    verb: *const u16,
    file: *const u16,
    params: *const u16,
    dir: *const u16,
    show: i32,
    inst: isize,
    idlist: *const u8,
    class: *const u16,
    hkey: isize,
    hot: u32,
    icon: isize,
    process: isize,
}
#[repr(C)]
struct FileOp {
    hwnd: isize,
    func: u32,
    from: *const u16,
    to: *const u16,
    flags: u16,
    aborted: i32,
    map: *const u8,
    title: *const u16,
}
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn text(b: &[u16]) -> String {
    let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf16_lossy(&b[..n])
}
pub fn expand(s: &str) -> String {
    let src = w(s);
    let mut buf = vec![0u16; 4096];
    let n = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), 4096) };
    if n == 0 || n > 4096 {
        s.into()
    } else {
        text(&buf)
    }
}

pub struct Key(Hkey);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}
impl Key {
    pub fn open(hive: Hkey, path: &str) -> Option<Self> {
        let mut k = 0;
        // Vista de 64 bits siempre; la de 32 se pide por WOW6432Node.
        (unsafe { RegOpenKeyExW(hive, w(path).as_ptr(), 0, READ | 0x100, &mut k) } == 0)
            .then_some(Key(k))
    }
    pub fn create(hive: Hkey, path: &str) -> io::Result<Self> {
        let mut k = 0;
        let r = unsafe {
            RegCreateKeyExW(
                hive,
                w(path).as_ptr(),
                0,
                std::ptr::null(),
                0,
                WRITE | 0x100,
                std::ptr::null(),
                &mut k,
                std::ptr::null_mut(),
            )
        };
        if r == 0 {
            Ok(Key(k))
        } else {
            Err(io::Error::from_raw_os_error(r))
        }
    }
    pub fn children(&self) -> Vec<String> {
        let mut out = vec![];
        for i in 0.. {
            let mut b = [0u16; 256];
            let mut n = 256;
            let r = unsafe {
                RegEnumKeyExW(
                    self.0,
                    i,
                    b.as_mut_ptr(),
                    &mut n,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            };
            match r {
                0 => out.push(text(&b)),
                234 => continue,
                _ => break,
            }
        }
        out
    }
    pub fn names(&self) -> Vec<String> {
        let mut out = vec![];
        let mut b = vec![0u16; 16384];
        for i in 0.. {
            let mut n = 16384;
            let r = unsafe {
                RegEnumValueW(
                    self.0,
                    i,
                    b.as_mut_ptr(),
                    &mut n,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            };
            if r != 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        out
    }
    pub fn raw(&self, name: &str) -> Option<(u32, Vec<u8>)> {
        let name = w(name);
        let (mut kind, mut len) = (0, 0);
        let nul = std::ptr::null_mut();
        unsafe {
            if RegQueryValueExW(
                self.0,
                name.as_ptr(),
                std::ptr::null_mut(),
                &mut kind,
                nul,
                &mut len,
            ) != 0
            {
                return None;
            }
            let mut b = vec![0u8; len as usize];
            if RegQueryValueExW(
                self.0,
                name.as_ptr(),
                std::ptr::null_mut(),
                &mut kind,
                b.as_mut_ptr(),
                &mut len,
            ) != 0
            {
                return None;
            }
            b.truncate(len as usize);
            Some((kind, b))
        }
    }
    pub fn string(&self, name: &str) -> Option<String> {
        let (kind, b) = self.raw(name)?;
        if kind != 1 && kind != 2 {
            return None;
        }
        let v: Vec<u16> = b
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let s = text(&v).trim().to_string();
        let s = if kind == 2 { expand(&s) } else { s };
        (!s.is_empty()).then_some(s)
    }
    pub fn number(&self, name: &str) -> Option<u32> {
        let (kind, b) = self.raw(name)?;
        (kind == 4 && b.len() == 4).then(|| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn set_binary(&self, name: &str, data: &[u8]) -> io::Result<()> {
        self.set(name, 3, data)
    }
    fn set_number(&self, name: &str, n: u32) -> io::Result<()> {
        self.set(name, 4, &n.to_le_bytes())
    }
    fn set(&self, name: &str, kind: u32, data: &[u8]) -> io::Result<()> {
        let r = unsafe {
            RegSetValueExW(
                self.0,
                w(name).as_ptr(),
                0,
                kind,
                data.as_ptr(),
                data.len() as u32,
            )
        };
        if r == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(r))
        }
    }
}
pub fn filetime() -> u64 {
    let mut t = 0;
    unsafe { GetSystemTimeAsFileTime(&mut t) };
    t
}
pub fn clock() -> String {
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(&mut t) };
    format!("{:02}/{:02}/{} {:02}:{:02}", t[3], t[1], t[0], t[4], t[5])
}
pub fn language() -> u16 {
    unsafe { GetUserDefaultUILanguage() }
}
pub fn admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}
/// (raíz, etiqueta, total, libre)
pub fn drives() -> Vec<(String, String, u64, u64)> {
    let mut out = vec![];
    unsafe {
        // Sin avisos de «inserte un disco» en lectores vacíos.
        let old = SetErrorMode(1);
        let mask = GetLogicalDrives();
        for i in 0..26u8 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let root = format!("{}:\\", (b'A' + i) as char);
            let r = w(&root);
            if !matches!(GetDriveTypeW(r.as_ptr()), 2 | 3) {
                continue;
            }
            let (mut avail, mut total, mut free) = (0, 0, 0);
            if GetDiskFreeSpaceExW(r.as_ptr(), &mut avail, &mut total, &mut free) == 0 {
                continue;
            }
            let mut name = [0u16; 256];
            let nul = std::ptr::null_mut;
            GetVolumeInformationW(
                r.as_ptr(),
                name.as_mut_ptr(),
                256,
                nul(),
                nul(),
                nul(),
                std::ptr::null_mut(),
                0,
            );
            out.push((root, text(&name), total, avail));
        }
        SetErrorMode(old);
    }
    out
}
/// Abre un programa con el permiso que necesite y, si se pide, espera a que acabe.
pub fn launch(file: &str, params: &str, verb: Option<&str>, wait: bool) -> Result<u32, String> {
    start(file, params, verb, wait, 1)
}
/// Igual, sin que se vea su ventana. Siempre espera y devuelve el resultado.
pub fn launch_hidden(file: &str, params: &str, verb: &str) -> Result<u32, String> {
    start(file, params, Some(verb), true, 0)
}
fn start(file: &str, params: &str, verb: Option<&str>, wait: bool, show: i32) -> Result<u32, String> {
    let (f, p, v) = (w(file), w(params), w(verb.unwrap_or("open")));
    unsafe {
        CoInitializeEx(std::ptr::null(), 2 | 4);
        let mut e: Exec = std::mem::zeroed();
        e.size = std::mem::size_of::<Exec>() as u32;
        // Conserva el proceso y no abre avisos propios de Windows.
        e.mask = 0x40 | 0x400 | 0x100;
        e.verb = v.as_ptr();
        e.file = f.as_ptr();
        e.params = p.as_ptr();
        e.show = show;
        if ShellExecuteExW(&mut e) == 0 {
            let err = io::Error::last_os_error();
            return Err(if err.raw_os_error() == Some(1223) {
                tr("Cancelado en el aviso de permisos de Windows.").into()
            } else {
                tf!(
                    "Windows no pudo abrirlo. {err}",
                    "Windows could not open it. {err}"
                )
            });
        }
        if e.process == 0 {
            return Ok(0);
        }
        let mut code = 0;
        if wait {
            WaitForSingleObject(e.process, u32::MAX);
            GetExitCodeProcess(e.process, &mut code);
        }
        CloseHandle(e.process);
        Ok(code)
    }
}
/// Aviso de que esta ventana sustituye a otra que se está cerrando.
pub const RELAY: &str = "--relevo";
/// Reserva el nombre de la app en la sesión. Si ya hay una ventana abierta la
/// trae delante y devuelve `false`. El instalador consulta el mismo nombre.
pub fn only_one(relay: bool) -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(sec: *const u8, own: i32, name: *const u16) -> isize;
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        fn IsIconic(h: isize) -> i32;
        fn ShowWindow(h: isize, how: i32) -> i32;
        fn SetForegroundWindow(h: isize) -> i32;
    }
    let name = w("RustClean_en_uso");
    // En el relevo, la ventana anterior tarda un momento en cerrarse.
    for turn in 0.. {
        let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        let err = io::Error::last_os_error().raw_os_error();
        // 183: ya existe. 5: existe y es de una ventana con más permisos.
        if !matches!(err, Some(183 | 5)) {
            // Se conserva hasta que termina el proceso.
            return true;
        }
        if h != 0 {
            unsafe { CloseHandle(h) };
        }
        if !relay || turn >= 50 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    unsafe {
        let h = FindWindowW(w("Window Class").as_ptr(), w("RustClean").as_ptr());
        if h != 0 {
            if IsIconic(h) != 0 {
                ShowWindow(h, 9);
            }
            SetForegroundWindow(h);
        }
    }
    false
}
/// Envía un archivo a la papelera de Windows.
pub fn recycle(p: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    // Lista terminada en doble cero. SHFileOperation no admite rutas verbatim.
    let from: Vec<u16> = p.as_os_str().encode_wide().chain([0, 0]).collect();
    if from.len() > 260 {
        return Err(tr("La ruta es demasiado larga para la papelera.").into());
    }
    unsafe {
        CoInitializeEx(std::ptr::null(), 2 | 4);
        let mut o: FileOp = std::mem::zeroed();
        o.func = 3;
        o.from = from.as_ptr();
        // Deshacer, sin progreso ni errores propios, avisando si no cabe en la papelera.
        o.flags = 0x40 | 0x10 | 0x4 | 0x400 | 0x4000;
        let r = SHFileOperationW(&mut o);
        if o.aborted != 0 {
            return Err(tr("Operación cancelada.").into());
        }
        if r != 0 {
            return Err(tf!(
                "Windows no pudo enviarlo a la papelera (0x{r:X}).",
                "Windows could not send it to the Recycle Bin (0x{r:X})."
            ));
        }
    }
    if p.exists() {
        return Err(tr("El archivo sigue en su sitio.").into());
    }
    Ok(())
}
/// ¿Es un disco interno?
pub fn fixed(unit: &str) -> bool {
    unsafe { GetDriveTypeW(w(&format!("{unit}\\")).as_ptr()) == 3 }
}
/// ¿Gira el disco de la unidad? Nada si el disco no lo dice.
pub fn spins(unit: &str) -> Option<bool> {
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(n: *const u16, a: u32, s: u32, p: *const u8, d: u32, f: u32, t: isize) -> isize;
        fn DeviceIoControl(h: isize, c: u32, i: *const u32, n: u32, o: *mut u8, m: u32, r: *mut u32, v: *mut u8) -> i32;
    }
    unsafe {
        let h = CreateFileW(w(&format!("\\\\.\\{unit}")).as_ptr(), 0, 3, std::ptr::null(), 3, 0, 0);
        if h == -1 {
            return None;
        }
        // Consulta de penalización por búsqueda: versión, tamaño y respuesta.
        let (query, mut out, mut n) = ([7u32, 0, 0], [0u8; 12], 0);
        let ok = DeviceIoControl(h, 0x2D1400, query.as_ptr(), 12, out.as_mut_ptr(), 12, &mut n, null_mut());
        CloseHandle(h);
        (ok != 0 && n >= 9).then(|| out[8] != 0)
    }
}
/// Orden interna: crear un punto de restauración y salir.
pub const POINT: &str = "--punto-de-restauracion";
/// Crea el punto. Devuelve 0 o el código de error de Windows.
pub fn restore_point() -> i32 {
    #[repr(C, packed(1))]
    struct Info {
        event: u32,
        kind: u32,
        number: i64,
        text: [u16; 256],
    }
    #[repr(C, packed(1))]
    struct Status {
        code: u32,
        number: i64,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(n: *const u16, f: isize, flags: u32) -> isize;
        fn GetProcAddress(m: isize, n: *const u8) -> *const u8;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeSecurity(
            sd: *const u8, n: i32, svc: *const u8, r: *const u8, authn: u32, imp: u32, list: *const u8, caps: u32, r2: *const u8,
        ) -> i32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn RegDeleteValueW(k: Hkey, n: *const u16) -> i32;
    }
    const KEY: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\SystemRestore";
    const PAUSE: &str = "SystemRestorePointCreationFrequency";
    unsafe {
        // Solo desde System32: nunca una copia que esté junto al programa.
        let m = LoadLibraryExW(w("srclient.dll").as_ptr(), 0, 0x800);
        let f = if m == 0 { std::ptr::null() } else { GetProcAddress(m, c"SRSetRestorePointW".as_ptr().cast()) };
        if f.is_null() {
            return 126;
        }
        let set: extern "system" fn(*const Info, *mut Status) -> i32 = std::mem::transmute(f);
        // Restaurar sistema llama de vuelta a este proceso y necesita COM abierto.
        CoInitializeEx(std::ptr::null(), 0);
        let nul = std::ptr::null;
        CoInitializeSecurity(nul(), -1, nul(), nul(), 6, 2, nul(), 0, nul());
        // Windows se salta el punto si ya hay otro de las últimas 24 horas. Este valor
        // documentado lo evita; al acabar se deja como estaba.
        let before = Key::open(HKLM, KEY).and_then(|k| k.number(PAUSE));
        let key = Key::create(HKLM, KEY).ok();
        if let Some(k) = &key {
            let _ = k.set_number(PAUSE, 0);
        }
        let mut info = Info { event: 100, kind: 12, number: 0, text: [0; 256] };
        let mut text = [0u16; 256];
        for (o, c) in text.iter_mut().zip("RustClean".encode_utf16()) {
            *o = c;
        }
        info.text = text;
        let mut st = Status { code: 0, number: 0 };
        let mut code = 0;
        if set(&info, &mut st) == 0 {
            code = match st.code {
                0 => 1,
                n => n as i32,
            };
        } else {
            info.event = 101;
            info.number = st.number;
            set(&info, &mut st);
        }
        if let Some(k) = &key {
            match before {
                Some(n) => {
                    let _ = k.set_number(PAUSE, n);
                }
                None => {
                    RegDeleteValueW(k.0, w(PAUSE).as_ptr());
                }
            }
        }
        code
    }
}
/// Icono de un programa, DLL o .ico en píxeles, a `side` de lado.
pub fn icon(file: &str, index: i32, side: u32) -> Option<crate::Pixels> {
    #[repr(C)]
    struct IconInfo {
        icon: i32,
        x: u32,
        y: u32,
        mask: isize,
        color: isize,
    }
    #[repr(C)]
    struct Header {
        size: u32,
        w: i32,
        h: i32,
        planes: u16,
        bits: u16,
        rest: [u32; 6],
        // GetDIBits puede escribir aquí la tabla de colores.
        table: [u32; 256],
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHDefExtractIconW(f: *const u16, i: i32, flags: u32, big: *mut isize, small: *mut isize, size: u32) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetIconInfo(h: isize, i: *mut IconInfo) -> i32;
        fn DestroyIcon(h: isize) -> i32;
        fn GetDC(h: isize) -> isize;
        fn ReleaseDC(h: isize, dc: isize) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn GetDIBits(dc: isize, b: isize, y: u32, n: u32, out: *mut u8, i: *mut Header, usage: u32) -> i32;
        fn DeleteObject(o: isize) -> i32;
    }
    if !Path::new(file).is_file() {
        return None;
    }
    // Se pide un tamaño que los iconos suelen traer dibujado y luego se ajusta.
    let real = [32u32, 48, 256].into_iter().find(|n| *n >= side).unwrap_or(256);
    let (mut h, mut info) = (0, IconInfo { icon: 0, x: 0, y: 0, mask: 0, color: 0 });
    let n = real as usize;
    let (mut px, mut mask) = (vec![0u8; n * n * 4], vec![0u8; n * n * 4]);
    unsafe {
        if SHDefExtractIconW(w(file).as_ptr(), index, 0, &mut h, null_mut(), real) != 0 || h == 0 {
            return None;
        }
        let mut ok = GetIconInfo(h, &mut info) != 0 && info.color != 0;
        if ok {
            let head = || Header {
                size: 40,
                w: real as i32,
                h: -(real as i32),
                planes: 1,
                bits: 32,
                rest: [0; 6],
                table: [0; 256],
            };
            let dc = GetDC(0);
            ok = GetDIBits(dc, info.color, 0, real, px.as_mut_ptr(), &mut head(), 0) == real as i32;
            // Los iconos antiguos no traen transparencia propia: la da la máscara.
            if ok && px.chunks(4).all(|p| p[3] == 0) {
                ok = GetDIBits(dc, info.mask, 0, real, mask.as_mut_ptr(), &mut head(), 0) == real as i32;
                for (p, m) in px.chunks_mut(4).zip(mask.chunks(4)) {
                    p[3] = if m[0] == 0 { 255 } else { 0 };
                }
            }
            ReleaseDC(0, dc);
        }
        for o in [info.color, info.mask] {
            if o != 0 {
                DeleteObject(o);
            }
        }
        DestroyIcon(h);
        // Un icono del todo transparente no enseña nada: mejor la inicial.
        if !ok || px.chunks(4).all(|p| p[3] == 0) {
            return None;
        }
    }
    let mut out = crate::Pixels::new(real, real);
    for (o, p) in out.make_mut_slice().iter_mut().zip(px.chunks(4)) {
        *o = slint::Rgba8Pixel::new(p[2], p[1], p[0], p[3]);
    }
    Some(if real == side { out } else { crate::shrink(&out, side) })
}
/// Versión que lleva escrita un programa: 131.0.6778.86.
pub fn version(p: &Path) -> Option<Vec<u64>> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "version")]
    extern "system" {
        fn GetFileVersionInfoSizeW(f: *const u16, z: *mut u32) -> u32;
        fn GetFileVersionInfoW(f: *const u16, z: u32, n: u32, d: *mut u8) -> i32;
        fn VerQueryValueW(d: *const u8, s: *const u16, out: *mut *const u32, n: *mut u32) -> i32;
    }
    let f: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let n = GetFileVersionInfoSizeW(f.as_ptr(), null_mut());
        if n == 0 {
            return None;
        }
        // En palabras de 32 bits para que el bloque quede alineado.
        let mut d = vec![0u32; n as usize / 4 + 1];
        if GetFileVersionInfoW(f.as_ptr(), 0, n, d.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let (mut info, mut len) = (std::ptr::null(), 0);
        if VerQueryValueW(d.as_ptr().cast(), w("\\").as_ptr(), &mut info, &mut len) == 0 || len < 16 {
            return None;
        }
        let (hi, lo) = (u64::from(*info.add(2)), u64::from(*info.add(3)));
        Some(vec![hi >> 16, hi & 0xffff, lo >> 16, lo & 0xffff])
    }
}
/// Descargas, Documentos, Escritorio, Imágenes, Vídeos y Música reales.
pub fn user_folders() -> Vec<std::path::PathBuf> {
    let ids = [
        Guid(
            0x374DE290,
            0x123F,
            0x4565,
            [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B],
        ),
        Guid(
            0xFDD39AD0,
            0x238F,
            0x46AF,
            [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7],
        ),
        Guid(
            0xB4BFCC3A,
            0xDB2C,
            0x424C,
            [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41],
        ),
        Guid(
            0x33E28130,
            0x4E1E,
            0x4676,
            [0x83, 0x5A, 0x98, 0x39, 0x5C, 0x3B, 0xC3, 0xBB],
        ),
        Guid(
            0x18989B1D,
            0x99B5,
            0x455B,
            [0x84, 0x1C, 0xAB, 0x7C, 0x74, 0xE4, 0xDD, 0xFC],
        ),
        Guid(
            0x4BD8D571,
            0x6D19,
            0x48D3,
            [0xBE, 0x97, 0x42, 0x22, 0x20, 0x08, 0x0E, 0x43],
        ),
    ];
    let mut out = vec![];
    for id in &ids {
        let mut p = std::ptr::null_mut();
        unsafe {
            if SHGetKnownFolderPath(id, 0, 0, &mut p) == 0 && !p.is_null() {
                let mut n = 0;
                while *p.add(n) != 0 {
                    n += 1;
                }
                out.push(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)).into());
            }
            CoTaskMemFree(p);
        }
    }
    out
}
