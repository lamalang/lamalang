# Installation

## Download a release

Open the [latest Lama release](https://github.com/lamalang/lamalang/releases/latest) and select the asset for your platform. The release workflow (`.github/workflows/release.yml`) currently publishes:

- Windows setup: `Lama-Setup-*-win64.exe`
- Debian CLI package: `Lama-Setup-*-linux-x64.deb`
- RPM CLI package: `Lama-Setup-*-linux-x64.rpm`
- Portable Linux bundle: `Lama-Setup-*-portable-linux-x64.tar.gz`
- `SHA256SUMS.txt` checksums

The version is inserted into each asset name at release time, so the latest-release page is the stable link to the generated installers. The Linux `.deb` and `.rpm` packages are headless CLI packages; the portable Linux bundle is built separately with optional GUI installer dependencies.

## Build from source

Building the compiler from source requires Rust:

```text
git clone https://github.com/lamalang/lamalang.git
cd lamalang
cargo build --release
```

Place the resulting compiler binary on `PATH` as `lama` or invoke it directly. Building Lama programs for native backends also requires the corresponding C or C++ toolchain.

## Create a project

```text
lama new hello -y
cd hello
lama run
```

## Toolchain configuration

Use the global `.lama/config.toml` for the default backend, native compiler, standard-library path, package path, and native library search paths; `LAMA_CONFIG_PATH` can override its location. `LAMA_STD_PATH` selects the standard-library directory, whose usual system location is `/usr/share/lama/std`. Use `Lama.toml` for project settings. Existing users can still read `.fast/config.toml`, `FAST_CONFIG_PATH`, `FAST_STD_PATH`, and `/usr/share/fastlang/std`; legacy config paths emit a deprecation warning.

