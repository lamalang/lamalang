# Projects and `Lama.toml`

Lama projects use a `Lama.toml` manifest. The compiler looks for it in the current directory and then in parent directories. `Fast.toml` and `fast.toml` are still accepted as legacy fallbacks with a deprecation warning; `Lama.toml` takes priority when both exist.

## Minimal manifest

```toml
[package]
name = "hello"
version = "0.1.0"
type = "bin"
main = "src/main.lc"
backend = "cpp"
```

- `type` may be `bin` (`binary`/`app` are accepted aliases) for an executable or `module` (`lib`/`library` are accepted aliases) for a library. `bin` is the default.
- A binary defaults to `src/main.lc`; a module defaults to `src/lib.lc` when `main` is omitted (the generated manifest still writes `main`).
- Legacy `.fast` and `.fs` entry files are accepted with a deprecation warning.
- `backend` is optional; when omitted, builds use the configured default backend (`cpp` by default).

## Package fields

```toml
[package]
name = "my_app"
version = "0.1.0"
type = "bin"
main = "src/main.lc"
description = "An example Lama application"
authors = ["Author Name"]
license = "MIT"
backend = "cpp"
link_flags = ["raylib"]
```

`link_flags` contains extra linker flags or library names passed to the native toolchain.

## Scripts

Project scripts are named commands stored in the manifest:

```toml
[scripts]
dev = "lama run"
release = "lama build --clean"
```

`lama run <script>` looks up the name in this table and runs the associated command. Scripts are project conveniences, not language syntax.

## Dependencies and paths

```toml
[dependencies]
some_package = "1.0.0"

[paths]
packages = "packages"
libraries = ["native", "vendor"]
```

- `[dependencies]` maps package names to versions. `lama pkg add` and `lama pkg install` update the manifest and fetch/register packages.
- `[paths] packages` selects the project-local package directory (the scaffold uses `packages`).
- `[paths] libraries` adds project-local native library search paths.

## Global compiler configuration

Optional global settings live in `.lama/config.toml`. Override the path with `LAMA_CONFIG_PATH`, or the standard library location with `LAMA_STD_PATH`. Legacy `.fast/config.toml`, `FAST_CONFIG_PATH`, `FAST_STD_PATH`, and `/usr/share/fastlang/std` are read as deprecated fallbacks.

```toml
default_backend = "cpp"
cxx_compiler = "g++"
library_paths = ["C:/libs"]
std_path = "C:/lama/std"
packages_dir = "C:/lama/packages"
```

The global configuration is for toolchain and search-path defaults. Project settings in `Lama.toml` take precedence where both are provided.

See [CLI Reference](getting-started/cli.md) for `lama new`, `lama init`, `lama lib`, `lama registry`, and `lama pkg`.
