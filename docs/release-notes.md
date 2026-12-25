# Release Notes

## 0.1.6-s3nsnf

The compiler binary is `lama` (Cargo package `lamac`), and `lama --version` prints `0.1.6-s3nsnf`.

Highlights:

- Pattern macros with syntax matching, AST injection, `$`-local hygiene, and bounded backtracking.
- `@compile` blocks with target-aware `@compile::backend()`, context-aware `@compile::is_comptime()`, configuration/flag queries, and compile-time diagnostics.
- `@dependency` compile-time hook; confirmation output is gated by the `Verbose` compiler flag.
- Typed `catch` blocks, `Option<T>` and `Result<T, E=char[]>` helpers, `handle` blocks for display/drop/operator behavior, and explicit `ref`/`mutRef`/`unique`/`pointer` wrappers.
- Function-local state machines with labeled transition blocks, `goto`, `continue`, `leave`, and label-limit error handling.
- User-defined attributes plus built-in `#[extend]`, `#[override]`, `#[abstract]`, `#[sealed]`, `#[auto_key]`, and `#[run]`.
- C++20 (default build backend), C99, interpreter, and experimental Cranelift paths.
- Standard library: `std::io`, `std::fmt`, `std::string`, `std::collections`, `std::range`, `std::math`, `std::time`, `std::mem`, `std::thread`, `std::net`, `std::http`, `std::document`, `std::html`, `std::toml`, and `std::sql` (SQLite).
- `Lama.toml` projects with scripts, dependencies, package paths, and linker flags; global configuration in `.lama/config.toml`.
- Release packages for Windows x64 and Linux x64 (`.deb`, `.rpm`, portable bundle) plus `SHA256SUMS.txt`.

Known gaps tracked for follow-up:

- Pass-2 type-directed macro dispatch (`R5`) and broader parser-transform hooks.
- Interpreter `i64` FFI returns and general C struct-by-value FFI.
- IR output wiring for `--emit-ir`/`--ir-out`, and CPU target selection for `--target`.
- Standalone interpreter coverage of all language features.
- Full standard-library coverage on Cranelift, the planned `std::color` module, and the paused `std::coroutine` module.
- Self-update flow in the installer.

For artifacts and tag history, see [GitHub Releases](https://github.com/lamalang/lamalang/releases).
