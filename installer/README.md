# Lama installers and release assets

This directory holds the Windows Inno Setup wizard, the release packaging
scripts, the one-line install scripts, the branding assets, package manager
manifest templates, and the release workflow
(`.github/workflows/release.yml`).

Every install path uses the same payload layout, and every standard release
archive has the same top-level structure:

```text
bin/lama(.exe)   compiler
std/             standard library (exact copy of src/std)
LICENSE          MIT license (repository root)
README.md        repository README
VERSION          release version, one line, no "v" prefix
```

The compiler embeds `src/std/` at build time, so a lone `lama(.exe)` still runs
interpreter programs when no `std/` folder exists. On-disk `std/` folders take
priority over the embedded copy; see
[docs/getting-started/install.md](../docs/getting-started/install.md) for the
full lookup order.

## Release assets

Tag `vX.Y.Z` (or `vX.Y.Z-pre`) builds these files under `installer/dist/`:

| File | Platform | Built by |
| --- | --- | --- |
| `lama-<ver>-windows-x64-setup.exe` | Windows x64 wizard | `installer\windows\lama.iss` |
| `lama-<ver>-windows-x64.zip` | Windows x64 archive | `installer\scripts\build_windows.ps1 -Arch x64` |
| `lama-<ver>-windows-x64-portable.zip` | Windows x64 USB bundle (with `tcc/`) | `installer\scripts\build_windows.ps1 -Arch x64 -IncludeTcc -TccDir <dir>` |
| `lama-<ver>-windows-x86-setup.exe` | Windows x86 wizard | `installer\windows\lama.iss` with `-TargetArch x86` |
| `lama-<ver>-windows-x86.zip` | Windows x86 archive | `installer\scripts\build_windows.ps1 -Arch x86` |
| `lama-<ver>-windows-arm64.zip` | Windows on ARM archive | `installer\scripts\build_windows.ps1 -Arch arm64` |
| `lama-<ver>-linux-x64.tar.gz`, `.deb`, `.rpm` | Linux x64 | `installer\scripts\package_linux.sh <ver> x64` |
| `lama-<ver>-linux-arm64.tar.gz`, `.deb`, `.rpm` | Linux arm64 | `installer\scripts\package_linux.sh <ver> arm64` |
| `lama-<ver>-linux-x86.tar.gz` | Linux x86 (32-bit) | `installer\scripts\package_linux.sh <ver> x86` |
| `lama-<ver>-macos-arm64.tar.gz` | macOS Apple Silicon | `installer\scripts\package_macos.sh <ver> arm64` |
| `lama-<ver>-macos-x64.tar.gz` | macOS Intel | `installer\scripts\package_macos.sh <ver> x64` |
| `SHA256SUMS.txt` | Checksums for all assets | `publish` job |

`<ver>` is the version without the leading `v`. `SHA256SUMS.txt` uses one line
per file in the form `<64 lowercase hex chars><two spaces><file name>`, sorted
by file name. The Linux `.deb` and `.rpm` packages are built for x64 and arm64
only. The macOS jobs run on GitHub-hosted `macos-latest` (arm64) and
`macos-15-intel` (x64) runners and are not tested on local hardware. Those
macOS archives are CI-built and not locally tested on Windows.

### OS and architecture names

All tools use the same short names:

| Host | Rust target | Asset name part |
| --- | --- | --- |
| Windows x64 | `x86_64-pc-windows-msvc` | `windows-x64` |
| Windows x86 | `i686-pc-windows-msvc` | `windows-x86` |
| Windows arm64 | `aarch64-pc-windows-msvc` | `windows-arm64` |
| Linux x64 | `x86_64-unknown-linux-gnu` | `linux-x64` (`amd64` / `x86_64`) |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `linux-arm64` (`arm64` / `aarch64`) |
| Linux x86 | `i686-unknown-linux-gnu` | `linux-x86` (`i386` / `i686`) |
| macOS arm64 | `aarch64-apple-darwin` | `macos-arm64` |
| macOS x64 | `x86_64-apple-darwin` | `macos-x64` |

`install.ps1` reads `PROCESSOR_ARCHITECTURE` / `PROCESSOR_ARCHITEW6432`,
`install.sh` reads `uname -s` and `uname -m`, and `lama update` reads the Rust
target OS and architecture. Each one maps to the same asset names above and
stops with a clear message when no asset exists for the host.

Static musl Linux builds are not published yet, so the Linux archives require a
glibc system.

## Portable USB bundle

`lama-<ver>-windows-x64-portable.zip` uses a flat root layout so `tcc/` sits
next to `lama.exe`:

```text
lama.exe
std/
tcc/                  (optional; tcc.exe, include/, lib/, COPYING from TCC)
LICENSE
README.md
VERSION
README-PORTABLE.txt
```

This layout is for standalone and USB use. It is not an installed layout, so
`lama update` and the install scripts do not manage it.

