# Backends & Known Limitations

## Backend support matrix

| Area | `interpreter` | `c99` | `cpp` (default build backend) | `cranelift` (`native`) |
| --- | --- | --- | --- | --- |
| Selection | `-b interpreter`, `-b i`, `-b interp`; default for `lama run` when no manifest backend is set and no output/backend is explicit | `-b c99` | `-b cpp`; default for builds and scaffolded projects | `-b cranelift`, `-b native` |
| Output | Runs in the compiler process; can fall back to C99 for unsupported constructs when the backend was not explicit | C99 source compiled with a C compiler | C++20 source compiled with `g++` | Cranelift native/AOT compilation; `--aot` applies only here |
| Core language | Broad coverage; unsupported constructs trigger the C99 fallback when allowed | Main native reference backend | Full C++ code generation target, including stdlib-backed features | **Partial/experimental**; not all language or stdlib surfaces are covered |
| Standard library | Supported modules work through interpreter intrinsics/FFI where implemented | C standard-library coverage | Default target for projects, HTTP/HTML documents, threads, and SQLite | Partial; do not assume full stdlib support |
| `--emit-cpp` / `--cpp-only` | Rejected | Accepted | Accepted | Rejected |
| `@compile::backend()` | `Backend::Interpreter` | `Backend::C99` | `Backend::Cpp` | `Backend::Cranelift` |

The interpreter is built into the `lama` binary. Interpreter fallback to C99 happens only when `-b` was not explicit.

## Interpreter FFI limits

`src/middle_end/interpreter/ffi.rs` uses a small FFI bridge:

- At most **6 arguments** per call.
- C structs by value are limited to the explicit `FfiI32I32F64 { first: i32, second: i32, third: f64 }` cases:
  - `[I64, I64, F64]` can return that struct as `(i32, i32, f64)`;
  - passing that struct can return `I64`.
- General struct-by-value, callbacks, and variadic calls are **not supported**.
- Mixed 3-argument calls of the form `(Opaque|String, I32|I64, I32|I64) -> I32|I64` route through `ptr3_i_i!(i32, ...)`. There is no `i64`-return overload there, so an `i64` return is truncated to `i32`.
- The related `ptr3_i_f` pointer path also returns `i32`.

See [FFI](language/ffi.md) for native usage.

## SQL workaround on the interpreter

`src/std/sql.lc` builds `Statement` differently per backend:

- Interpreter: `Database::prepare` creates `Statement stmt = new Statement();`, sets `stmt.stmt_handle = stmt_ptr;` and `stmt.is_valid = true;`, then returns the local.
- Non-interpreter: it constructs through a local variable (`Statement stmt = new Statement(stmt_ptr); return stmt;`).

The split avoids passing a constructor argument whose FFI result is a struct by value. It is not a general guarantee for all struct-returning FFI calls.

## CLI options that are parsed but incomplete

- `--emit-ir`, `--print-ir`, `--ir-out`, and `--ir-file` are accepted, but the emit-IR flag and output path are discarded. No IR file is written.
- `--target <TARGET>` is passed to the module loader as a target/module selection path. It is **not** a CPU architecture selector despite the help text.
- `lama test` does not parse `#[test]` attributes. It recursively discovers `.lc`/`.fast`/`.fs` files below the project's `tests/` directory (excluding generated `build`, `target`, hidden folders, and `tests/cranelift/` unless explicitly selected), and honors `EXPECT`, `EXPECT_ERROR`, `COMPILER_EXPECT`, `INPUT`, and `EXPECT_EXIT` directives.

## Standard library gaps

- There are no `std::dom` or `std::web` modules. Use [std::document](stdlib/document.md), [std::html](stdlib/html.md), and [std::http](stdlib/http.md).
- `std::color` provides a self-contained `struct Color` with associated color constants and `handle display`; all three backends print colors through the normal `print`/`println` display path. On Windows consoles the `clib/fmt.h` runtime enables virtual-terminal processing, and `NO_COLOR` disables `eprint`/`eprintln` color.
- `std::coroutine` contains an early `go` struct. It is **Paused / Discontinued** and not part of the stable API.
- `@compile::is_active(...)` reports `false` for `CompilerFlag::Release`, `CompilerFlag::Test`, and `CompilerFlag::Benchmark`; only `Debug` and `Verbose` can be active.

## Language and platform notes

- State machines are function-local label blocks (`@label -> { ... } [limit];`, `goto`, `continue`, `leave`, `handle`). There is no `machine` declaration keyword.
- There is no general `null` literal. Use `undefined` for uninitialized fields and wrapper state; see [Memory and Ownership](language/memory.md).
- Automatic drop and borrow rules are still being refined. Explicit `del`, handle `drop()`, and tested scope cleanup exist; full compile-time borrow checking is not implemented.
- Tuples are not supported as function parameters. See [Functions](language/functions.md#return-tuples-and-destructuring).
- macOS has no installer script or release artifact. Windows x64 and Linux x64 are the packaged release targets.
- `lama update` checks GitHub Releases and updates the installation; you can also update by installing a newer release or rebuilding from source.
- Legacy `.fast`/`.fs` source files, `Fast.toml`/`fast.toml`, and legacy configuration paths are accepted with deprecation warnings.

## Fallback behavior

When `lama run` selects the interpreter implicitly (no explicit `-b`, no manifest backend, no output path) and encounters a construct the interpreter cannot execute, the compiler falls back to the C99 backend. An explicit `-b interpreter` does not switch backends. Native backends require their corresponding compiler toolchain.
