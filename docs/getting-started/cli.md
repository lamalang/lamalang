# CLI Reference

The binary name is `lama`; the Cargo package is `lamac`.

```bash
lama --help
lama --version   # prints: lama 0.1.6-s3nsnf
```

`--help`, `-h`, `-help`, or no arguments print the help text. `--version`, `--v`, or `-v` (as the first argument) print the version.

Every subcommand accepts `--help` / `-h` for its own usage line, and `lama help <SUBCOMMAND>` prints the same text. For example:

```bash
lama --help
lama update --help
lama help update
lama build --help
```

## Subcommands

| Command | Purpose |
| --- | --- |
| `lama new <NAME> [--type\|-t bin\|lib] [-y\|--yes]` | Scaffold a project. `from_str` also accepts `binary`/`app` for binaries and `module`/`library` for libraries. |
| `lama init [--type\|-t ...] [-y\|--yes]` | Initialize a project in the current directory. |
| `lama run [SCRIPT\|FILE\|TARGET] [ARGS...]` | Run a script from `Lama.toml`, a source file, the current project, or a function selected by `#[run(name)]`/`#[test]` (`lama run test` selects `#[test]`). Use `--` to separate program arguments when needed. Extra arguments are passed to the program. |
| `lama build [FILE] [OPTIONS]` | Compile a source file or the current project to a native executable (or selected output). |
| `lama test` | Compile and run every `.lc`, `.fast`, and `.fs` file directly in `tests/`. Each file is compiled to `build/<stem>.exe` and executed. This is a file runner, not a `#[test]` filter. |
| `lama clean [PATH]` | Remove generated build output (default `<project>/build`, or the given path context). |
| `lama lib list` | List libraries registered in the global configuration. |
| `lama lib add <PATH>` | Register a library path. |
| `lama lib remove <PATH>` / `lama lib rm <PATH>` | Remove a registered library path. |
| `lama registry list` | List known dependency registry entries. |
| `lama registry add <NAME> <URL> [VERSION] [DESCRIPTION]` | Add or update a registry entry. |
| `lama registry import <PATH>` | Import registry entries from a TOML file. |
| `lama pkg add <NAME> [VERSION]` | Add a dependency to `Lama.toml` and install it. |
| `lama pkg install` | Fetch/register packages listed in the manifest. |
| `lama add <NAME> [VERSION]` | Direct alias for `lama pkg add`. |
| `lama update [OPTIONS]` | Update Lama from GitHub Releases. See [Update flags](#update-flags). |
| `lama help [SUBCOMMAND]` | Show top-level help or the usage line for one subcommand. |

`lama run <target>` selects a zero-argument function annotated with `#[run(<target>)]` or `#[test]` (target `test`). If no function matches, the command reports an error. See [Attributes](../language/attributes.md#run-target-example).

## Build and run flags

| Flag | Behavior |
| --- | --- |
| `-d`, `--debug` | Enable debug build/compiler diagnostics and debug metadata. |
| `-v`, `--verbose` | Enable verbose compiler output, including compile/link status lines, entry paths, and run banners. Also enables the `Verbose` compile-time flag checked by `_ffi_scope_`. Without it, `lama run` prints only program output; warnings and errors still appear. Bare `lama -v` still prints the version. |
| `--debug-error`, `--debug-errors` | Enable detailed compiler error output. |
| `--timings` | Print compile phase timings. |
| `-o`, `--output <PATH>` | Write the executable to `PATH`. |
| `-I`, `--include <DIR>` | Add an include/search directory. May be repeated. |
| `-b`, `--backend <BACKEND>` | Select `cpp` (default for builds), `c99`, `cranelift`, or `interpreter`. Aliases: `i` and `interp` mean `interpreter`; `native` means `cranelift`. |
| `--ast`, `--emit-ast [FILE]` | Dump the parsed AST. If the next token is not a flag, it is used as the AST output file; otherwise the default dump path is used. |
| `--ast-out <FILE>`, `--ast-file <FILE>`, `--json-ast <FILE>` | Write a JSON AST to `FILE`. |
| `--emit-expanded [FILE]`, `--expanded [FILE]` | Emit macro-expanded source; `FILE` is optional. |
| `--emit-cpp`, `--cpp-only` | Emit generated C++ source. Valid with the `cpp` and `c99` backends; rejected for `interpreter` and `cranelift`. |
| `--emit-ir [FILE]`, `--print-ir [FILE]` | Accepted by the CLI parser. **Known limitation:** the emit-IR switch and output path are discarded, so no IR file is produced. |
| `--ir-out <FILE>`, `--ir-file <FILE>` | IR output path flags, parsed with the same limitation as `--emit-ir`. |
| `--aot` | Ahead-of-time mode for the Cranelift backend. Using a custom output path with Cranelift implies `--aot`. Rejected for other backends. |
| `--target <TARGET>` | Passed to the module loader as a target/module selection path. **Known limitation:** it is not a CPU architecture selector despite the help text. |
| `--clean` | Remove intermediate generated source/library artifacts after a successful native build. |
| `-- <ARGS>` | Stop option parsing and forward remaining arguments to the program in `lama run`. |

## Update flags

`lama update` goes through the same main CLI dispatcher as every other subcommand.

| Flag | Behavior |
| --- | --- |
| `--check` | Check for a newer release without installing it. |
| `--version <tag>` | Install or switch to a specific release (for example `v0.1.6-s4nsnf`). |
| `--channel <name>` | `stable`, `prerelease`, or `auto` (default: `auto`). |
| `--yes`, `-y` | Do not ask for confirmation. |
| `--from <archive>` | Install from a local release archive (no network). |
| `--sha256 <hex>` | Expected SHA-256 for `--from` when no `SHA256SUMS.txt` is next to it. |
| `-h`, `--help` | Show update help. |

`auto` uses the newest stable release when one exists, and falls back to the newest prerelease when a repository has only prereleases.

```bash
lama update
lama update --check
lama update --version v0.1.6-s4nsnf
lama update --channel stable|prerelease|auto
lama update --yes
lama update --from ./lama-0.1.6-s4nsnf-linux-x64.tar.gz
lama update --from ./lama.zip --sha256 <hex>
lama update --help
```

`lama update` checks the archive SHA-256 before it changes `bin/` or `std/`. It updates the installed layout only (`bin/lama` with a sibling `std/`). A standalone executable copied to a USB drive uses its embedded standard library and is not changed by `lama update`.

## Backend selection rules

1. An explicit `-b`/`--backend` wins. Unknown backend names are rejected.
2. Otherwise, the manifest's `package.backend` is used.
3. Otherwise, `build` defaults to `cpp`.
   For the C99 backend, the compiler lookup order is `LAMA_CC`, `CC`, `gcc`, `clang`, then the `<exe_dir>/tcc/` sidecar.
4. For `run` with no manifest backend, no explicit backend, no `-o`, and when compiling before running, the requested backend becomes `interpreter`. If the interpreter cannot execute a construct and the backend was not explicit, the compiler falls back to C99.

A scaffolded project writes `backend = "cpp"` into `Lama.toml`, so `lama run` inside a new project uses C++ rather than the interpreter.

## Exit status and diagnostics

- CLI parsing errors print to standard error and exit with status `2`.
- Compilation or runtime setup failures exit with status `1`.
- `lama run` preserves the exit code returned by the program's `main`.
- `lama test` compiles and runs test files in sorted order and reports pass/fail counts.

See [Compiler](../compiler.md) for the compilation pipeline and [Backends & Known Limitations](../backends.md) for feature support.
