---
title: Install Lama
---

# Install Lama

Pick the release, operating system, architecture, and install method. The
downloads and one-line commands below match the assets built by the release
workflow.

<InstallSelector />

## Verify the install

Open a new terminal after installing:

```bash
lama --version
lama --help
lama update --help
```

## Standalone and USB portable mode

The standard library is embedded in the `lama` binary at compile time. You can
copy only `lama.exe` (or `lama` on Linux/macOS) to an empty folder or a USB
drive and run interpreter programs that import `std::fmt`, `std::string`, and
other standard modules. The compiler unpacks the embedded standard library into
a versioned cache folder on first use:

- Windows: `%LOCALAPPDATA%\lama\std-<version>-<id>`
- macOS: `~/Library/Caches/lama/std-<version>-<id>`
- Linux: `$XDG_CACHE_HOME/lama/std-<version>-<id>` or `~/.cache/lama/std-<version>-<id>`

On-disk standard library folders take priority over the embedded copy:

1. `LAMA_STD_PATH` environment variable.
2. `FAST_STD_PATH` environment variable (deprecated, prints a warning).
3. `std_path` in the global configuration (`.lama/config.toml`).
4. Installed paths: `/usr/share/lama/std` and `/usr/local/share/lama/std`.
5. `src/std` or `std` next to the executable (up to five parent folders).
6. `src/std` or `std` in the current working directory.
7. The embedded standard library (unpacked to the cache folder above).

The Windows x64 portable archive (`lama-<version>-windows-x64-portable.zip`)
has this layout:

```text
lama.exe
std/
tcc/                  (optional; Tiny C Compiler sidecar for C99 only)
LICENSE
README.md
VERSION
README-PORTABLE.txt
```

Copy the folder to a USB drive and run `lama.exe hello.lc -b interpreter`.
If the `tcc/` folder is present, `-b c99` uses it when `gcc` and `clang` are
not installed. TCC targets C99 only. It is never used for the C++ backend and
it is never embedded inside `lama.exe`. The official TCC win64 package does
not ship Windows socket headers (`winsock2.h`), so programs that need the
Windows `clib` socket/fmt headers may still need `gcc` or `clang`.

### C99 compiler lookup order

The C99 backend picks its compiler in this order:

1. `LAMA_CC`, then `CC`.
2. `gcc` on `PATH`.
3. `clang` on `PATH`.
4. `<exe_dir>/tcc/tcc.exe` on Windows or `<exe_dir>/tcc/tcc` on Linux.

The C++ backend still uses the system C++ compiler.

## C and C++ compiler prerequisites

- **Interpreter only:** no C or C++ compiler is needed for supported
  constructs. If a construct is unsupported and the backend was not set
  explicitly, the compiler can fall back to the C99 backend.
- **C99 backend:** `gcc`, `clang`, or the bundled `tcc` sidecar (C99 only).
- **C++ backend:** `g++` or `clang++`; builds pass `-std=c++20`.
- **From source:** a stable Rust toolchain (`cargo`).

## Supported release targets

| OS | Architecture | Assets |
| --- | --- | --- |
| Windows | x64 | `-windows-x64-setup.exe`, `-windows-x64.zip`, `-windows-x64-portable.zip` |
| Windows | x86 (32-bit) | `-windows-x86-setup.exe`, `-windows-x86.zip` |
| Windows | arm64 | `-windows-arm64.zip` |
| Linux | x64 | `-linux-x64.tar.gz`, `.deb`, `.rpm` |
| Linux | arm64 | `-linux-arm64.tar.gz`, `.deb`, `.rpm` |
| Linux | x86 (32-bit) | `-linux-x86.tar.gz` |
| macOS (CI-built) | arm64 | `-macos-arm64.tar.gz` |
| macOS (CI-built) | x64 | `-macos-x64.tar.gz` |

All file names start with `lama-<version>-`. Checksums for every asset are in
`SHA256SUMS.txt` on the release.

## Updating Lama

Installed copies update themselves from GitHub Releases:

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

- `--check` checks for a newer release without installing it.
- `--version <tag>` installs or switches to a specific release.
- `--channel <name>` selects `stable`, `prerelease`, or `auto` (default).
- `--yes` / `-y` skips the confirmation prompt.
- `--from <archive>` installs from a local release archive without network.
- `--sha256 <hex>` gives the expected hash for `--from` when no
  `SHA256SUMS.txt` is next to the archive.

`lama update` verifies the archive SHA-256 before it touches `bin/` or `std/`.
User files outside the managed items are kept. The portable archive and a lone
USB copy are not installed layouts, so `lama update` does not modify them.

## Package manager templates

Templates for Scoop, winget, Homebrew, and Arch Linux are in
[`installer/manifests/`](https://github.com/lamalang/lamalang/tree/master/installer/manifests).
They are **not yet live** on official registries. Replace the placeholder
hashes with the values from `SHA256SUMS.txt` and submit them after the release
is published.

## Uninstall

- **Windows setup wizard:** use Apps & Features, or run the uninstaller in
  Start Menu. It removes `bin/`, `std/`, the PATH entry, and the `.lc` /
  `.llama` associations.
- **Windows `install.ps1`:** run the script again with `-Uninstall`.
- **Linux and macOS `install.sh`:** run the script again with `--uninstall`.
- **Manual archive install:** delete the folder and remove the PATH entry.

## Build from source

```bash
git clone https://github.com/lamalang/lamalang.git
cd lamalang
cargo build --release
```

Before `cargo build`, run `python installer/scripts/fetch_sqlite.py`. It fills
the gitignored `src/std/clib/sqlite3.c`, which `build.rs` embeds into the
binary. Run it before the build so the embedded `std/` includes SQLite.

The binary is `target/release/lama` (`target\release\lama.exe` on Windows).
`cargo build` also embeds the current `src/std/` tree, so the built binary can
run without a separate `std/` folder.
