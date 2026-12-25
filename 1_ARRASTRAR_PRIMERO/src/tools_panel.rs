//! Páginas de sistema: programas, actualizaciones, inicio, discos,
//! archivos grandes y duplicados.
use crate::{
    lang::tr,
    system::{self, Act, Entry},
    App, ToolRow,
};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
#[derive(Default)]
struct Data {
    version: u64,
    list: Vec<Entry>,
    shown: Vec<Entry>,
    pending: Vec<Entry>,
    error: String,
    cancel: Arc<AtomicBool>,
    /// Detiene una tanda al terminar el programa que esté en marcha.
    halt: Arc<AtomicBool>,
}
thread_local! {static DATA:RefCell<Data>=RefCell::default();}
pub fn invalidate(a: &App) {
    DATA.with_borrow_mut(|d| {
        // Detiene una búsqueda de archivos que siga en marcha.
        d.cancel.store(true, Ordering::Relaxed);
        *d = Data {
            version: d.version + 1,
            ..Data::default()
        }
    });
    a.set_fetching(false);
    a.set_tool_scroll(0.);
    a.set_pending("".into());
}
fn matches(x: &Entry, q: &str) -> bool {
    q.is_empty() || x.name.to_lowercase().contains(q) || x.detail.to_lowercase().contains(q)
}
fn update(a: &App) {
    DATA.with_borrow_mut(|d| {
        let q = a.get_filter().trim().to_lowercase();
        let results: Vec<_> = d.list.iter().filter(|x| matches(x, &q)).collect();
        let total = results.len();
        let bytes: u64 = results.iter().map(|x| x.bytes).sum();
        d.shown = results.into_iter().cloned().collect();
        a.set_tools(ModelRc::new(VecModel::from(
            d.shown
                .iter()
                .map(|x| ToolRow {
                    name: x.name.as_str().into(),
                    desc: x.detail.as_str().into(),
                    button: x.button.into(),
                    initial: if x.used >= 0 {
                        "HD".into()
                    } else {
                        x.name
                            .chars()
                            .take(1)
                            .collect::<String>()
                            .to_uppercase()
                            .into()
                    },
                    percent: x.used.max(0),
                    pic: x.icon.is_some(),
                    state: x.on.map_or(0, |on| if on { 1 } else { 2 }),
                    icon: x.icon.clone().map(slint::Image::from_rgba8).unwrap_or_default(),
                })
                .collect::<Vec<_>>(),
        )));
        a.set_bulk(match a.get_page() {
            6 | 10 => total > 0,
            12 => d.shown.iter().any(|x| x.stale),
            _ => false,
        });
        let sum = if bytes > 0 && a.get_page() != 6 {
            format!("   ·   {}", crate::size(bytes))
        } else {
            String::new()
        };
        let word = if total == 1 {
            tr("resultado")
        } else {
            tr("resultados")
        };
        let lit = d.shown.iter().filter(|x| x.on == Some(true)).count();
        a.set_count_label(if a.get_page() == 12 && bytes > 0 {
            tf!("{total} {word}   ·   {} se pueden recuperar", "{total} {word}   ·   {} can be recovered", crate::size(bytes))
        } else if a.get_page() == 7 && total > 0 {
            tf!("Activados: {lit}   ·   Desactivados: {}", "Enabled: {lit}   ·   Disabled: {}", total - lit)
        } else {
            format!("{} {word}{sum}", crate::num(total))
        }.into());
        let empty = if a.get_fetching() {
            if a.get_page() == 12 {
                tr("Buscando copias de Chrome en tu usuario y en los programas instalados…")
            } else if a.get_page() >= 9 {
                tr("Buscando en tus carpetas personales…")
            } else {
                tr("Consultando el sistema…")
            }
        } else if !d.error.is_empty() {
            d.error.as_str()
        } else if !q.is_empty() {
            tr("No hay coincidencias.")
        } else {
            match a.get_page() {
                6 => tr("WinGet no ha encontrado actualizaciones en este origen."),
                9 => tr("No hay archivos de más de 100 MB en tus carpetas personales."),
                10 => tr("No hay copias idénticas de más de 1 MB."),
                12 => tr("No se ha encontrado ningún Chrome."),
                _ => tr("No hay entradas disponibles."),
            }
        };
        a.set_empty_text(empty.into());
    });
}
fn header(page: i32) -> (&'static str, &'static str) {
    match page {
        5 => (
            tr("Programas instalados"),
            tr("Todos los programas registrados en Windows. Se abre el desinstalador de cada uno."),
        ),
        6 => (
            tr("Actualizaciones disponibles"),
            tr("Se descargan e instalan desde aquí, sin ventanas de consola. Siempre confirmas antes."),
        ),
        7 => (
            tr("Programas que se abren solos"),
            tr("Desactiva lo que no necesites al encender. No se borra nada y puedes volver a activarlo."),
        ),
        8 => (
            tr("Unidades y espacio libre"),
            tr("Windows elige lo mejor para cada disco: desfragmenta los duros y optimiza los SSD sin desgastarlos."),
        ),
        9 => (
            tr("Archivos de más de 100 MB"),
            tr("Descargas, Documentos, Escritorio, Imágenes, Vídeos y Música."),
        ),
        12 => (
            tr("Chrome repetidos y ocultos"),
            tr("Chrome viejos, los que bajan otros programas y las ventanas propias de tus apps. El que usas no se toca."),
        ),
        _ => (
            tr("Copias idénticas"),
            tr("Se conserva siempre la más antigua. Los shows y proyectos nunca se proponen."),
        ),
    }
}
fn load(a: &App) {
    if a.get_acting() {
        return;
    }
    let page = a.get_page();
    invalidate(a);
    let (generation, cancel) = DATA.with_borrow(|d| (d.version, d.cancel.clone()));
    let (title, note) = header(page);
    a.set_tool_title(title.into());
    a.set_tool_note(note.into());
    a.set_fetching(true);
    update(a);
    let w = a.as_weak();
    let side = (32. * a.window().scale_factor()).round().clamp(16., 256.) as u32;
    std::thread::spawn(move || {
        let result = system::inventory(page, &cancel);
        // La lista sale enseguida; los iconos llegan después, todos a la vez.
        let drawn = result.as_ref().ok().filter(|_| page == 5).cloned();
        let later = w.clone();
        let _ = w.upgrade_in_event_loop(move |a| {
            if !DATA.with_borrow(|d| generation == d.version) || a.get_page() != page {
                return;
            }
            a.set_fetching(false);
            DATA.with_borrow_mut(|d| match result {
                Ok(items) => d.list = items,
                Err(e) => d.error = e,
            });
            update(&a);
        });
        if page == 12 {
            // Lo conocido ya está en pantalla. Falta mirar en las carpetas personales.
            let more = later.clone();
            let _ = more.upgrade_in_event_loop(move |a| {
                if DATA.with_borrow(|d| generation == d.version) && !a.get_acting() {
                    a.set_tool_note(tr("Lista preparada. Miro también en Descargas, Documentos y Escritorio…").into());
                }
            });
            let extra = system::chromes(true, &cancel).unwrap_or_default();
            let _ = later.upgrade_in_event_loop(move |a| {
                if DATA.with_borrow(|d| generation == d.version) {
                    DATA.with_borrow_mut(|d| d.list.extend(extra));
                    if !a.get_acting() {
                        a.set_tool_note(header(12).1.into());
                    }
                    update(&a);
                }
            });
            return;
        }
        let Some(mut list) = drawn else { return };
        system::load_icons(&mut list, side, &cancel);
        let _ = later.upgrade_in_event_loop(move |a| {
            if DATA.with_borrow(|d| generation == d.version && d.list.len() == list.len()) {
                DATA.with_borrow_mut(|d| d.list = list);
                update(&a);
            }
        });
    });
}
fn ask(a: &App, rows: Vec<Entry>) {
    let Some(first) = rows.first() else { return };
    let update = matches!(first.act, Act::Update(_));
    let text = if rows.len() > 1 && update {
        let names: Vec<_> = rows.iter().take(6).map(|r| r.name.as_str()).collect();
        tf!(
            "{} programas: {}{}.\n\nCierra los que tengas abiertos. Al continuar aceptas la licencia de cada uno. Se instalan en segundo plano y Windows puede pedir permiso.",
            "{} programs: {}{}.\n\nClose any that are open. By continuing you accept each one's license. They install in the background and Windows may ask for permission.",
            rows.len(),
            names.join(", "),
            if rows.len() > 6 { "…" } else { "" }
        )
    } else if a.get_page() == 12 && rows.len() > 1 {
        let bytes: u64 = rows.iter().map(|r| r.bytes).sum();
        tf!(
            "{} copias antiguas · {}\n\nDe cada origen se queda la más nueva y tu Chrome no se toca. Antes de quitar cada una se comprueba que no esté abierta. Podrás recuperarlas desde la papelera.",
            "{} old copies · {}\n\nThe newest one from each source stays and your Chrome is not touched. Before removing each one it is checked that it isn't open. You can recover them from the Recycle Bin.",
            rows.len(),
            crate::size(bytes)
        )
    } else if rows.len() > 1 {
        let bytes: u64 = rows.iter().map(|r| r.bytes).sum();
        tf!(
            "{} copias · {}\n\nDe cada archivo se queda una copia en tu disco. Antes de retirar cada una se vuelve a comparar entera con la que se conserva. Podrás recuperarlas desde la papelera.",
            "{} copies · {}\n\nOne copy of each file stays on your disk. Before removing each one it is fully compared again with the one being kept. You can recover them from the Recycle Bin.",
            rows.len(),
            crate::size(bytes)
        )
    } else {
        let note = match &first.act {
            Act::Uninstall { .. } => tr("Se abrirá su desinstalador. Puede eliminar ajustes y datos, y no se puede deshacer desde Cuarentena."),
            Act::Chrome { data: true, .. } => tr("Aquí puede haber marcadores, contraseñas o ajustes guardados. Si es la ventana de una app, la próxima vez empezará de cero. Podrás recuperarla desde la papelera."),
            Act::Optimize(_) => tr("Puede tardar de unos segundos a varias horas, según el disco. Puedes seguir usando el equipo. Windows pedirá permiso de administrador."),
            Act::RestorePoint => tr("Guarda el estado de Windows para poder volver atrás si algo falla. No copia tus documentos. Tarda uno o dos minutos y Windows pedirá permiso de administrador."),
            Act::Chrome { .. } => tr("Podrás recuperarla desde la papelera. Si algún programa la necesita, tendrá que volver a descargarla. Tus marcadores y contraseñas no están aquí."),
            Act::Recycle { .. } => tr("Podrás recuperarlo desde la papelera de Windows."),
            _ => tr("Cierra el programa antes. Al continuar aceptas su licencia. Se instala en segundo plano y Windows puede pedir permiso."),
        };
        format!("{}\n{}\n\n{note}", first.name, first.detail)
    };
    let text = match first.act {
        Act::RestorePoint => text.trim_start_matches(first.name.as_str()).trim_start().to_string(),
        _ => text.replace("\n\n\n", "\n\n"),
    };
    if a.get_page() == 8 {
        let point = first.act == Act::RestorePoint;
        a.set_ask_title(if point { tr("Crear punto de restauración") } else { tr("Optimizar unidad") }.into());
        a.set_ask_yes(if point { tr("Sí, crear") } else { tr("Sí, optimizar") }.into());
    }
    a.set_pending(text.into());
    DATA.with_borrow_mut(|d| d.pending = rows);
}
fn execute(a: &App) {
    if a.get_acting() {
        return;
    }
    let rows = DATA.with_borrow_mut(|d| std::mem::take(&mut d.pending));
    if rows.is_empty() {
        return;
    }
    let page = a.get_page();
    a.set_stoppable(rows.len() > 1);
    a.set_halting(false);
    let halt = Arc::new(AtomicBool::new(false));
    DATA.with_borrow_mut(|d| d.halt = halt.clone());
    a.set_acting(true);
    match page {
        5 => {
            a.set_tool_title(tr("Esperando al desinstalador…").into());
            a.set_tool_note(
                tr("Completa los pasos en su ventana. La lista se actualizará al terminar.").into(),
            );
        }
        8 => a.set_tool_title(
            if rows[0].act == Act::RestorePoint {
                tr("Creando punto de restauración…")
            } else {
                tr("Optimizando…")
            }
            .into(),
        ),
        6 => {
            a.set_tool_title(tr("Actualizando…").into());
            a.set_tool_note(tr("Preparando").into());
        }
        9 | 10 | 12 => a.set_tool_title(tr("Enviando a la papelera…").into()),
        _ => (),
    }
    let weak = a.as_weak();
    std::thread::spawn(move || {
        let total = rows.len();
        let mut done = vec![];
        let mut last = Err(tr("Sin cambios.").to_string());
        let mut errors: Vec<(String, String)> = vec![];
        let mut halted = false;
        for (i, row) in rows.iter().enumerate() {
            if halt.load(Ordering::Relaxed) {
                halted = true;
                break;
            }
            if total > 1 {
                let msg = tf!("{} de {total} · {}", "{} of {total} · {}", i + 1, row.name);
                let _ = weak.upgrade_in_event_loop(move |a| a.set_tool_note(msg.into()));
            }
            let prefix = if total > 1 {
                tf!("{} de {total} · {}", "{} of {total} · {}", i + 1, row.name)
            } else {
                row.name.clone()
            };
            let shown = std::cell::Cell::new(("", -2f32));
            last = system::apply(row, &|(phase, percent)| {
                // Solo se avisa a la interfaz cuando cambia algo visible.
                if shown.replace((phase, percent.round())) == (phase, percent.round()) {
                    return;
                }
                let msg = if percent >= 0. {
                    format!("{prefix} · {phase} {percent:.0} %")
                } else {
                    format!("{prefix} · {phase}…")
                };
                let _ = weak.upgrade_in_event_loop(move |a| {
                    a.set_tool_progress(percent);
                    a.set_tool_note(msg.into());
                });
            });
            match &last {
                Ok(_) => done.push(row.act.clone()),
                Err(e) => errors.push((row.name.clone(), e.clone())),
            }
        }
        let bytes: u64 = rows
            .iter()
            .filter(|r| done.contains(&r.act))
            .map(|r| r.bytes)
            .sum();
        let _ = weak.upgrade_in_event_loop(move |a| {
            a.set_acting(false);
            a.set_tool_progress(-1.);
            finish(&a, page, &rows, done, last, &errors, halted, bytes);
            if a.get_closing() {
                let _ = slint::quit_event_loop();
            }
        });
    });
}
fn finish(
    a: &App,
    page: i32,
    rows: &[Entry],
    done: Vec<Act>,
    last: Result<String, String>,
    errors: &[(String, String)],
    halted: bool,
    bytes: u64,
) {
    let (title, note) = header(page);
    a.set_tool_title(title.into());
    a.set_tool_note(note.into());
    let row = &rows[0];
    let action = match &row.act {
        Act::Uninstall { .. } => tr("Desinstalación"),
        Act::Update(_) => tr("Actualización"),
        Act::Startup { enable: true, .. } => tr("Inicio activado"),
        Act::Startup { .. } => tr("Inicio desactivado"),
        Act::Optimize(_) => tr("Optimizar unidad"),
        Act::RestorePoint => tr("Punto de restauración"),
        _ => tr("Papelera"),
    };
    let status = match &last {
        _ if rows.len() > 1 => {
            // Se nombra cada uno que ha fallado, con su motivo.
            let mut tail = String::new();
            for (name, why) in errors.iter().take(3) {
                tail += &tf!("\nSin completar: {name}. {why}", "\nNot completed: {name}. {why}");
            }
            if errors.len() > 3 {
                tail += &tf!("\nY {} más.", "\nAnd {} more.", errors.len() - 3);
            }
            if halted {
                let left = rows.len() - done.len() - errors.len();
                tail += &tf!("\nDetenido: {left} sin empezar.", "\nStopped: {left} not started.");
            }
            if matches!(row.act, Act::Update(_)) {
                tf!(
                    "{} de {} programas actualizados{tail}",
                    "{} of {} programs updated{tail}",
                    done.len(),
                    rows.len()
                )
            } else {
                tf!(
                    "{} copias retiradas · {}{tail}",
                    "{} copies removed · {}{tail}",
                    done.len(),
                    crate::size(bytes)
                )
            }
        }
        Ok(s) => s.clone(),
        Err(e) => e.clone(),
    };
    let line = if rows.len() > 1 {
        format!("{action} · {status}")
    } else {
        format!("{action} · {}\n{status}", row.name)
    };
    // Un cambio fallido no se apunta como hecho.
    if done.is_empty() {
        crate::record(
            a,
            &tf!(
                "Sin cambios · {}",
                "No changes · {}",
                line.replace(action, "").trim_start_matches(" · ")
            ),
        );
    } else {
        crate::record(a, &line);
    }
    // El título del aviso ya dice qué se ha hecho.
    a.set_heading(action.into());
    let text = if rows.len() > 1 {
        status.clone()
    } else {
        format!("{}\n{status}", row.name)
    };
    if a.get_closing() {
        return;
    }
    match page {
        7 if last.is_ok() => {
            // Interruptor: se ve en la propia fila, sin ventana que cerrar.
            DATA.with_borrow_mut(|d| {
                for e in d.list.iter_mut().filter(|e| e.act == row.act) {
                    if let Act::Startup { enable, .. } = &mut e.act {
                        let on = *enable;
                        *enable = !on;
                        e.button = if on { tr("Desactivar") } else { tr("Activar") };
                        e.on = Some(on);
                    }
                }
            });
            a.set_tool_note(format!("{} · {status}", row.name).into());
            update(a);
        }
        9 | 10 | 12 => {
            DATA.with_borrow_mut(|d| d.list.retain(|e| !done.contains(&e.act)));
            update(a);
            if last.is_ok() && rows.len() == 1 {
                a.set_tool_note(format!("{} · {status}", row.name).into());
            } else {
                a.set_message(text.into());
            }
        }
        7 => a.set_message(text.into()),
        _ => {
            a.set_message(text.into());
            load(a);
        }
    }
}
pub fn setup(a: &App) {
    a.set_windows(cfg!(windows));
    let w = a.as_weak();
    a.on_load_tool(move || load(&w.unwrap()));
    let w = a.as_weak();
    a.on_find_tool(move || update(&w.unwrap()));
    let w = a.as_weak();
    a.on_settings(move || {
        let a = w.unwrap();
        if matches!(a.get_page(), 6 | 10 | 12) {
            let page = a.get_page();
            let q = a.get_filter().trim().to_lowercase();
            let all = DATA.with_borrow(|d| {
                d.list
                    .iter()
                    .filter(|x| matches(x, &q) && (page != 12 || x.stale))
                    .cloned()
                    .collect::<Vec<_>>()
            });
            ask(&a, all);
        } else if let Err(e) = system::settings(a.get_page()) {
            a.set_message(e.into())
        }
    });
    let w = a.as_weak();
    a.on_restore_point(move || {
        let a = w.unwrap();
        if !a.get_acting() {
            ask(&a, vec![system::restore_point()]);
        }
    });
    let w = a.as_weak();
    a.on_locate(move |i| {
        let file = DATA.with_borrow(|d| d.shown.get(i as usize).and_then(|e| e.file().cloned()));
        if let Some(Err(e)) = file.map(|p| system::reveal(&p)) {
            w.unwrap().set_message(e.into())
        }
    });
    let w = a.as_weak();
    a.on_inspect(move |i| {
        let a = w.unwrap();
        let row = DATA.with_borrow(|d| d.shown.get(i as usize).cloned());
        let Some(row) = row else { return };
        if a.get_acting() || row.act == Act::None {
            return;
        }
        if row.act == Act::Elevate {
            match system::elevate(a.get_page()) {
                Ok(()) => {
                    let _ = slint::quit_event_loop();
                }
                Err(e) => a.set_message(e.into()),
            }
            return;
        }
        if matches!(row.act, Act::Startup { .. }) {
            // Reversible con el mismo botón: no hace falta confirmar.
            DATA.with_borrow_mut(|d| d.pending = vec![row]);
            execute(&a);
        } else {
            ask(&a, vec![row]);
        }
    });
    let w = a.as_weak();
    a.on_halt(move || {
        DATA.with_borrow(|d| d.halt.store(true, Ordering::Relaxed));
        w.unwrap().set_halting(true);
    });
    let w = a.as_weak();
    a.on_execute_tool(move || execute(&w.unwrap()));
}
