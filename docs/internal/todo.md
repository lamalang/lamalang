# Lama Lang — Internal TODO

> Actionable backlog only. `docs/internal/todo.lc` is legacy project history and is not the active spec.
>
> Syntax decisions: `try/catch` is removed (do not plan it); `blueprint` is merged with `struct` and kept as a type name.

## v0.1.7-g2 (completed)
- [x] **Lexer escapes**: add `\xNN` (exactly two hex digits, `00`–`FF`) to string and char literals, add `\?`, audit `\0`, `\n`, `\r`, `\t`, `\\`, `\"`, `\'`, `\a`, `\b`, `\f`, `\v`, and reject malformed `\x` with a clear lexer error.
- [x] **C/C++ literal emission guard**: emit control bytes as `\xHH` and break literals (`""`) before a following hex digit so `"\x1bAB"` does not greedily parse; `\0` no longer emits a raw NUL byte into generated C/C++ source.
- [x] **`std::color` cleanup**: use `"\x1b["` / `"\x1b[0m"` directly (remove the `(27 as char)` workaround).
- [x] **`typeof(...).has_handle("display")`**: resolve associated-const helper return types so `impl`-declared `handle display` reports `true` on interpreter, C++, and C99; assertion restored in `tests/95_color_helpers.lc`.
- [x] **Length-aware string printing**: `char[]` uses `fwrite` on C99, C++ `char*` prints its length header with `fwrite`, and interpreter strings print their full contents; bare C `const char*` keeps the `fputs` fallback. Embedded `\0` printing is covered for `char[]` buffers across all three backends.
- [x] **`new T[len]` footgun diagnostic**: a one-element `new T[len]` initializer warns and points to `new T[](len)` for allocation counts; existing multi-element fixtures compile unchanged.
- [x] **Centralized compiler diagnostic colors**: one `diag_style()` helper in `src/main.rs` honors non-empty `NO_COLOR` and stderr TTY detection, and enables Windows virtual-terminal processing; user `eprint`/`std::color` behavior is unchanged.
- [x] **Safe `fastlang` text cleanup**: runtime overflow messages now say `lama`; ABI symbols (`fastlang_*`, `FASTLANG_*`, `fast_std`) and directory paths stay unchanged for a future dedicated pass.
- [x] **Read-only `null` audit**: `null` is not a lexer/parser/AST/analyzer keyword or literal; only C/Rust pointer comments, `Stdio::null()`, and a test message contain the word.

## v0.1.7-g3 (current patch)
- [x] **Quiet default compile/run IO**: gate `Compiling ...`, `Loading module ...`, `Including external library ...`, C99/C++ `Compilation successful!`, C++ `Compiling to ...` / library build status, `--- [Running ...] ---` banners, and the C++ trailing run newline behind `-v` / `--verbose`. Without verbose, `lama run` prints only program output; warnings and errors are unchanged. Bare `lama -v` still prints the version; `-v` after a command or source file is the verbose alias. Regression test: `quiet_default_run_output_and_verbose_status_all_backends`.
- [x] **Windows test-runner file-lock fix**: write shared generated files under `build/lama_test/lib` only when their bytes change, with bounded retry on transient Windows sharing errors; `lama test -b c99` passed `232/232` three times consecutively.
- [x] **Clippy warning reduction** (folded from `v0.1.7-g4`): reduced from `274` binary / `275` test-target warnings to `13` / `13` with no new `#[allow(...)]`. Remaining: 7 Cranelift `collapsible_if` (backend untouched), 4 `too_many_arguments` (deferred), 2 `missing_const_for_thread_local` (not cleanly fixable: initializer is already `const` or `HashMap::new` is not `const` in this toolchain).
- [x] **`#[allow(dead_code)]` cleanup**: removed the stale allowance on `register_source_file` (used by the loader) and deleted the unreferenced `extract_iter_payload_type` helper.
- [x] **Release-notes heading fix**: `## v0.1.7g3` -> `## v0.1.7-g3`.
- [x] **Final Gamma closing patch**: `G1`–`G7` fixed; `str` byte `.len` vs `ustr` scalar `.len`; `\xNN` policy (`str` UTF-8-consistent `00`–`FF`, `ustr` ASCII-only `00`–`7F`); `"..."` interpolation hardening (`\{{`/`\}}`, nested literals/blocks/comments, accurate line/column), physical multiline strings with CRLF normalization, and `u"..."` non-interpolation; `lambda`/`fn` explicit parameter lists with optional inferred return, and clear rejection of bare `lambda`/`fn` and variadic markers in type annotations. Tests: `tests/96_gamma_closing_parity.lc`, `tests/fail_24`–`fail_28`, `tests/fixtures/unit_tokenstream_concat_boundary.lc`, and integration tests `gamma_g6_interpreter_recursion_guard_returns_error` and updated `color_eprint_and_color_display_all_backends`. Gamma is closed.
- [ ] **Variadic `lambda`/`fn` type annotations** (deferred to **Beta 1**, alongside type reflection and TokenStream work): currently rejected with a clear diagnostic covered by `tests/fail_26_variadic_fn_type.lc`. Supporting variadic markers inside callback type annotations needs the broader variadic rework; do not drop this item.
- [ ] **`ustr`/`str` internals and `G2` length registry** (deferred to Beta / Alpha `fat-slice`): interpreter `Frame::define_typed`/`ustr` tracking, struct-field/return lowering details, `str`/`ustr` internal representation, raw single-byte `\x80`–`\xFF` storage, and removal of the C99 `__fl_str_cat_len` length registry are intentionally frozen for Gamma and will be revisited in the coordinated `fat-slice` pass.
- [x] **C99 callback-return `int64_t` fallback**: removed in `v0.1.7-g3`; unresolved `lambda`/`fn` callback return types now emit a clear C99 diagnostic at `src/backend/c/types.rs:393` (`fn_ptr_ret`), and `resolve_lambda_signature` in `src/backend/c/expr.rs:1380` infers from the lambda body instead. Callback parameter-type fallback (`fn_ptr_param_types`, `src/backend/c/types.rs:378`) is unchanged.
- [ ] **TokenStream `def ... end` capture/refeed and embedded-print cleanup** (deferred beyond Gamma): `TokenStream.concat` boundary spacing is fixed (`G5`), but arbitrary-anchor `def ... end` token-slice capture and direct parser refeed remain out of scope; the compiler lexer/parser token trees, comptime `Value::TokenStream` conversion, macro/attribute expansion, and C++/C99 emission share the current representation, so a safe change needs a staged refactor with cross-backend macro/embedded-print fixtures.
- [ ] **Deferred beyond Gamma**: Goose-style trailing blocks; Cranelift AOT (separate workstream, untouched and unignored); Beta/Alpha items below.

## v0.1.7-g4 (Clippy cleanup folded into v0.1.7-g3)
- [x] **Clippy warning reduction**: moved to `v0.1.7-g3`.
- [x] **`#[allow(dead_code)]` cleanup**: moved to `v0.1.7-g3`.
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
