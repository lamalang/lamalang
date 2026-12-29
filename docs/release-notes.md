# Release Notes

> Ordering convention: newest first. Always add each new release section at the top of this file, directly above the previous entry (and above older entries such as `0.1.6-s3nsnf`). Never append new notes at the bottom. Use the Git tag as the section heading (for example `v0.1.7g2`). The release workflow extracts the section whose heading matches the pushed tag.

## v0.1.7g2

Gamma 2 pre-release. The Cargo package version is `0.1.7-g2`, and `lama --version` prints `lama 0.1.7-g2`.

Highlights:

- `eprint` and `eprintln` now write ANSI red error text to stderr across the interpreter, C++ and C99 backends, resetting with `\x1b[0m`; `NO_COLOR` disables the escape codes, and `clib/fmt.h` enables Windows `ENABLE_VIRTUAL_TERMINAL_PROCESSING` on stdout/stderr consoles.
- `std::color` now exports a self-contained `public struct Color` (`uint8 r/g/b`, `bool is_reset`) with zero imports. It exposes `Color::RESET` and `Color::BLACK`/`RED`/`GREEN`/`YELLOW`/`BLUE`/`MAGENTA`/`CYAN`/`WHITE` constants, `Color(r, g, b)`, `to_ansi()`, `paint(text)`, and `handle display`, so `print`/`println` emit `\x1b[38;2;r;g;bm` (or `\x1b[0m` for `RESET`) automatically on all three backends. `RESET` stays distinct from `BLACK`, and `std::fmt` does not re-export `std::color`. C++ now emits `handle` methods declared in `impl T` blocks and prints pointers to displayable values through their `display()` method.
- `print`/`println` concatenate their arguments with no separator. The C++ backend merges `impl` handle methods into the struct definition, and `clib/fmt.h` dereferences pointers to values with `handle display` when printing (`new Color(...)`).
- C99 interpolated-string expressions now report the `str` type during overload selection, fixing `` println(`...{{...}}...`) `` resolving to the `int32` variadic overload instead of the `str` overload.
- The `Color`/interpolated `println`/`eprint` repro now passes on the interpreter, C++ and C99 backends. Interpreter thread spawning rejects closures that reference captured locals instead of clearing `closure_env`, and scalar array sharing is limited to FFI buffer (`auto`/pointer) parameter pass-through while ordinary array copies keep value semantics.
- Interpreter resolution now carries defining namespaces through registered functions and methods; the Value VM also handles generic return coercion, string-array normalization, and the exercised HTTP, native syscall, and thread paths.
- C99 fixes include generic array `cast<Target>` method specialization, qualified-call reachability, lambda tail-expression return inference, and `number` lowering to `double` so fractional results are preserved. Native thread callbacks use an explicit function type and the C helper in `clib/thread.h`.
- C++ fixes include module/subnamespace imports, late concrete-type declarations, generic enum payload construction, static `Type::init(...)` calls, and compile-ready coroutine, TOML, and list code.
- `lama test` recursively discovers nested `.lc` fixtures and checks `EXPECT`, `EXPECT_ERROR`, `COMPILER_EXPECT`, `INPUT`, and `EXPECT_EXIT`; the Cranelift fixture directory remains opt-in. The obsolete C99 negative test for compile-time `@compile::backend()` resolution was replaced with a compile-output assertion.
- Standard-library and regression updates cover UTF-8 input, length-aware C string output, `std::string`, `this { ... }` rewriting, bitwise precedence, list removal/replacement, and source-location/API design notes.

Verification on the release-closing worktree (2026-12-29, after the `struct Color` refactor):

- `cargo build --offline`: exit 0.
- Display probe via `lama.exe run` on interpreter, `-b cpp`, and `-b c99`: each exit 0. Program output includes `\x1b[38;2;255;0;0merror text\x1b[0m`, `\x1b[38;2;10;200;30mrgb\x1b[0m`, `\x1b[38;2;0;0;0mblack\x1b[0m`, `\x1b[0mreset\x1b[0m`, and `\x1b[38;2;0;0;255mwrapped\x1b[0m`. Interpolated `` println(`Color: r = {{255}}, g = {{0}}, b = {{0}}`) `` and `eprint` output are unchanged.
- `lama test`, `lama test -b cpp`, and `lama test -b c99`: each `232 passed, 0 failed` (the deleted `tests/94_color_eprint_repro.lc` is not recreated).
- Examples: `7 passed, 0 failed`.
- `cargo test --offline --no-fail-fast -- --test-threads=1`: 12 unit tests passed; integration tests had 18 passed, 1 failed, and 1 ignored. The sole failure is the existing Cranelift AOT suite: 121 fixtures passed and 75 failed while defining `input`.
- `cargo clippy --offline --all-targets`: exit 0; 274 warnings for the binary and 275 for the test target (277 warning lines including summaries, unchanged from baseline), with no new warnings in edited code.

Known limitations:

- Cranelift AOT remains experimental; the unfiltered AOT fixture suite still fails with `Failed to define function input` (deferred to `v0.1.7-g3`).
- Interpreter thread spawning rejects closures that reference captured locals; capture-free closures run on fresh interpreter threads. General C ABI callbacks and aggregate-by-value FFI remain limited.
- C99 `panic` and `@sys::exit` cleanup still covers only the current function's active scopes.
- `std::coroutine` remains paused rather than a stable API.
- Deferred to `v0.1.7-g3`: TokenStream refactor, embedded-print and temporary string-concat cleanup, Cranelift AOT, and the remaining planned tasks in `docs/internal/todo.md`.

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
- Full standard-library coverage on Cranelift and the paused `std::coroutine` module.
- Self-update flow in the installer.

For artifacts and tag history, see [GitHub Releases](https://github.com/lamalang/lamalang/releases).
