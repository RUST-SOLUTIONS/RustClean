# RustClean 0.7.2

English · **[Español](README.md)**

Cleaning and maintenance for 64-bit Windows 10 and 11, in English and Spanish. Written in Rust with Slint. Everything runs on your PC: it sends no data anywhere.

![Overview](docs/Resumen.png)

## Contents

1. [How to use it](#how-to-use-it)
2. [What it cleans](#what-it-cleans)
3. [What it never touches](#what-it-never-touches)
4. [Tools](#tools)
5. [Building](#building)
6. [Status](#status)
7. [License and credits](#license-and-credits)

## How to use it

1. Download the installer from **Releases**, open it and press **Install**. It installs for your user only.
2. Press **Scan now**. Close your browsers first: anything open is kept.
3. Press **Clean** to act on everything ready, or **Review** to choose file by file.
4. Choose **Delete and free up** (frees the space now, can't be undone) or **To quarantine** (can be restored, still takes up space).

**Include system files** reopens RustClean as administrator to check Windows folders too.

## What it cleans

Temporary files, browser caches, error reports, graphics caches, app caches (Discord, Teams, VS Code and others) and Windows leftovers. Development caches and the Recycle Bin are off by default. Each category has a minimum age, and each Temp subfolder is cleaned whole or kept whole.

## What it never touches

- Passwords, cookies, history or sessions.
- The Windows registry as a cleanup target.
- Work folders and files of stage lighting and video software (Avolites, grandMA, Resolume, vMix and others).
- Links and reparse points.

## Tools

Large files, duplicates, Chrome copies, uninstaller, updates through WinGet, Windows startup, drive optimization, restore points, quarantine and history. Whatever you remove with the file tools goes to the Recycle Bin.

## Building

With stable Rust and MinGW x64:

```sh
rustup target add x86_64-pc-windows-gnu
cargo test --locked
cargo build --locked --release --target x86_64-pc-windows-gnu
```

The installer needs NSIS 3; see `installer/` and the workflow in `.github/workflows`. `vendor/` holds a copy of `i-slint-backend-winit` 1.13.1 with two fixes: displays that report 0 Hz, and full repaint when a minimized window is restored.

## Status

Tested on a real PC and with automated tests. Still in development: read the confirmation before cleaning, and use quarantine when in doubt.

The program is **not digitally signed**, so Windows may show a SmartScreen warning: **More info → Run anyway**. Download it only from this repository and check the SHA-256 published with each version.

## License and credits

© 2026 RUST_SOLUTIONS. Open source under the [GPL-3.0](LICENSE). It comes with no warranty. The interface is made with [Slint](https://slint.dev/), used here under its GPL-3.0 option. Notices for the other components are in [THIRD_PARTY.txt](THIRD_PARTY.txt). Names of other programs belong to their owners.
