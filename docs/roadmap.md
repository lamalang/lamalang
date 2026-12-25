# Roadmap

## Working

- Interpreter, C99, and C++20 backends; experimental Cranelift AOT path.
- Pattern macros with syntax matching, AST injection, `$`-local hygiene, expansion provenance, and bounded backtracking.
- Compile-time validation and expression services, including `@compile::backend()` and `@compile::is_comptime()`.
- `handle`-based operators, display, drop, copy, share, iteration, and assignment hooks.
- Custom attributes, `#[extend]` inheritance, and `#[run]` entry targets.
- Project manifests, CLI commands, and Windows/Linux release installers.
- Standard-library modules for I/O, formatting, collections, ranges, math, time, memory, threads, networking, HTTP, documents/HTML, TOML, errors, and SQLite.

## Paused / Discontinued

- `std::coroutine` (`go` struct).

## Planned

- `std::color` implementation.
- Pass-2 type-directed macro dispatch for same-shape typed captures (`R5`).
- Macro import/export redesign and controlled core-syntax overloading.
- Lightweight `requires` and bounds-check-elision contracts.
- Memory-management and borrow-checking improvements plus broader diagnostics.
- Full standalone interpreter coverage and general definition-site resolution of free macro identifiers across modules.
- IR emission wiring and CPU target selection for `--emit-ir`/`--ir-out` and `--target`.
- General C struct-by-value FFI, callbacks, variadics, and `i64`-returning three-argument interpreter calls.
- Tuple support as a dedicated type, including function parameters.
- Installer self-update support.

See [Backends & Known Limitations](backends.md) for current boundaries and [Macros](language/macros.md) for deferred macro behavior.
