# Release Notes

> Ordering convention: newest first. Always add each new release section at the top of this file, directly above the previous entry (and above older entries such as `0.1.6-s3nsnf`). Never append new notes at the bottom. Use the Git tag as the section heading (for example `v0.1.7g1`). The release workflow extracts the section whose heading matches the pushed tag.

## v0.1.7g1

Gamma 1 pre-release. The Cargo package version is `0.1.7-g1`, and `lama --version` prints `lama 0.1.7-g1`.

Highlights:

- Removed exception syntax: `try`, `catch`, `throw`, and the `error` handle method are no longer keywords or valid constructs. The parser and analyzer reject them with clear diagnostics.
- Added the `panic` keyword statement. Its operand can be an `Error`, a `str` (exit code `1`), or any `Panicable` type whose `handle panic()` returns `Error` (or an `Error` subtype). The analyzer enforces the `Error` return type and the `Panicable` handle contract.
- Runtime `panic` prints `[Lama Runtime Panic] <message> (at <file>:<line>:<col>)`, runs `drop` cleanup, and exits with the resolved code from `Error.code`. It cannot be caught. `@compile::panic expr;` and the `std::error` `$panic` macro stop compilation with a diagnostic at the call site.
- `Error.code` now defaults to `1` (field default and `Error(msg)` constructor). `Error(msg, code)`, `Error(code)`, and explicit field values still set a custom code, including `0`.
- `@sys::exit(code)` runs `drop` cleanup for active scopes, then exits with `code` and no panic message. C++ and the interpreter unwind caller frames; C99 cleans the current function's active scopes.
- Label-limit overflow is now a runtime panic with exit code `5` instead of the old exception path.
- Diagnostics fixes: semantic analysis accumulates multiple errors in block, loop, `match`, and control bodies instead of stopping at the first error; function-style macro calls preserve the call-site span, and macro expansion diagnostics resolve definition file paths; line/column conversion counts characters instead of bytes and ignores `\r`, keeping non-ASCII and CRLF locations aligned.
- Tests: removed obsolete `try`/`catch`/`rethrow`/`throw` fixtures and C99 exception shells; renamed remaining `throw` fixtures to `panic`; added runtime panic, custom `Panicable`, `@sys::exit`, and label-limit contract tests for C++, C99, and interpreter; added negative compile fixtures (`fail_102`–`fail_107`) for non-`Panicable` values, non-`Error` `panic()` returns, and removed `try`/`catch`/`throw`/`handle error` syntax. Fixed integration-test build-directory collisions by using backend-specific build directories.
- Docs: updated error, handle, compile-time, and stdlib error references for the panic contract; added `docs/internal/REPO_MAP.md`; corrected the self-update note in `docs/backends.md`.

Known limitations:

- C99 `panic` and `@sys::exit` drop cleanup covers only the current function's active scopes. Caller-frame drops do not run on C99.
- Cranelift `Failed to define function` failures are pre-existing and remain; the Cranelift suite still has known failures unrelated to this release.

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
