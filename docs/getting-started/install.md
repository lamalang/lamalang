---
title: Install Lama
---

<div class="download-grid">
  <a class="download-card" href="https://github.com/lamalang/lamalang/releases/latest" target="_blank" rel="noreferrer">
    <span class="download-card-title">Windows x64</span>
    <span class="download-card-sub">Lama-Setup-&lt;version&gt;-win64.exe</span>
    <span class="download-card-cta">Download from GitHub Releases</span>
  </a>
  <a class="download-card" href="https://github.com/lamalang/lamalang/releases/latest" target="_blank" rel="noreferrer">
    <span class="download-card-title">Linux x64</span>
    <span class="download-card-sub">.deb &middot; .rpm &middot; portable .tar.gz</span>
    <span class="download-card-cta">Download from GitHub Releases</span>
  </a>
</div>

<p class="download-note">Direct downloads for every release are on the <a href="https://github.com/lamalang/lamalang/releases/latest">Lama Releases page</a>. macOS is not published as a prebuilt installer yet; build from source or use the Linux x64 package under a compatible environment.</p>

## Verify the install

Open a new terminal after installing:

```bash
lama --version   # prints: lama 0.1.6-s3nsnf
lama --help
```

## Before you start: compiler prerequisites

- **Interpreter only:** no C or C++ compiler is needed for supported constructs. If a construct is unsupported and the backend was not set explicitly, the compiler can fall back to the C99 backend, so keep a C compiler available.
- **C99 backend:** `gcc` or `clang`.
- **C++ backend (default for builds):** `g++`; builds pass `-std=c++20`.
- **From source:** a stable Rust toolchain (`cargo`).
- The Windows installer can detect and offer to install C/C++ build tools when they are missing.

## Install on Windows x64

1. Open the [Releases page](https://github.com/lamalang/lamalang/releases/latest) and download `Lama-Setup-<version>-win64.exe` and `SHA256SUMS.txt`.
2. Verify the checksum, then run the installer.
3. The installer installs `lama.exe`, the standard library, the C runtime library, `.lc` file associations, and optional legacy `.fast`/`.fs` associations. It also offers optional setup tasks for PATH and configuration.

## Install on Linux x64

### Debian/Ubuntu package

```bash
sudo apt install ./Lama-Setup-<version>-linux-x64.deb
lama --version
```

### RPM package

```bash
sudo rpm -Uvh ./Lama-Setup-<version>-linux-x64.rpm
lama --version
```

Both packages depend on the system C/C++ runtime (`libc6`/glibc, `libgcc-s1`/libgcc, and `libstdc++6`/libstdc++). They provide the CLI binary and standard library, not the GUI installer.

### Portable bundle

1. Download and extract `Lama-Setup-<version>-portable-linux-x64.tar.gz`.
2. Read the included README, then run `bin/lama --version` directly or launch `bin/lama-setup` for the optional desktop installer.

The portable bundle includes a standalone GUI setup binary built with eframe/egui.

## Build from source

```bash
git clone https://github.com/lamalang/lamalang.git
cd lamalang
cargo build --release
```

The binary is `target/release/lama` (`target\release\lama.exe` on Windows). Add it to `PATH` or invoke it by full path. When running from a checkout, the loader finds the standard library in `src/std`.

## Toolchain configuration and standard library lookup

The standard library is located through these sources, in order of precedence:

1. `LAMA_STD_PATH` — explicit standard library directory.
2. `FAST_STD_PATH` — deprecated fallback with a warning.
3. The `std_path` field in the global configuration.
4. Installed paths: `/usr/share/lama/std` and `/usr/local/share/lama/std` (plus deprecated fastlang paths).

The global configuration is normally `.lama/config.toml` and can be overridden with `LAMA_CONFIG_PATH` (`FAST_CONFIG_PATH` is the deprecated fallback). See [Projects](../projects.md) for the available fields.

## Updating Lama

There is no self-update subcommand and no installer update flow.

- If you installed a release package, install a newer release package over it.
- If you built from source, pull the new revision and run `cargo build --release` again.
