# RustClean 0.7.2

**[English](README.en.md)** · Español

Limpieza y mantenimiento para Windows x64, en español e inglés. Hecho en Rust y Slint. Todo se ejecuta en tu equipo: no envía datos a ningún sitio.

![Resumen](docs/Resumen.png)

## Índice

1. [Cómo se usa](#cómo-se-usa)
2. [Qué limpia](#qué-limpia)
3. [Qué no toca nunca](#qué-no-toca-nunca)
4. [Herramientas](#herramientas)
5. [Ajustes](#ajustes)
6. [Cambios de la 0.7.2](#cambios-de-la-072), [de la 0.7.1](#cambios-de-la-071), [de la 0.7.0](#cambios-de-la-070), [de la 0.6.1](#cambios-de-la-061), [de la 0.6.0](#cambios-de-la-060), [de la 0.5.3](#cambios-de-la-053), [de la 0.5.2](#cambios-de-la-052), [de la 0.5.1](#cambios-de-la-051) y [de la 0.5](#cambios-de-la-05)
7. [Desarrollo y pruebas](#desarrollo-y-pruebas)
8. [Estado](#estado)
9. [Licencia y créditos](#licencia-y-créditos)

## Cómo se usa

1. Descarga el instalador desde **Releases**, ábrelo y pulsa **Instalar**. Se instala para tu usuario, sin permisos de administrador. También funciona sin instalar: basta con abrir RustClean.exe.
2. Pulsa **Analizar ahora**. Cierra antes los navegadores: lo que esté abierto se conserva.
3. Pulsa **Limpiar** para actuar sobre todo lo apto, o **Revisar** para elegir archivo a archivo.
4. Elige **Eliminar y liberar** (libera el espacio ahora, no se puede deshacer) o **A cuarentena** (se puede restaurar, pero sigue ocupando espacio).

**Incluir archivos del sistema** vuelve a abrir RustClean como administrador para revisar también las carpetas de Windows.

## Qué limpia

| Categoría | Contenido | Antigüedad mínima |
| --- | --- | --- |
| Archivos temporales | Temp del usuario y, como administrador, el de Windows | 2 días |
| Caché de navegadores | Chrome, Edge, Brave, Vivaldi, Opera, Opera GX, Chromium, Yandex y Firefox | Navegador cerrado. Si está abierto, solo bloques de más de 7 días |
| Informes de errores | Volcados e informes de Windows y de aplicaciones | 14 días |
| Caché de gráficos | DirectX, NVIDIA, AMD e Intel | 14 días |
| Aplicaciones | Cachés de programas Electron y WebView2 (Discord, Teams, VS Code…) y Adobe | Programa cerrado. Adobe, 30 días |
| Windows | Miniaturas, caché de Internet y, como administrador, descargas de Windows Update | De 0 a 14 días |
| Desarrollo | npm, pip, Yarn, pnpm, Electron, NuGet y Go. Desactivada de inicio | 7 días |
| Papelera | Papelera de reciclaje. Desactivada de inicio | Ninguna |

La antigüedad cuenta desde el último cambio o desde la creación, lo que sea más reciente. Cada subcarpeta de Temp se limpia entera o se conserva entera: basta un archivo reciente, en uso o de trabajo para no tocarla.

Los archivos de las carpetas del sistema y la papelera solo admiten eliminación directa.

## Qué no toca nunca

- Contraseñas, cookies, historial ni sesiones.
- El registro de Windows como limpieza. Solo cambia el interruptor de inicio que tú pulses.
- Rutas con Avolites, AVOcontrol, Titan, grandMA, MALighting, gma3, Resolume, vMix o Stage Ready.
- Shows, proyectos y documentos que estén en Temp (d4z, show, avc, als, psd, docx, xlsx…).
- Enlaces y puntos de reanálisis.

## Herramientas

- **Archivos grandes**. Más de 100 MB en Descargas, Documentos, Escritorio, Imágenes, Vídeos y Música.
- **Duplicados**. Copias idénticas de más de 1 MB. Conserva la más antigua y compara de nuevo los archivos enteros antes de enviar una copia a la papelera. No descarga archivos que solo estén en la nube.
- **Desinstalador**. Todos los programas de escritorio registrados en Windows, con su tamaño. Para las aplicaciones de la tienda usa Apps de Windows.
- **Copias de Chrome**. Enseña al momento el Chrome que usas, versiones viejas, instalaciones apartadas en carpetas renombradas (por ejemplo `~Google`) y sus datos, los Chrome que descargan Puppeteer, Playwright, Pyppeteer y Selenium, y los perfiles propios de las apps que abren su ventana con Chrome o Edge. Después mira si hay paquetes sueltos en tus carpetas personales. Todo va a la papelera. **Quitar antiguas** no incluye nunca perfiles ni datos: esos se quitan de uno en uno.
- **Actualizaciones**. Consulta WinGet y actualiza en segundo plano, de una en una o todas. Al confirmar aceptas la licencia de cada programa. Windows puede pedir permiso de administrador. No incluye controladores ni Windows Update.
- **Inicio de Windows**. Activa o desactiva cada programa con el mismo interruptor que el Administrador de tareas. Las entradas de todo el equipo requieren abrir RustClean como administrador.
- **Discos**. Espacio libre y ocupado. **Desfragmentar u Optimizar** usa la herramienta de Windows (`defrag /O`), que desfragmenta los discos duros y envía TRIM a los SSD. **Crear punto de restauración** usa la función oficial de Restaurar sistema. Como Windows solo admite uno cada 24 horas, mientras lo crea cambia el valor documentado `SystemRestorePointCreationFrequency` y al acabar lo deja como estaba.
- **Historial**. Se conserva entre sesiones, con el total liberado.

## Ajustes

![Ajustes](docs/Ajustes.png)

- **Idioma**: español o inglés. La primera vez se usa el de Windows.
- **Al limpiar**: preguntar, cuarentena o eliminar. Siempre hay una confirmación.
- **Animaciones**: activadas o quitadas.

Se guardan en %LOCALAPPDATA%\RustClean, igual que la cuarentena. La cuarentena de la 0.4 sigue siendo válida.

## Cambios de la 0.7.2

- RustClean pasa a ser código abierto, con licencia GPL-3.0.

## Cambios de la 0.7.1

- Marca RUST_SOLUTIONS en Acerca de, en el programa y en el instalador.

## Cambios de la 0.7.0

- Copias de Chrome rehecho: sale al momento y encuentra instalaciones escondidas en carpetas renombradas, sus datos y las ventanas propias de tus apps.
- Discos: desfragmentar u optimizar cada unidad y crear un punto de restauración.
- Desinstalador con el icono original de cada programa.
- Inicio de Windows: verde lo activado, rojo lo desactivado.
- En los diálogos, flechas para moverse entre opciones e Intro para aceptar. El botón marcado se rellena de color vivo.
- Corregido: al restaurar la ventana minimizada no se dibujaba entera.

## Cambios de la 0.6.1

- El instalador se ve bien con cualquier escala de Windows: la imagen ya no tapa los textos ni la casilla.

## Cambios de la 0.6.0

- Instalador y desinstalador, en español e inglés.
- Nuevo apartado Copias de Chrome.
- Toda la app se puede usar con teclado: Tab, flechas, Espacio, Intro y Escape. Con un diálogo abierto, lo de detrás no responde.
- Barra de avance al limpiar, y botón Detener en tandas de actualizaciones.
- Al cerrar con una tarea en marcha se pregunta antes. Solo se abre una ventana a la vez.
- Los avisos dicen qué irá a cuarentena, qué no se tocará y qué programa ha fallado.
- Revisar se abre con todo lo apto marcado. Restaurar y eliminar vuelven a Cuarentena.
- Cuarentena indica cuándo se guardó cada archivo.
- Más contraste en la barra de desplazamiento, el filtro y los interruptores. Miles con separador y textos en inglés que faltaban.

## Cambios de la 0.5.3

- Listas más compactas: letra algo menor y más filas a la vista.

## Cambios de la 0.5.2

- Listas con desplazamiento continuo en lugar de páginas, con barra propia.
- Las actualizaciones se descargan e instalan sin ventanas de consola, con fase y porcentaje en la app.
- Botón Actualizar todo.

## Cambios de la 0.5.1

- Antes de proponer un archivo se pregunta a Windows si dejaría borrarlo. Los que están en uso o protegidos ya no aparecen como aptos.
- El resultado de la limpieza explica los archivos conservados sin parecer un error.
- Logo e icono de la ventana con bordes suaves en cualquier escala de pantalla.

## Cambios de la 0.5

- Ocho categorías en lugar de cuatro y Temp completo, no solo los .tmp sueltos.
- Eliminación directa con espacio liberado al momento, además de la cuarentena.
- Detección de programas abiertos.
- Análisis en paralelo.
- Archivos grandes, duplicados, papelera, desinstalador completo e interruptores de inicio.
- Ajustes, inglés, historial permanente y animaciones de trabajo.
- Relieves de los botones rehechos.
- Corregido un cierre inesperado cuando la pantalla informa de una frecuencia de 0 Hz.

## Desarrollo y pruebas

| Archivo | Contenido |
| --- | --- |
| src/main.rs | Interfaz |
| src/controller.rs | Acciones de limpieza y ajustes |
| src/engine.rs | Reglas, análisis, cuarentena y borrado |
| src/finder.rs | Archivos grandes y duplicados |
| src/chrome.rs | Copias de Chrome |
| src/system.rs, src/tools_panel.rs | Programas, actualizaciones, inicio y discos |
| src/win.rs | Llamadas a Windows |
| src/lang.rs | Textos en inglés |
| src/store.rs | Ajustes e historial |
| installer/ | Instalador NSIS e imágenes |

Con Rust estable y MinGW x64:

```sh
rustup target add x86_64-pc-windows-gnu
cargo test --locked
cargo build --locked --release --target x86_64-pc-windows-gnu
```

Instalador, con NSIS 3:

```sh
cd installer
makensis -INPUTCHARSET UTF8 -DEXE=ruta/rustclean.exe -DVER=0.7.2 -DOUT=RustClean_0.7.2_Instalador.exe RustClean.nsi
```

`vendor/i-slint-backend-winit` es la versión 1.13.1 original con dos correcciones: `frame_throttle.rs` (pantallas que informan de 0 Hz) y `renderer/sw.rs` con `event_loop.rs` (repintado completo al restaurar la ventana).

## Estado

Para Windows 10 y 11 de 64 bits. Probado en un equipo real y con pruebas automáticas. Está en desarrollo: antes de limpiar, lee la confirmación y usa la cuarentena si tienes dudas.

El programa **no lleva firma digital**, así que Windows puede mostrar un aviso de SmartScreen al instalarlo: **Más información → Ejecutar de todas formas**. Descárgalo solo desde este repositorio. Junto a cada versión está su SHA-256; para comprobarlo:

```powershell
Get-FileHash .\RustClean_0.7.2_Instalador.exe
```

## Licencia y créditos

© 2026 RUST_SOLUTIONS. Código abierto con licencia [GPL-3.0](LICENSE): puedes usarlo, estudiarlo, cambiarlo y compartirlo. Si distribuyes una versión modificada, tiene que ser también GPL-3.0 y con su código. Se ofrece sin garantía.

Interfaz realizada con [Slint](https://slint.dev/), que aquí se usa bajo su opción GPL-3.0. Los avisos del resto de componentes están en [THIRD_PARTY.txt](THIRD_PARTY.txt). Los nombres de otros programas pertenecen a sus dueños.
