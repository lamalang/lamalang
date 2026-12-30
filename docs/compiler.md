# Compiler

Lama's toolchain is the Rust package `lamac`, which builds the `lama` binary (`0.1.6-s3nsnf`).

## Compilation pipeline

1. **Source loading** — resolve local files, standard library modules (`src/std`), configured include directories, installed `std` locations, and manifest packages.
2. **Lexing and parsing** — build the AST, including declarations, macro declarations, and executable blocks.
3. **Macro registration and compile-time evaluation** — evaluate pattern macros and `@compile` blocks against the active backend, configuration, and compiler flags.
4. **Semantic analysis** — validate types, visibility, handles, inheritance/extension rules, and compile-time invariants.
5. **Monomorphization and reachability** — instantiate generics and prune unreachable code/libraries.
6. **Backend emission** — interpret the program, emit C99, emit C++20, or attempt Cranelift AOT compilation.
7. **Native build** — compile generated code with the system toolchain (`gcc`/`clang` for C99, `g++` for C++20) and link the C runtime libraries from `src/std/clib`.

Macro expansion happens before code generation, so macros can produce declarations, statements, expressions, or compile-time diagnostics. See [Macros](language/macros.md) and [Compile-Time Execution](language/compile-time.md).

## Backends

| Backend ID | Aliases | Output |
| --- | --- | --- |
| `interpreter` | `i`, `interp` | Tree-walking execution in the `lama` binary. Falls back to C99 for unsupported constructs when the backend was not explicit. |
| `c99` | — | C source compiled with a C99 compiler. |
| `cpp` | — | C++20 source compiled with `g++`. Default for builds. |
| `cranelift` | `native` | Cranelift-based native compilation. Experimental/partial; see [Backends & Known Limitations](backends.md). |

Select the backend with `-b`/`--backend` or `package.backend` in `Lama.toml`.

## Useful compiler switches

```bash
lama build src/main.lc -b c99 -o out/hello
lama build -b cpp --emit-cpp
lama run src/main.lc -b interpreter
lama build --ast-out ast.json
lama build --emit-expanded expanded.lc
```

Flags are parsed in `src/cli.rs`; see the [CLI Reference](getting-started/cli.md) for every subcommand and option, including current limitations on `--emit-ir` and `--target`.

## Diagnostics and debugging

- `--debug` enables debug-oriented compilation metadata.
- `-v` / `--verbose` enables verbose compiler output (status lines, entry paths, and run banners) and the `Verbose` compile-time flag. Without it, compile/run status output is silent; warnings and errors still appear.
- `--debug-error` / `--debug-errors` enable detailed error output.
- `--timings` prints phase timing information.
- `--ast`, `--ast-out`, and `--emit-expanded` inspect parsing and macro expansion.

Source files may use `.lc` as well as the legacy `.fast` and `.fs` extensions. Legacy manifest names `Fast.toml`/`fast.toml` are still recognized by the manifest loader.

## Compiler API documentation (Rustdoc)

The compiler crate is `lamac`. Generate the API reference locally with:

```bash
cargo doc --no-deps --open
cargo doc --no-deps --document-private-items --open
```

<script setup>
import { withBase } from 'vitepress'
</script>

The binary target is named `lama`, so rustdoc writes `target/doc/lama/index.html`. The documentation site publishes the same output at:

- <a :href="withBase('/api/lama/index.html')" target="_self">Compiler API Docs (Rustdoc)</a>

The deploy workflow runs `cargo doc --no-deps` and copies `target/doc/*` into `docs/.vitepress/dist/api/` before it uploads the Pages artifact.
