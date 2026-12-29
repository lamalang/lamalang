# Lama Lang — Internal TODO

> Actionable backlog only. `docs/internal/todo.lc` is legacy project history and is not the active spec.
>
> Syntax decisions: `try/catch` is removed (do not plan it); `blueprint` is merged with `struct` and kept as a type name.

## v0.1.7-g3 (current patch)
- [x] **Lexer escapes**: add `\xNN` (exactly two hex digits, `00`–`FF`) to string and char literals, add `\?`, audit `\0`, `\n`, `\r`, `\t`, `\\`, `\"`, `\'`, `\a`, `\b`, `\f`, `\v`, and reject malformed `\x` with a clear lexer error.
- [x] **C/C++ literal emission guard**: emit control bytes as `\xHH` and break literals (`""`) before a following hex digit so `"\x1bAB"` does not greedily parse; `\0` no longer emits a raw NUL byte into generated C/C++ source.
- [x] **`std::color` cleanup**: use `"\x1b["` / `"\x1b[0m"` directly (remove the `(27 as char)` workaround).
- [x] **`typeof(...).has_handle("display")`**: resolve associated-const helper return types so `impl`-declared `handle display` reports `true` on interpreter, C++, and C99; assertion restored in `tests/95_color_helpers.lc`.
- [x] **Length-aware string printing**: `char[]` uses `fwrite` on C99, C++ `char*` prints its length header with `fwrite`, and interpreter strings print their full contents; bare C `const char*` keeps the `fputs` fallback. Embedded `\0` printing is covered for `char[]` buffers across all three backends.
- [x] **`new T[len]` footgun diagnostic**: a one-element `new T[len]` initializer warns and points to `new T[](len)` for allocation counts; existing multi-element fixtures compile unchanged.
- [x] **Centralized compiler diagnostic colors**: one `diag_style()` helper in `src/main.rs` honors non-empty `NO_COLOR` and stderr TTY detection, and enables Windows virtual-terminal processing; user `eprint`/`std::color` behavior is unchanged.
- [x] **Safe `fastlang` text cleanup**: runtime overflow messages now say `lama`; ABI symbols (`fastlang_*`, `FASTLANG_*`, `fast_std`) and directory paths stay unchanged for a future dedicated pass.
- [x] **Read-only `null` audit**: `null` is not a lexer/parser/AST/analyzer keyword or literal; only C/Rust pointer comments, `Stdio::null()`, and a test message contain the word.
- [ ] **TokenStream refactor / embedded-print and temporary string-concat cleanup**: deferred from g2 and not part of this g3 patch; next structural cleanup pass.

## v0.1.7-g4
- [ ] **Clippy warning reduction**: reduce from the `274` binary / `275` test-target warning baseline.
- [ ] **`#[allow(dead_code)]` cleanup**: remove stale allowances and dead code.
- [ ] **TokenStream refactor** carry-over from g3, if not completed first.

## Beta
- [ ] **First-class `tuple`** type.
- [ ] **Unified declaration syntax**: one primary form, `x : int32 = 10;`.
- [ ] **`null` + `unsafe` (raw pointers)**.
- [ ] **`lama check`**: semantic-check path with an explicit no-codegen guarantee.
- [ ] **`0..n` contract unification**: align `std/types/collections/array.lc` and `std/range.lc` on `usize` and one inclusive/exclusive contract.
- [ ] **`std::fs` split** out of `std::io`.
- [ ] **`Option`/`Result` combinators** (`map`, `and_then`, `map_err`, `ok_or`, `unwrap`).
- [ ] **`dbg` helper**.
- [ ] **`__FILE__`** built-in/compile constant.
- [ ] **C/C++ passthrough flags** on `lama build`/`run`.
- [ ] **`@sys` / `@system` capability for `NO_COLOR` and terminal detection** (e.g., `@sys::env`), replacing ad-hoc runtime checks.

## Alpha (Memory & Ownership only)
- [ ] **Unified Arena allocator + Rust-style Ownership**:
  - Explicit `once` / `move` keywords.
  - `ref` / `mutRef` / copy rules.
  - C99 clone policy for by-value parameters and drop-only structs.
  - Define how copy-triggered `share` hooks integrate with move semantics.
- [ ] **Coordinated breaking pass**: fat-slice `{ data, len }` for `str` and arrays plus `fastlang_*` → `lama_*` ABI rename in the same pass. Do not split these renames into unrelated patches.
- **Cranelift AOT is not part of Alpha.** It is deferred as a separate workstream with low probability for this cycle.

## Stable
- [ ] **`lama fmt`** (after the syntax freezes).
- [ ] **`lama doc`**.
- [ ] **Real AST `Span`s** in semantic diagnostics plus "did you mean" suggestions.
- [ ] **Warnings**: `match` exhaustiveness (enums/bools), unused code, and shadowed names.

## Deferred / Low Probability
- [ ] **Cranelift AOT**: `Failed to define function input`; deferred to a separate workstream, low probability for this cycle.