Tiny C Compiler (TCC) is a separate sidecar, not embedded in `lama.exe`. It is
LGPL-2.1 software. It is used for the C99 backend only, never for C++. The
C99 compiler lookup order is:

1. `LAMA_CC`, then `CC`.
2. `gcc` on PATH.
3. `clang` on PATH.
4. `<exe_dir>/tcc/tcc.exe` on Windows or `<exe_dir>/tcc/tcc` on Linux.

The official TCC win64 package has no `winsock2.h`, so programs that pull the
Windows socket headers from `std/clib` can still need `gcc` or `clang`.

`build_windows.ps1 -IncludeTcc -TccDir <path>` copies the unpacked TCC folder
into `tcc/`. The release workflow downloads the official TCC win64 package
`tcc-0.9.27-win64-bin.zip` and the LGPL-2.1 text from fixed URLs and checks
both SHA-256 hashes before it builds the portable archive:

- TCC zip: `34a721949a2583fdff725312da092fa0f5f1f284b702e6f811c6954714faabb2`
- LGPL-2.1 text: `20e50fe7aae3e56378ebf0417d9de904f55a0e61e4df315333e632a4d3555d95`

## One-line install

Windows (PowerShell 5.1 or newer):

```powershell
irm https://raw.githubusercontent.com/lamalang/lamalang/master/installer/scripts/install.ps1 | iex
```

Linux and macOS:

```sh
curl -fsSL https://raw.githubusercontent.com/lamalang/lamalang/master/installer/scripts/install.sh | sh
```

### `install.ps1` options

| Option | Environment fallback | Meaning |
| --- | --- | --- |
| `-From <zip>` | `LAMA_FROM` | Install from a local archive (no network) |
| `-Version <tag>` | `LAMA_VERSION` | Install a specific release |
| `-Channel stable\|prerelease\|auto` | `LAMA_CHANNEL` | Release channel (default `auto`) |
| `-InstallDir <dir>` | `LAMA_INSTALL_DIR` | Target directory (default `%LOCALAPPDATA%\Programs\Lama`) |
| `-Sha256 <hex>` | `LAMA_SHA256` | Expected hash for `-From` when no `SHA256SUMS.txt` is next to it |
| `-Uninstall` | | Remove Lama, its PATH entry, and its file associations |
| `-NoPath` | | Do not change the user PATH |

The script detects the Windows architecture (`x64`, `x86`, or `arm64`) and
downloads `lama-<ver>-windows-<arch>.zip`. It extracts the archive to a temporary
folder, verifies SHA-256, moves the previous `bin/`, `std/`, `LICENSE`,
`README.md`, and `VERSION` to a backup, copies the new files, and restores the
backup if a copy fails. User files outside these items are kept. It adds
`<InstallDir>\bin` to the user PATH once, runs `lama --version`, and warns when
no C/C++ compiler is on PATH.

### `install.sh` options

| Option | Environment fallback | Meaning |
| --- | --- | --- |
| `--from <tar.gz>` | `LAMA_FROM` | Install from a local archive (no network) |
| `--version <tag>` | `LAMA_VERSION` | Install a specific release |
| `--channel stable\|prerelease\|auto` | `LAMA_CHANNEL` | Release channel (default `auto`) |
| `--prefix <dir>` | `LAMA_INSTALL_DIR` | Target directory (default `~/.local/share/lama`) |
| `--sha256 <hex>` | `LAMA_SHA256` | Expected hash for `--from` when no `SHA256SUMS.txt` is next to it |
| `--uninstall` | | Remove Lama and the PATH block from shell startup files |
| `--no-path` | | Do not edit shell startup files |

The script detects Linux and macOS architectures (`x64`, `arm64`, `x86`) and
selects the matching `lama-<ver>-<os>-<arch>.tar.gz`. It uses only POSIX `sh`,
`curl`, `tar`, `awk`, and one of `sha256sum`, `shasum`, or `openssl`. It writes
an idempotent marker block (`# >>> lama >>>` to `# <<< lama <<<`) into
`~/.profile`, existing `~/.bashrc`, `~/.bash_profile`, and `~/.zshrc`, and into
the fish config when fish is present.

`auto` chooses the newest stable release. When no stable release exists, it
uses the newest prerelease.

## `lama update`

Installed copies update themselves from GitHub Releases through the main CLI
dispatcher:

```sh
lama update                  # update to the newest release for this channel
lama update --check          # show installed and latest version only
lama update --version v0.1.6-s4nsnf
lama update --channel stable|prerelease|auto
lama update --yes            # skip the confirmation prompt
lama update --from ./lama-0.1.6-s4nsnf-linux-x64.tar.gz
lama update --from ./lama.zip --sha256 <hex>
lama update --help
```

`lama update` detects the host OS and architecture and selects the same asset
name as the install scripts. It verifies the archive SHA-256 before it touches
`bin/` or `std/`. On Windows the running `lama.exe` is renamed to `lama.exe.old`
and the stale file is removed on the next run. On failure, the previous files
are restored. User files outside `bin/`, `std/`, `LICENSE`, `README.md`, and
`VERSION` are kept. The command uses `curl` for downloads and the PowerShell
`Expand-Archive` cmdlet or `tar` for extraction.

