use engine::{Item, Job, Op, Places, Report, GROUPS, NAMES};
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Instant,
};
#[derive(Default)]
struct State {
    scan: Report,
    vault: Report,
    log: Vec<String>,
    visible: Vec<usize>,
    freed: u64,
}
/// Valor de `detail` para ver todas las categorías juntas.
const ALL: i32 = 8;
fn places() -> Option<Places> {
    static P: std::sync::OnceLock<Option<Places>> = std::sync::OnceLock::new();
    P.get_or_init(|| Places::system(system::admin())).clone()
}
thread_local! {static STATE:RefCell<State>=RefCell::default();}
/// Recuento de la selección y botones que dependen de ella.
fn selection(a: &App, s: &State) {
    let r = if a.get_page() == 4 { &s.vault } else { &s.scan };
    let (mut selected, mut total, mut direct, mut kept) = (0usize, 0, 0usize, 0);
    for item in r.rows.iter().filter(|r| r.selected) {
        selected += 1;
        total += item.bytes;
        if item.direct {
            direct += 1;
            kept += item.bytes;
        }
    }
    a.set_picked(selected > 0);
    a.set_action_label(
        format!(
            "{} {} · {}",
            num(selected),
            if selected == 1 {
                tr("seleccionado")
            } else {
                tr("seleccionados")
            },
            size(total)
        )
        .into(),
    );
    a.set_direct_note(
        match direct {
            0 => String::new(),
            1 => tr(" Con Cuarentena, 1 elemento del sistema o de la papelera no se tocará.").into(),
            _ => tf!(
                " Con Cuarentena, {} elementos del sistema o de la papelera no se tocarán.",
                " With Quarantine, {} system or Recycle Bin items will be left alone.",
                num(direct)
            ),
        }
        .into(),
    );
    a.set_direct_store(
        match direct {
            0 => String::new(),
            1 => tr(" 1 elemento del sistema o de la papelera no se tocará.").into(),
            _ => tf!(
                " {} elementos del sistema o de la papelera no se tocarán.",
                " {} system or Recycle Bin items will be left alone.",
                num(direct)
            ),
        }
        .into(),
    );
    a.set_store_label(format!("{} · {}", count(selected - direct), size(total - kept)).into());
    a.set_storable(selected > direct);
}
fn mark(x: &Item) -> i32 {
    if x.eligible {
        i32::from(x.selected)
    } else {
        2
    }
}
/// Ruta completa y motivo, para el botón «i».
fn details(vault: bool, x: &Item) -> String {
    let full = places().and_then(|p| {
        if vault {
            Some(p.local.join(engine::STORE).join(&x.path))
        } else {
            p.real(&x.path)
        }
    });
    let full = full.map_or_else(
        || tr("Papelera de reciclaje de Windows").into(),
        |p| p.display().to_string(),
    );
    if x.why.is_empty() {
        full
    } else {
        format!("{full}\n{}", tr(x.why))
    }
}
fn describe(vault: bool, x: &Item) -> String {
    // En cuarentena, la primera carpeta es el número interno del lote.
    let shown: std::path::PathBuf = x.path.iter().skip(usize::from(vault)).collect();
    let path = if x.path == std::path::Path::new(engine::BIN) {
        tr("Papelera de reciclaje de Windows").into()
    } else {
        shown.to_string_lossy()
    };
    let path = path
        .replace('@', "")
        .replace('\\', "/");
    let long = path.chars().count();
    let short = if long > 71 {
        format!("…{}", path.chars().skip(long - 70).collect::<String>())
    } else {
        path
    };
    // El lote lleva en el nombre el momento en que se guardó.
    let date = x
        .path
        .iter()
        .next()
        .filter(|_| vault)
        .and_then(|b| b.to_string_lossy().parse::<u64>().ok())
        .map_or(x.date, |n| {
            std::time::UNIX_EPOCH + std::time::Duration::from_nanos(n)
        });
    let days = date.elapsed().unwrap_or_default().as_secs() / 86400;
    format!(
        "{}  ·  {}  ·  {}  ·  {}\n{}",
        tr(NAMES[x.group]),
        size(x.bytes),
        match days {
            0 if vault => tr("guardado hoy").into(),
            1 if vault => tr("guardado hace 1 día").into(),
            _ if vault => tf!("guardado hace {days} días", "stored {days} days ago"),
            0 => tr("hoy").into(),
            1 => tr("1 día").into(),
            _ => tf!("{days} días", "{days} days"),
        },
        if vault {
            tr("En cuarentena")
        } else if x.eligible {
            tr("Apto")
        } else {
            tr(x.why)
        },
        short
    )
}
fn rows(a: &App, s: &mut State) {
    let vault = a.get_page() == 4;
    let (detail, only) = (a.get_detail(), a.get_only());
    let r = if vault { &s.vault } else { &s.scan };
    s.visible = (0..r.rows.len())
        .filter(|&i| {
            let x = &r.rows[i];
            (detail < 0 || detail == ALL || detail == x.group as i32) && (!only || x.eligible)
        })
        .collect();
    let n = s.visible.len();
    a.set_files(ModelRc::new(VecModel::from(
        s.visible
            .iter()
            .map(|&j| FileRow {
                text: describe(vault, &r.rows[j]).into(),
                mark: mark(&r.rows[j]),
            })
            .collect::<Vec<_>>(),
    )));
    selection(a, s);
    let info = match a.get_detail() {
        0 => tr("Carpetas Temp sin cambios desde hace 2 días. Cada subcarpeta se limpia entera o se conserva."),
        1 => tr("Cachés que el navegador vuelve a crear. No toca contraseñas, cookies ni historial."),
        2 => tr("Volcados e informes de al menos 14 días."),
        3 => tr("Cachés gráficas de al menos 14 días. Pueden regenerarse."),
        4 => tr("Cachés de Discord, Teams, VS Code y otras aplicaciones cerradas."),
        5 => tr("Miniaturas, caché de Internet y descargas antiguas de Windows Update."),
        6 => tr("Cachés de npm, pip, Yarn y Electron. Se descargan de nuevo si hacen falta."),
        7 => tr("Vaciar la papelera de Windows no se puede deshacer."),
        _ if vault => tr("Ocupan espacio hasta su eliminación definitiva."),
        _ => tr("De mayor a menor tamaño en las categorías analizadas."),
    };
    a.set_summary(format!("{} · {info}", count(n)).into());
}
fn display(a: &App, s: &mut State) {
    let r = &s.scan;
    let mut totals = [(0u64, 0usize); GROUPS];
    let mut kept = 0;
    for x in &r.rows {
        if x.eligible {
            totals[x.group].0 += x.bytes;
            totals[x.group].1 += 1;
        } else {
            kept += 1;
        }
    }
    let possible: u64 = totals.iter().map(|t| t.0).sum();
    let files: usize = totals.iter().map(|t| t.1).sum();
    // Con solo archivos vacíos, «0 B» no diría nada.
    a.set_total(if possible == 0 && files > 0 { count(files) } else { size(possible) }.into());
    a.set_amounts(model(
        totals
            .iter()
            .enumerate()
            .map(|(g, (b, n))| match (g, n) {
                (_, 0) => tr("Nada que limpiar").into(),
                (7, _) => size(*b),
                _ => format!("{}  ·  {}", size(*b), count(*n)),
            })
            .collect(),
    ));
    let mut note = if files > 0 {
        tf!("{} para limpiar", "{} to clean", count(files))
    } else {
        tr("No queda nada pendiente").into()
    };
    if kept > 0 {
        note += &tf!(". {} conservados por seguridad", ". {} kept for safety", count(kept));
    }
    if r.errors > 0 {
        note += &tf!(". {} ubicaciones sin acceso", ". {} locations without access", r.errors);
    }
    a.set_note((note + ".").into());
    a.set_done(!r.stopped);
    a.set_any(files > 0 && !r.stopped);
}
fn count(n: usize) -> String {
    if n == 1 {
        tr("1 archivo").into()
    } else {
        tf!("{} archivos", "{} files", num(n))
    }
}
/// Con separador de miles, como se escribe en cada idioma.
pub fn num(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(if lang::en() { ',' } else { '.' });
        }
        out.push(c);
    }
    out
}
/// Apunta una línea en el historial y la guarda.
pub fn record(a: &App, line: &str) {
    STATE.with_borrow_mut(|s| {
        s.log
            .insert(0, format!("{}   {}", store::clock(), line.replace('\n', " · ")));
        s.log.truncate(100);
        store::save_log(&s.log);
        a.set_history(model(s.log.clone()));
    });
}
fn save(a: &App, freed: u64) {
    store::save_settings(&store::Saved {
        mask: a.get_mask(),
        freed,
        english: Some(a.get_en()),
        mode: a.get_mode(),
        motion: a.get_motion(),
        log: vec![],
    });
}
fn show_history(a: &App, s: &State) {
    a.set_history(model(if s.log.is_empty() {
        vec![tr("Aún no has realizado ningún análisis.").into()]
    } else {
        s.log.clone()
    }));
}
fn show_freed(a: &App, freed: u64) {
    a.set_freed(
        if freed > 0 {
            tf!("Has liberado {} con RustClean.", "You have freed {} with RustClean.", size(freed))
        } else {
            tr("Aquí quedan guardadas tus limpiezas.").into()
        }
        .into(),
    );
}
fn run(a: &App, op: i32, cancel: Arc<AtomicBool>) {
    if a.get_busy() || a.get_acting() {
        return;
    }
    let Some(places) = places() else {
        a.set_message(tr("No se encontró la carpeta de datos locales del usuario.").into());
        return;
    };
    let chosen: Vec<Item> = STATE.with_borrow(|s| {
        if op == 0 || op == 4 {
            return vec![];
        }
        let src = if op == 1 || op == 5 { &s.scan } else { &s.vault };
        src.rows
            .iter()
            .filter(|x| x.selected && x.eligible && !(op == 1 && x.direct))
            .cloned()
            .collect()
    });
    if op != 0 && op != 4 && chosen.is_empty() {
        return;
    }
    let mask = a.get_mask();
    // Abrir la cuarentena se queda en su página. El resto enseña el avance en Resumen.
    a.set_page(if op == 4 { 4 } else { 0 });
    if op == 4 {
        a.set_files(ModelRc::default());
        a.set_picked(false);
        a.set_action_label("".into());
    }
    a.set_progress(-1.);
    a.set_detail(-1);
    a.set_op(op);
    a.set_current(-1);
    a.set_status(tr("Preparando archivos…").into());
    a.set_flash(false);
    a.set_result_kind(0);
    a.set_busy(true);
    cancel.store(false, Ordering::Relaxed);
    let w = a.as_weak();
    std::thread::spawn(move || {
        let started = Instant::now();
        let last = std::sync::Mutex::new(None::<Instant>);
        let whole = chosen.len();
        let report = |g: usize, n: usize, phase: &str| {
            let Ok(mut last) = last.try_lock() else {
                return;
            };
            if last.is_some_and(|t| t.elapsed().as_millis() < 55) {
                return;
            }
            *last = Some(Instant::now());
            // Sin nombre de fase se está actuando sobre una selección de tamaño conocido.
            let (msg, percent) = if phase.is_empty() {
                (
                    tf!("{} · {} de {}", "{} · {} of {}", tr(NAMES[g]), num(n + 1), num(whole)),
                    n as f32 * 100. / whole as f32,
                )
            } else {
                (format!("{phase} · {} · {}", tr(NAMES[g]), count(n)), -1.)
            };
            let _ = w.upgrade_in_event_loop(move |a| {
                a.set_status(msg.into());
                a.set_progress(percent);
                a.set_current(g as i32)
            });
        };
        let mut ok = 0;
        let mut bytes = 0;
        let mut failed = 0;
        // De los fallidos, los que Windows tiene en uso o protegidos.
        let mut held = 0;
        let mut reason = String::new();
        let kind = match op {
            1 => Some(Op::Store),
            2 => Some(Op::Restore),
            3 => Some(Op::Purge),
            5 => Some(Op::Delete),
            _ => None,
        };
        if let Some(kind) = kind {
            let mut job = Job::new(&places, kind);
            for (i, x) in chosen.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                report(x.group, i, "");
                match job.apply(x) {
                    Ok(()) => {
                        ok += 1;
                        bytes += x.bytes
                    }
                    Err(e) => {
                        failed += 1;
                        if op != 2 && matches!(e.raw_os_error(), Some(5 | 32 | 33 | 303)) {
                            held += 1;
                            continue;
                        }
                        if reason.is_empty() {
                            reason = match e.raw_os_error() {
                                Some(32 | 33) => tr("archivo en uso por otro programa").into(),
                                Some(5) => tr("Windows no da permiso sobre el archivo").into(),
                                _ => crate::lang::find(&e.to_string()),
                            }
                        }
                    }
                }
            }
            job.finish();
        }
        let mut scan = (op != 4).then(|| {
            engine::read(&places, mask, false, &cancel, &|g, n| {
                report(g, n, tr("Análisis"))
            })
        });
        let vault = matches!(op, 2..=4).then(|| {
            engine::read(&places, engine::DEFAULT_MASK, true, &cancel, &|g, n| {
                report(g, n, tr("Cuarentena"))
            })
        });
        let stopped = cancel.load(Ordering::Relaxed);
        let took = started.elapsed().as_secs_f32();
        let _ = w.upgrade_in_event_loop(move |a| {
            a.set_busy(false);
            if a.get_closing() {
                let _ = slint::quit_event_loop();
            }
            a.set_progress(-1.);
            a.set_flash(true);
            a.set_current(-1);
            let line = STATE.with_borrow_mut(|s| {
                if stopped {
                    s.scan = Report::default();
                    s.vault = Report::default();
                    a.set_done(false);
                    a.set_any(false);
                    a.set_note(tr("Proceso detenido. Vuelve a analizar.").into());
                } else {
                    if let Some(r) = scan.take() {
                        s.scan = r;
                        display(&a, s)
                    }
                    if let Some(v) = vault {
                        s.vault = v
                    }
                }
                if (op == 3 || op == 5) && bytes > 0 {
                    s.freed += bytes;
                    save(&a, s.freed);
                    show_freed(&a, s.freed);
                }
                let name = match op {
                    0 => tr("Análisis"),
                    1 => tr("En cuarentena"),
                    2 => tr("Restaurados"),
                    3 | 5 => tr("Eliminados"),
                    _ => tr("Cuarentena"),
                };
                match op {
                    0 => tf!(
                        "{name} en {} s · {} · {}",
                        "{name} in {} s · {} · {}",
                        if crate::lang::en() {
                            format!("{took:.1}")
                        } else {
                            format!("{took:.1}").replace('.', ",")
                        },
                        a.get_total(),
                        a.get_note()
                    ),
                    4 => tf!(
                        "{name} · {} · {} no reconocidos",
                        "{name} · {} · {} not recognized",
                        count(s.vault.rows.len()),
                        s.vault.errors
                    ),
                    _ if failed == 0 || held == failed => {
                        format!("{name} · {} · {}", count(ok), size(bytes))
                    }
                    _ => tf!(
                        "{name} · {} · {} · {failed} omitidos",
                        "{name} · {} · {} · {failed} skipped",
                        count(ok),
                        size(bytes)
                    ),
                }
            });
            if op != 4 {
                record(
                    &a,
                    &if stopped {
                        tf!("Detenido · {line}", "Stopped · {line}")
                    } else {
                        line.clone()
                    },
                );
            }
            if stopped {
                // Al parar un análisis basta con lo que ya dice la portada.
                if op != 0 && op != 4 {
                    a.set_heading(tr("Proceso detenido").into());
                    a.set_message(
                        tf!("{line}\nEl resto no se ha tocado.", "{line}\nThe rest was not touched.").into(),
                    );
                }
            } else if op == 4 {
                a.set_page(4);
                a.set_only(false);
                a.set_file_scroll(0.);
                STATE.with_borrow_mut(|s| {
                    rows(&a, s);
                    if s.vault.errors > 0 {
                        a.set_message(line.clone().into())
                    }
                });
            } else if op != 0 {
                let tail = match op {
                    _ if held > 0 && held == failed => tf!(
                        "Windows está usando o protege {}. Se han quedado en su sitio y es normal.",
                        "Windows is using or protecting {}. They were left in place, which is normal.",
                        count(held)
                    ),
                    _ if failed > 0 => tf!("Primer omitido: {reason}.", "First skipped: {reason}."),
                    1 => tr("Puedes restaurarlos en Cuarentena. Siguen ocupando espacio.").into(),
                    3 | 5 => tf!("Has liberado {}.", "You freed {}.", size(bytes)),
                    _ => tr("Han vuelto a su carpeta original.").into(),
                };
                if ok > 0 {
                    a.set_result_kind(op);
                }
                a.set_message(format!("{line}\n{tail}").into());
                if op == 2 || op == 3 {
                    // Se vuelve a la cuarentena, que es donde se estaba.
                    a.set_page(4);
                    a.set_only(false);
                    a.set_file_scroll(0.);
                    STATE.with_borrow_mut(|s| rows(&a, s));
                }
            }
        });
    });
}
fn main() {
    #[cfg(windows)]
    if std::env::args().any(|x| x == win::POINT) {
        std::process::exit(win::restore_point());
    }
    // Una sola ventana: dos limpiezas a la vez se pisarían los archivos.
    #[cfg(windows)]
    if !win::only_one(std::env::args().any(|x| x == win::RELAY)) {
        return;
    }
    let a = App::new().unwrap();
    setup_logo(&a);
    tools_panel::setup(&a);
    let saved = store::load();
    let english = saved.english.unwrap_or_else(lang::system);
    lang::set(english);
    a.set_en(english);
    a.set_mode(saved.mode);
    a.set_motion(saved.motion);
    a.set_mask(saved.mask);
    show_freed(&a, saved.freed);
    STATE.with_borrow_mut(|s| {
        s.freed = saved.freed;
        s.log = saved.log;
        show_history(&a, s);
    });
    let w = a.as_weak();
    a.on_setting(move |what, value| {
        let a = w.unwrap();
        match what {
            0 => {
                lang::set(value == 1);
                a.set_en(value == 1);
            }
            1 => a.set_mode(value.clamp(0, 2)),
            _ => a.set_motion(value == 0),
        }
        STATE.with_borrow_mut(|s| {
            if what == 0 {
                // Vuelve a escribir los textos que ya estaban en pantalla.
                show_freed(&a, s.freed);
                show_history(&a, s);
                if a.get_done() {
                    display(&a, s);
                } else {
                    a.set_note("".into());
                }
            }
            save(&a, s.freed);
        });
    });
    a.set_admin(system::admin());
    let w = a.as_weak();
    a.on_elevate(move || match system::elevate(0) {
        Ok(()) => {
            let _ = slint::quit_event_loop();
        }
        Err(e) => w.unwrap().set_message(e.into()),
    });
    let token = Arc::new(AtomicBool::new(false));
    let w = a.as_weak();
    let c = token.clone();
    a.on_stop(move || {
        c.store(true, Ordering::Relaxed);
        w.unwrap().set_status(tr("Deteniendo…").into())
    });
    // Cerrar a mitad de una tarea pregunta antes. Una segunda vez cierra sin más.
    let w = a.as_weak();
    a.window().on_close_requested(move || {
        let a = w.unwrap();
        if (a.get_busy() || a.get_acting()) && !a.get_closing() {
            a.set_leaving(true);
            slint::CloseRequestResponse::KeepWindowShown
        } else {
            slint::CloseRequestResponse::HideWindow
        }
    });
    let w = a.as_weak();
    let c = token.clone();
    a.on_leave(move || {
        let a = w.unwrap();
        // Ha terminado mientras se leía el aviso, o es un desinstalador ajeno.
        if !(a.get_busy() || a.get_acting()) || (a.get_acting() && matches!(a.get_page(), 5 | 8)) {
            let _ = slint::quit_event_loop();
            return;
        }
        a.set_closing(true);
        if a.get_busy() {
            a.invoke_stop();
        } else {
            c.store(true, Ordering::Relaxed);
            a.invoke_halt();
        }
    });
    let w = a.as_weak();
    let c = token.clone();
    a.on_scan(move || run(&w.unwrap(), 0, c.clone()));
    let w = a.as_weak();
    let c = token.clone();
    a.on_work(move |op| run(&w.unwrap(), op, c.clone()));
    let w = a.as_weak();
    a.on_toggle(move |i| {
        let a = w.unwrap();
        a.set_mask(a.get_mask() ^ (1 << i));
        a.set_done(false);
        a.set_any(false);
        a.set_note("".into());
        STATE.with_borrow_mut(|s| {
            s.scan = Report::default();
            save(&a, s.freed);
        });
    });
    let w = a.as_weak();
    a.on_view(move |i| {
        let a = w.unwrap();
        if a.get_busy() || a.get_acting() {
            return;
        }
        tools_panel::invalidate(&a);
        if i == 21 {
            a.set_page(11);
            a.set_detail(-1);
            return;
        }
        if i >= 15 {
            a.set_page(i - 10);
            a.set_detail(-1);
            a.set_filter("".into());
            a.invoke_load_tool();
            return;
        }
        if i == 14 {
            run(&a, 4, token.clone());
            return;
        }
        a.set_cursor(0);
        a.set_page(if i >= 10 { i - 10 } else { 0 });
        a.set_detail(if i < 10 { i } else { -1 });
        a.set_file_scroll(0.);
        a.set_only(i < 10);
        STATE.with_borrow_mut(|s| {
            for x in s.scan.rows.iter_mut().chain(&mut s.vault.rows) {
                x.selected = false
            }
            if i == ALL {
                // «Revisar» parte de lo mismo que haría «Limpiar».
                for x in &mut s.scan.rows {
                    x.selected = x.eligible
                }
            }
            if i == 13 {
                a.set_summary(a.get_freed())
            } else if i < 10 || i == 12 {
                rows(&a, s);
            }
        });
    });
    let w = a.as_weak();
    a.on_refresh(move || {
        STATE.with_borrow_mut(|s| {
            rows(&w.unwrap(), s);
        })
    });
    let w = a.as_weak();
    a.on_info(move |i| {
        let a = w.unwrap();
        let vault = a.get_page() == 4;
        let text = STATE.with_borrow(|s| {
            let r = if vault { &s.vault } else { &s.scan };
            s.visible
                .get(i as usize)
                .map(|&j| details(vault, &r.rows[j]))
        });
        if let Some(t) = text {
            a.set_heading(tr("Detalles del archivo").into());
            a.set_message(t.into());
        }
    });
    let w = a.as_weak();
    a.on_choose(move |i| {
        let a = w.unwrap();
        STATE.with_borrow_mut(|s| {
            let r = if a.get_page() == 4 {
                &mut s.vault
            } else {
                &mut s.scan
            };
            if i == -4 {
                // Limpieza rápida: todo lo apto de todas las categorías.
                for x in &mut s.scan.rows {
                    x.selected = x.eligible
                }
                selection(&a, s);
                return;
            }
            let files = a.get_files();
            if i >= 0 {
                // Una sola fila: el resto de la lista no se vuelve a crear.
                let k = i as usize;
                if let (Some(&j), Some(mut row)) = (s.visible.get(k), files.row_data(k)) {
                    let x = &mut r.rows[j];
                    if x.eligible {
                        x.selected = !x.selected;
                        row.mark = mark(x);
                        files.set_row_data(k, row);
                    }
                }
            } else {
                if i == -3 {
                    for j in &s.visible {
                        let x = &mut r.rows[*j];
                        x.selected = x.eligible
                    }
                } else {
                    for x in &mut r.rows {
                        x.selected = false
                    }
                }
                let marks: Vec<_> = s.visible.iter().map(|&j| mark(&r.rows[j])).collect();
                for (k, m) in marks.into_iter().enumerate() {
                    if let Some(mut row) = files.row_data(k).filter(|row| row.mark != m) {
                        row.mark = m;
                        files.set_row_data(k, row);
                    }
                }
            }
            selection(&a, s);
        });
    });
    // Tras pedir permiso de administrador se vuelve a la página de antes.
    let page = std::env::args().find_map(|x| x.strip_prefix(system::PAGE)?.parse::<i32>().ok());
    if let Some(p) = page.filter(|p| matches!(p, 5..=10 | 12)) {
        a.invoke_view(p + 10);
    }
    #[cfg(windows)]
    {
        a.show().unwrap();
        native_frame(a.window());
    }
    a.run().unwrap();
}
