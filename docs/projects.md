# Projects and `Lama.toml`

Lama projects use a `Lama.toml` manifest. The compiler looks for it in the
current directory and then in its parents. `Fast.toml` and `fast.toml` remain
legacy fallbacks and produce a deprecation warning; `Lama.toml` takes priority
when both names exist.

## Minimal manifest

```toml
[package]
name = "hello"
version = "0.1.0"
type = "bin"
main = "src/main.lc"
backend = "cpp"
```

`type` may be `bin` for an executable package or `module`/`lib` for a library
package. A binary defaults to `src/main.lc`; a module defaults to
`src/lib.lc` when `main` is omitted. Legacy `.fast` and `.fs` entry files are
accepted with a deprecation warning.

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

`link_flags` contains native linker flags or library names required by the
project. Their interpretation depends on the selected native toolchain.

## Scripts

Project scripts are named commands stored in the manifest:

```toml
[scripts]
dev = "lama run"
release = "lama build --clean"
```

Scripts are project conveniences; they do not introduce new language syntax.

## Dependencies and paths

```toml
[dependencies]
some_package = "1.0.0"

[paths]
packages = "packages"
libraries = ["native", "vendor"]
```

`packages` selects the project-local package directory. `libraries` adds
project-local native library search paths.

## Global compiler configuration

The compiler keeps optional global settings in `.lama/config.toml`. The path
can be overridden with `LAMA_CONFIG_PATH`; `LAMA_STD_PATH` overrides the
standard-library location. If the Lama settings are absent, legacy
`.fast/config.toml`, `FAST_CONFIG_PATH`, `FAST_STD_PATH`, and
`/usr/share/fastlang/std` are still read with deprecation warnings.

```toml
default_backend = "cpp"
cxx_compiler = "g++"
library_paths = ["C:/libs"]
std_path = "C:/lama/std"
packages_dir = "C:/lama/packages"
```

Global configuration is for toolchain and search-path defaults. Project
settings in `Lama.toml` take precedence where both are provided.