## Windows wizard

`installer/windows/lama.iss` is an Inno Setup 6 script. Build it with:

```powershell
powershell -ExecutionPolicy Bypass -File installer\scripts\build_windows.ps1
powershell -ExecutionPolicy Bypass -File installer\scripts\build_windows.ps1 -Arch x86 -SkipBuild
```

The script reads the version from `Cargo.toml` (or `-Version`), fetches the
SQLite source when needed, runs `cargo build --release` for the selected
architecture, writes the zip (and the portable x64 zip), and then runs Inno
Setup for x64 and x86 with `/DAppVersion`, `/DNumericVersion`, `/DTargetArch`,
and `/DSourceExe`. `VersionInfoVersion` uses the four-part numeric version
(for example `0.1.6.0`, fallback `0.0.0.0`). Pass `-SkipBuild` when the compiler
is already built, or `-SkipInstaller` to skip the wizard (required for arm64).
Set `ISCC_PATH` when Inno Setup is not in its default folder.

The wizard:

- shows the MIT license page from the root `LICENSE` file;
- installs for the current user by default (`{autopf}\Lama`, no admin rights)
  and offers a machine-wide install in the standard privileges dialog;
- uses 64-bit mode flags for the x64 build and x86 flags for the x86 build;
- has components for the compiler and standard library (required), PATH,
  `.lc`/`.llama` file associations, documentation shortcut and Start Menu
  items, toolchain check, and default user configuration;
- offers `lama --version` in a new command prompt and the documentation site
  on the finish page;
- replaces its own `bin/`, `std/`, and `clib/` folders on upgrade, and removes
  them, its registry entries, and its PATH entry on uninstall.

Static checks for the script:

```sh
python installer/scripts/check_windows_installer.py
```

## Package manager manifests

`installer/manifests/` holds version-synced templates for Scoop
(`scoop/lama.json`), winget (`winget/Lama.Lama*.yaml`), Homebrew
(`homebrew/lama.rb`), and Arch Linux (`arch/PKGBUILD`). They are **templates
only** and are not live on official registries. See
`installer/manifests/README.md`.

## Branding assets

`installer/windows/assets/` contains the generated images. They come from the
repository artwork (`docs/public/assets/navbar-logo.png`) and a solid `#161B22`
background. Regenerate them on Windows with:

```powershell
powershell -ExecutionPolicy Bypass -File installer\scripts\generate_assets.ps1
```

The script writes `lama.ico` (16, 32, 48, and 256 px), `lama.png`,
`wizard-sidebar.bmp` (164x314), `wizard-sidebar@2x.bmp` (328x628),
`wizard-header.bmp` (55x58), and `wizard-header@2x.bmp` (110x116).

## Linux and macOS packaging

```sh
cargo build --release
bash installer/scripts/package_linux.sh <version> x64
LAMA_BINARY=target/i686-unknown-linux-gnu/release/lama bash installer/scripts/package_linux.sh <version> x86
bash installer/scripts/package_macos.sh <version> arm64   # or x64
```

`package_linux.sh` runs on Linux and needs `dpkg-deb` and `rpmbuild` for the
Debian and RPM packages; the x86 target makes only a `.tar.gz`. It maps Arch
names to `amd64`/`arm64`/`i386` for `.deb` and `x86_64`/`aarch64`/`i686` for
`.rpm`. `package_macos.sh` runs on macOS. Set `LAMA_BINARY` to package a binary
from a different Cargo target folder.

## Release workflow

`.github/workflows/release.yml` runs for `v*` tags and builds:

| Job | Runner | Targets |
| --- | --- | --- |
| `windows-x64` | `windows-latest` | x64 setup, zip, portable zip with pinned TCC sidecar |
| `windows-x86` | `windows-latest` | x86 setup and zip (MSVC cross target) |
| `windows-arm64` | `windows-latest` | arm64 zip (MSVC cross target) |
| `linux-x64` | `ubuntu-latest` | x64 tar.gz, deb, rpm |
| `linux-arm64` | `ubuntu-24.04-arm` | arm64 tar.gz, deb, rpm (native ARM runner) |
| `linux-x86` | `ubuntu-latest` | x86 tar.gz (`i686-unknown-linux-gnu`, gcc-multilib) |
| `macos-arm64` | `macos-latest` | arm64 tar.gz |
| `macos-x64` | `macos-15-intel` | x64 tar.gz |

The `publish` job waits for all eight jobs, downloads all artifacts, writes
`SHA256SUMS.txt`, and publishes the GitHub Release. Tags with a hyphen after
the version (for example `v0.1.6-s4nsnf`) are marked as prereleases. Windows
signing is skipped unless both `WINDOWS_CERT_BASE64` and
`WINDOWS_CERT_PASSWORD` secrets are set. Generated files stay in the ignored
`installer/dist/` directory.
