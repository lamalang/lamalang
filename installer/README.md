# Lama GUI installers

This directory contains the Windows Inno Setup wizard, the standalone Linux `eframe`/`egui` installer, release automation, and the original logo assets. Both installers bundle the compiler built from the current source, the standard library from `src/std`, and its C library files. The compiler creates project-specific `build/lib` and `build/clib` directories when building a project; there is no checked-in top-level `lib` source directory.

> **Transparency notice:** This is a preliminary installer prototype prepared with AI assistance. The Lama logo artwork was created by the project author; no AI-generated artwork is included. Lama does not endorse or encourage AI-generated content.

## Branding assets

The original white logo source is `assets/fast_white.png`; the generator emits Lama-branded installer assets. Regenerate them with Python and Pillow:

```powershell
python installer\scripts\generate_assets.py
```

This generates `assets/lama.ico`, `assets/lama.png` (256×256), `assets/wizard_small.bmp` (55×55), and `assets/wizard_banner.bmp` (164×314).

## Windows

Install Rust and Inno Setup 6, then run these commands from the repository root:

```powershell
cargo build --release
& 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe' 'installer\windows\lama.iss'
```

The setup executable is written to `installer/dist/Lama-Setup-<version>-win64.exe`. The wizard detects `g++`, `clang++`, `cl.exe`, `rustc`, and `cargo`, lets users choose a compiler executable and CLI command name, and offers PATH, `.lc` (plus legacy `.fast`/`.fs`) association, and configuration options. An optional `winget` task attempts to install missing tools; unavailable tools do not block Lama installation. The native Inno uninstaller is registered with Windows Apps & Features.

## Linux

### Headless CLI packages

The CLI and its `.deb`/`.rpm` packages have no GUI build or runtime dependencies:

```sh
cargo build --release
bash installer/scripts/package_linux.sh <version>
```

The packages install `lama` and `std/` into system paths; install the Debian package with `sudo apt install ./installer/dist/Lama-Setup-<version>-linux-x64.deb`. The compiler discovers the bundled standard library at `/usr/share/lama/std`.

### Optional GUI portable bundle

Only this standalone `egui` installer needs GUI development libraries. Check, test, and build it separately on Linux:

```sh
cargo check --manifest-path installer/gui/Cargo.toml --bin lama-setup-linux-x64
cargo test --manifest-path installer/gui/Cargo.toml
cargo build --release --manifest-path installer/gui/Cargo.toml --bin lama-setup-linux-x64
```

The Linux binary embeds the compiler and standard library and is produced at `installer/gui/target/release/lama-setup-linux-x64`. The wizard installs to `~/.local/share/lama` by default, optionally adds `~/.local/bin` to the user's shell PATH, and can initialize `~/.lama/config.toml`. It supports `g++`, `clang++`, `cl.exe`, or a custom compiler command/path, which can be entered or browsed to; optional dependency installation uses `apt-get`, `dnf`, or `pacman` and never blocks the installer when unavailable.

Install the `rpm` package builder and create the portable archive:

```sh
bash installer/scripts/package_portable_linux.sh <version>
```

The portable archive contains `lama`, the GUI installer, `std/`, `clib/`, and `lib/`.

## Configuration safety

When selected, either installer creates the directory `~/.lama` and writes the default dependency entries only if `config.toml` does not already exist. Values are quoted as required by TOML; an existing user configuration is never replaced.

## Release builds

The workflow in `.github/workflows/release.yml` runs for `v*` tags, builds the Windows setup and Linux `.deb`, `.rpm`, and portable archive from the tagged source, and attaches all artifacts plus `SHA256SUMS.txt` to the GitHub Release. It fetches the ignored SQLite amalgamation source when it is absent from the checkout. Windows signing is skipped unless both `WINDOWS_CERT_BASE64` and `WINDOWS_CERT_PASSWORD` secrets are configured. Release notes include the usual SmartScreen guidance. Generated release files are kept in the ignored `installer/dist/` directory.