# Lama Repository Map

> Snapshot: branch `master` · commit `303ad9283571719453a6a3c5da8b0223eeda382a` · 2026-12-28 · package version `0.1.7-g2`.
> Future AIs: verify every path, symbol, and feature below against current source before making large edits; this map is an index, not authority over code.

## 1. Snapshot & CLI

| Item | Ground truth |
| --- | --- |
| Rust package | `lamac` (`Cargo.toml`) |
| Compiler binary | `lama`, entry `src/main.rs` |
| Primary source/config | `.lc`, `Lama.toml`; loader retains warned `.fast`/`.fs` and `Fast.toml` compatibility |
| Project commands | `new`, `init`, `run`, `build`, `test`, `clean`, `lib`, `registry`, `pkg`, `update`, `help` |
| Version aliases | top-level `--version`, `--v`, `-v` |

Common flags, from `cli::print_help` / `parse_cli`:

- `-h` / `--help`; `-d` / `--debug`; `--verbose`; `--debug-error` / `--debug-errors` / `--debug-er`.
- `-b` / `--backend` (`cpp`, `c99`, `cranelift`, `interpreter`; `i` and `interp` alias interpreter; `native` aliases Cranelift).
- `-o` / `--output`; `-I` / `--include`; `--target`; `--aot`; `--clean`; `--timings`.
- `--ast` / `--emit-ast`; `--ast-out` / `--ast-file` / `--json-ast`; `--emit-expanded` / `--expanded`.
- `--emit-cpp` / `--cpp-only`; `--emit-ir` / `--print-ir`; `--ir-out` / `--ir-file`.
- Unknown dash-prefixed options return `CLI Error: Unsupported flag ...`.
- Caveat: `--emit-ir` options are parsed but main currently discards them; `--target` is a loader/module target, not a CPU target.

| Backend | Current role / maturity |
| --- | --- |
| C++20 (`cpp`) | Main native codegen path; project/build default unless configured otherwise. |
| Modular C99 (`c99`) | Native backend with `main.c` plus reachable `build/lib/*.h` / `*.c`; focused C99 and parity harnesses exist. |
| Interpreter (`interpreter`, `i`) | In-process Value VM after common load/analysis/comptime passes; broad but incomplete runtime/FFI surface. Implicit `run` may fall back to C99; explicit interpreter selection does not. |
| Cranelift (`cranelift`, `native`) | Partial/experimental. JIT path and `--aot` object path exist; do not assume C++/C99 feature parity. |

Backend selection detail: standalone `lama run` with no explicit backend, no manifest backend, and no output path selects the interpreter; `build` defaults to C++. A manifest backend is respected. Check `docs/backends.md` and `src/cli.rs` when changing defaults.

CLI/path notes:

- Arguments after `--` are passed to the executed program; a file may be supplied directly or after `run`/`build`.
- `lama test` recursively discovers project fixtures, honors `EXPECT`, `EXPECT_ERROR`, `COMPILER_EXPECT`, `INPUT`, and `EXPECT_EXIT`, and skips `tests/cranelift/` unless explicitly selected.
- `--verbose` also enables debug tracing; `CompilerFlag::Verbose` is queried by stdlib compile-time code.
- A manifest backend is project policy; an explicit `-b` sets `backend_explicit` and disables interpreter-to-C99 fallback.
- CLI help describes `--target` as a target, but source passes it to `ProjectLoader::load` for module/entry selection.

## 2. Directory & File Map

```text
src/
├── main.rs                 CLI orchestration, diagnostics, analysis, compile pipeline
├── cli.rs                  command parsing, help, project/test commands
├── frontend/
│   ├── lexer/               scanner, tokens, spans, token trees
│   └── parser/              AST, expressions/statements, declarations, macro matcher
├── loader/mod.rs            std embedding, imports, module graph, parse cache
├── middle_end/
│   ├── semantic/            environments, type/access checks, overloads, diagnostics
│   ├── interpreter/         comptime evaluator, macro/attribute expansion, Value VM, FFI
│   └── monomorphize.rs      generic specialization and C99 default resolution
├── backend/{cpp,c,cranelift}/ native emitters and runtime support
├── std/                     embedded Lama stdlib plus clib C helpers
├── project/                 manifest, scaffolding, global config, registry
└── update.rs                self-update/release update logic

docs/
├── getting-started/         install, CLI, quickstart
├── language/                feature references (attributes, types, macros, FFI, etc.)
├── stdlib/                  public stdlib module references
├── internal/                status ledger, OOP notes, actionable todo, raw scratchpad, examples, this map
└── backends.md, compiler.md, roadmap.md, installation.md, projects.md, ...

tests/
├── 01–14                    language basics, memory, macros, modules, compile-time, I/O
├── 15–24                    traits/panic, generics, handles, reflection, web/syscalls
├── 25–43                    macros, attributes, modules, tuples, variadics, ownership
├── 52–63, 90–93             memory, interpreter, parser, C99, and OOP regression fixtures
├── fail_*.lc                negative parser/semantic/comptime/ownership fixtures
├── fixtures/                support modules and manually reusable macro fixtures
├── c99/                     C99 focused and parity fixtures plus helper modules
└── build/                   generated compiler/test output; not source of truth

examples/                    7 top-level `.lc` example programs in this scan
```

High-value subtrees:

- `src/frontend/parser/scope/`: `block.rs` handles block/handle permissions; `struct_decl.rs`, `blueprint.rs`, `enum_decl.rs`, and `function_decl.rs` parse declarations; `macro_decl.rs` owns macro-pattern matching.
- `src/frontend/parser/stmt/`: statement/control/declaration/module parsing; `expr.rs` parses expression precedence and calls.
- `src/middle_end/semantic/analyzer/`: declaration, expression, statement, overload, and type-system checks; `environment.rs` stores symbols/signatures.
- `src/middle_end/interpreter/eval/`: compile-time AST evaluation, expression folding, macro execution/substitution, reflection, and user attributes.
- `src/middle_end/interpreter/`: `vm.rs` runtime; `value.rs`/`program.rs` runtime values and registries; `ffi.rs` checked C ABI subset; `intrinsics.rs` compile-time intrinsic registry.
- `src/backend/c/`: `generator.rs` collects modules/reachability; `decl.rs`, `expr.rs`, `stmt.rs`, `types.rs`, `runtime.rs` emit C99 components.
- `src/backend/cpp/`: `generator.rs` type/function collection; `expr.rs` and `stmt/` code generation; `runtime.rs` generated runtime helpers.
- `src/backend/cranelift/`: `mod.rs` JIT, `aot.rs` object output, plus expression/statement/type lowering and syscall modules.
- `src/project/`: manifest/config/registry/scaffolding; `src/update.rs`: update command.

Public documentation groups:

- `docs/getting-started/`: install, CLI, quickstart; `docs/language/`: syntax, types, functions, memory, macros, modules, errors, FFI, attributes, patterns, state machines.
- `docs/stdlib/`: module/API references, grouped into collections, document, fmt, HTTP/HTML, memory, and other std modules.
- Root docs include `compiler.md`, `backends.md`, `installation.md`, `projects.md`, `stdlib.md`, `language-guide.md`, `release-notes.md`, and `roadmap.md`.
- `docs/internal/` currently contains `OOP.md`, `STATUS.md`, `examples.lc`, and `todo.lc` before this map; internal ledgers are historical notes, not compiler authority.

Test organization details:

- `tests/01–14`: basic language surface; `15–24`: traits, operator/handle, type reflection, compile flow, native syscall, and web cases.
- `tests/25–43`: document/macros, modules, executable blocks, attributes, panic, tuples, initialization, and variadic cases; numbering intentionally has multiple fixtures per unit.
- `tests/52–57`: borrowed wrapper, shared struct, unary precedence, unique ownership, and interpreter/operator edge fixtures.
- `tests/fail_*.lc`: negative expectations are inline `// EXPECT_ERROR:` comments; matching is performed by the shared directory runner.
- `tests/fixtures/`: support-only modules are marked `// TEST_SUPPORT_ONLY`; runner also includes non-support fixture programs there.
- `tests/c99/`: focused native C99 tests and helper module sources; generated C/C++ and binaries under `tests/**/build/` are artifacts.

`src/std/` module tree (46 `.lc` files in this scan):

- Root: `std.lc`, `error.lc`, `io.lc`, `math.lc`, `mem.lc`, `net.lc`, `range.lc`, `sql.lc`, `string.lc`, `thread.lc`, `time.lc`, `toml.lc`, `color.lc`, `coroutine.lc`.
- `collections/`: `collections`, `list`, `map`, `set`.
- `document/`: `core`, `document`, `htmldoc`, `jsondoc`.
- `fmt/`: `convert`, `fmt`, `print`.
- `html/`: `html`, `htmx`, `node`, `parser`.
- `http/`: `http`, `request`, `response`, `router`, `server`.
- `types/`: `comptime`, `error`, `option`, `primitives`, `result`, `types`; `types/collections/`: `array`, `array_string`, `char_impl`, `collections`, `iterator`, `pointers`.
- `clib/`: C/H helpers for `fmt`, `io`, `math`, `net`, `sql`, `thread`, `time`, plus `sqlite3.h` and `fast_runtime_c.h`.

Major Rust file sizes are approximate current line counts (use `open`/source for exact current details):

| File | Lines | Responsibility |
| --- | ---: | --- |
| `src/main.rs` | ~3,595 | entry, diagnostics, pipeline, backend dispatch |
| `src/cli.rs` | ~1,049 | options, subcommands, project test command |
| `src/frontend/lexer/scanner.rs` | ~1,165 | tokenization and balanced token streams |
| `src/frontend/lexer/token.rs` | ~575 | token kinds, `Span`, `TokenTree`, hygiene provenance |
| `src/frontend/parser/parser.rs` | ~452 | parser state, token dispatch, program parse/recovery |
| `src/frontend/parser/ast.rs` | ~2,880 | language AST and type/handle declarations |
| `src/frontend/parser/scope/macro_decl.rs` | ~2,915 | macro grammar, matching limits, anchor/conflict rules |
| `src/loader/mod.rs` | ~1,069 | module resolution, embedded stdlib, parsing/cache |
| `src/middle_end/semantic/analyzer/mod.rs` | ~503 | analyzer state and `analyze` orchestration |
| `src/middle_end/monomorphize.rs` | ~4,248 | generic monomorphization/default resolution |
| `src/middle_end/interpreter/eval/stmt.rs` | ~1,746 | compile-time statement evaluation and macro expansion |
| `src/middle_end/interpreter/vm.rs` | ~5,248 | runtime Value-based interpreter and native bridge |
| `src/middle_end/interpreter/ffi.rs` | ~1,160 | runtime C ABI library/symbol registry |
| `src/backend/c/generator.rs` | ~6,785 | modular C99 collection and emission |
| `src/backend/cpp/generator.rs` | ~3,064 | C++20 code generation |
| `src/backend/cranelift/mod.rs` | ~185 | Cranelift JIT entry |
| `tests/integration_test.rs` | ~2,333 | directory runners, contracts, C99 focused suite |

## 3. Compilation Pipeline

| Stage | Entry / source of truth | Notes |
| --- | --- | --- |
| CLI | `src/main.rs::main`, `src/cli.rs::parse_cli` | Version check and subcommands precede source compilation. |
| Scan | `src/frontend/lexer/scanner.rs::Scanner::scan_all`, `next_token` | Loader uses `Scanner::new`; `Span` file IDs are registered while parsing loaded files. |
| Token/span | `src/frontend/lexer/token.rs::{TokenKind,Token,Span,TokenStream,TokenTree}` | `Span` carries file, byte offsets, syntax context; non-ASCII `Unknown` carries text and span. |
| Parse | `src/frontend/parser/parser.rs::Parser::parse_program` | Builds `Program { statements }`; syntax errors are accumulated and joined. |
| Load modules | `src/loader/mod.rs::ProjectLoader::load`, `parse_file` | Resolves/imports modules, preloads imported macros, embeds/materializes stdlib, caches parsed AST by path/mtime. |
| Built-in attributes | `src/middle_end/interpreter/attributes.rs::evaluate_program_attributes` | Runs before semantic analysis; resolves attributes, flattens `#[extend]`, lowers inherited methods, clears built-in attrs. |
| Semantic/type analysis | `src/middle_end/semantic/analyzer/mod.rs::SemanticAnalyzer::analyze` | Modules analyzed in dependency order, then main; diagnostics accumulate before return. |
| Macro / comptime | `src/middle_end/interpreter/eval/stmt.rs::{Interpreter::evaluate_ast,try_expand_macro_call}`; `eval/expr/fold.rs` | Runs after semantic analysis; applies macros/user attrs, folding/validation; `backend_ready::sweep_compile_time_nodes` removes compile-only nodes. |
| Interpreter runtime | `src/middle_end/interpreter/vm.rs::ValueInterpreter::run` | Called from `main.rs` only after common compile-time expansion and sweep. |
| C++ | `src/backend/cpp/generator.rs::CodeGenerator::generate` | Native C++20 emission; host compiler/link stage is in `main.rs`. |
| C99 | `src/backend/c/generator.rs::C99Generator::generate_modules` | `main.c` + reachable module units; `monomorphize_program` and default resolution run first. |
| Cranelift JIT | `src/backend/cranelift/mod.rs::{CraneliftBackend::compile_ast,finalize}` | Direct AST-to-JIT path when `--aot` is absent. |
| Cranelift AOT | `src/backend/cranelift/aot.rs::{CraneliftAotBackend::compile_ast,finalize}` | Emits object files; `main.rs` links objects and clib sources. |
| Diagnostics | `src/main.rs::{report_visual_error,report_eval_error,report_semantic_error}`; `interpreter/error.rs` | Renders source spans and expansion call/definition locations where provenance exists. |

Pipeline boundaries:

- `ProjectLoader::load` gathers main/module ASTs and global metadata; it does not itself run semantic analysis.
- Built-in attributes run across loaded ASTs before semantic analysis; user-defined attributes run in the interpreter expansion pass.
- Reachability is collected before comptime folding; C99 performs additional post-expansion reachable-name collection and monomorphization on cloned ASTs.
- `--emit-ast` returns parsed AST JSON; `--emit-expanded` returns AST after macro/comptime expansion and sweep.
- Native compilation/linking happens in `main.rs` after backend generation; Cranelift AOT separately emits objects and links them with `gcc`.

## 4. Stdlib & FFI Map

- Pure Lama declarations/implementations: collections, `std::document`, `std::html`, `std::http`, `std::types`, ranges, strings, TOML wrappers, error types, and parts of formatting/time.
- C-backed modules declare `extern @c` functions and include `src/std/clib/*.h`: `fmt/print`, `io`, `math`, `net`, `sql`, `thread`, `time`, and memory/runtime helpers.
- C helper sources: `fmt.c`, `io.c`, `math.c`, `net.c`, `sql.c`, `thread.c`, `time.c`; SQLite header is vendored at `src/std/clib/sqlite3.h`.
- Core types found in source: `Error`, `IndexError`, `TypeError`, `KeyError`, `Option<T>`, `Result<T,E>`, primitive `str`/`char[]`, `array<T>`, `Token`/`TokenStream`/`TokenKind`, `shared`, `ref<T>`, `mutRef<T>`, `pointer<T>`, `unique<T>`.
- `shared` carries `owners` and `owns_ptr`; pointer wrappers opt into copy/drop behavior through `share` directives. `struct` and `blueprint` AST declarations both carry optional share metadata.
- `std::fmt` calls `@compile::print` / `print_line` for compile-time and interpreter execution; native backends use `@c::fast_print*` functions.
- Runtime interpreter FFI is `src/middle_end/interpreter/ffi.rs::FfiRegistry`: at most six arguments; scalar/string/opaque subsets plus one explicit 3-field struct ABI case. General struct-by-value, callbacks, and variadics are not supported.
- `@sys::exit(int32)` is declared in `std.lc`; C++/C99/interpreter exit handling is covered by contract tests in `tests/integration_test.rs` (not run in this scan).
- `src/std/clib/` has direct C implementations for formatting, I/O, math, networking, SQLite, threads, and time; `std::sql` also uses the vendored SQLite header.
- Comptime surface is declared under `std.lc` (`typeof`, `sizeof`, `print`, `input`, `read/write`, TOML, TokenStream helpers, backend/context flags); implementation is split across `eval/`, `intrinsics.rs`, and `vm.rs`.
- `std::document` defines `Document` tags `html`, `json`, `raw`, `toml`; the sealed `_ffi_scope_` macro records dependencies and constructs document payloads.
- `std::coroutine` currently contains an early synchronous `go` type; it is not evidence of language-level `async`/`await` support.

## 5. Language Feature Matrix (Reality Check)

States used below: **Implemented**, **Partial / Limited**, **Removed / Not Present**.

| Feature | State | Source-grounded note |
| --- | --- | --- |
| `panic` / Panicable | Implemented | `PanicStmt`, `handle panic()`, `typeof(T).panicable()`; suite 15 and panic contract tests. |
| `try` / `catch` / `throw` statements | Removed / Not Present | `fail_104`–`fail_106` explicitly expect rejection; `panic` replaces this syntax. |
| Legacy `handle error` | Removed / Not Present | `fail_107_handle_error_removed.lc`; do not confuse with label-state `error` callbacks. |
| `leave`, label `goto` / `continue` | Implemented | `LabelDecl`, `LeaveStmt`, bounded label state paths; suite 09 and contract tests. |
| `@sys::exit` | Implemented | Prelude declaration and exit/drop contract coverage; no run performed here. |
| `match` | Implemented | `SwitchStmt`/case AST, enum and struct payload bindings; tests 07 and C99 enum tests. |
| `yield` | Partial / Limited | Token/parser/AST and C++ coroutine-state lowering exist; Value VM has no equivalent full coroutine runtime. |
| `async` / `await` | Removed / Not Present | No lexer/parser syntax; `std::coroutine` is an early `go` type and docs mark it paused. |
| `null` | Removed / Not Present | No Lama null literal; C backends use C `NULL` internally. |
| `undefined` | Implemented | Lexer literal and `BaseType::Auto` representation; use is still rejected in invalid operations. |
| `unsafe` block/keyword | Removed / Not Present | No corresponding token/parser construct found. |
| `const` in `impl` | Implemented | Scalar associated constants and `#[dot]` constant access are exercised by `tests/90_assoc_const_and_dot_attributes.lc`; block-form constants remain unverified. |
| Legacy `set` statement | Removed / Not Present | Reassignment uses `=`/compound operators; `set` is still usable as an identifier (`tests/34`). |
| Legacy `method` keyword | Removed / Not Present | Methods are `fn` declarations in `impl`; no `TokenKind::Method`. |
| `machine` declaration | Removed / Not Present | Function-local labels replace it; no machine AST/token. |
| `blueprint` | Implemented | Parser, AST, semantic analyzer, C++/C99 and stdlib use it. |
| `struct` + `share` directive | Implemented | Optional `share_directive` in `StructDecl` and `BlueprintDecl`; opt-in layout only. |
| Token kinds / `TokenStream` | Implemented | Native `TokenKind` carries typed payloads, `Unknown{text,span}`, `TokenTree`, `TokenStream`; comptime API mirrors these. |
| Span / expansion diagnostics | Partial / Limited | File/byte/context spans, macro call/definition provenance, and multi-error syntax/semantic accumulation exist; span coverage is not universal. |
| Macro anchors / TokenStream matching | Implemented | Named-name anchors, `_..._` pattern macros, `#{...}` / raw fences, unknown-token captures, hygiene and bounded matcher. |
| `@compile` | Implemented | Attribute/macro expansion, compile-time evaluation, reflection, backend/context intrinsics; verify each intrinsic’s runtime availability. |
| `@html` / `@css` / `@js` | Partial / Limited | `std::document::_ffi_scope_` handles `html` and document tags; HTML calls `transform_fastreact_html`; no CSS/JS modules/scopes found. |
| `extern @c` / C structs | Partial / Limited | External function declarations and native C helper modules exist; interpreter FFI supports only its explicit ABI subset, not arbitrary struct-by-value/callback/variadic signatures. |
| Cranelift | Partial / Limited | JIT/AOT entry points exist; backend is experimental and does not implement full generic/stdlib surface. |

Additional reality checks:

- `TokenKind` is the compiler lexer representation; `std::types::comptime` exposes a separate user-facing `TokenKind` enum and `Token`/`TokenStream` blueprints.
- `Span` has `FileId`, `lo`/`hi`, and `SyntaxContext`; `ExpansionInfo` stores call/definition spans. Rendering uses the `__FL_EXPANSION__` marker to add macro provenance.
- `@compile::backend()` reports the selected target; `@compile::is_comptime()` indicates compile-time evaluation context. The print/input stdlib routes interpreter calls through compile-time VM services.
- `CompilerFlag::{Debug,Release,Test,Benchmark,Verbose}` exists; `docs/backends.md` says only Debug/Verbose currently report active.
- `Error` is a struct extended by `IndexError`, `TypeError`, `KeyError`, and `labelLimitError`; panic dispatch requires a compatible `handle panic()` result.
- Legacy `throw` is not restored by `Result<T,E>`: the current Result API is explicit `Ok`/`Err` payloads and `.get()`/`.get_err()` methods.
- `extern @c` blocks are represented by `ExternBlockDecl` / `ExternFnDecl`; C struct declarations and ABI lowering remain backend/FFI-subset dependent.
- Cranelift JIT `compile_ast` skips generic/abstract functions; its `finalize` finalizes the module but does not show a `main` entry invocation. Check before describing it as a tested runtime backend.

## 6. Tests & Verification Commands

Commands below are defined by `tests/integration_test.rs`. On 2026-12-28, `lama test`, `lama test -b cpp`, and `lama test -b c99` each passed `231/231`; Examples passed `7/7`. The serialized Cargo integration run passed 16 tests, failed the Cranelift AOT test, and ignored 1; that AOT run reported 121 passed and 74 failed on `Failed to define function input`. The 12 Rust unit tests passed.

| Suite | Exact command | Harness notes |
| --- | --- | --- |
| Filesystem/top-level + fixtures | `cargo test --offline --test integration_test run_all_fs_tests -- --nocapture` | Default backend is C++; `LAMA_BACKEND` overrides; 4 workers; web skipped unless `LAMA_RUN_WEB_TESTS=1`. |
| Examples | `cargo test --offline --test integration_test run_all_examples -- --nocapture` | C++; one worker, longer timeout. |
| C99 parity | `cargo test --offline --test integration_test run_c99_parity_tests -- --nocapture` | C99; 4 workers; same opt-in web skip. |
| Interpreter parity | `cargo test --offline --test integration_test run_interpreter_parity_tests -- --nocapture` | Explicit `--backend interpreter`, one worker, 3-second initial timeout. |
| Cranelift AOT | `cargo test --offline --test integration_test run_cranelift_aot_tests -- --nocapture` | Directory runner selects `--backend cranelift --aot`. |
| Focused C99 | `cargo test --offline --test integration_test run_all_c99_tests -- --nocapture` | Reads `tests/c99/*.lc`; 60-second compile timeout, 90 seconds for std coverage. |
| Project CLI | `cargo test --offline --test integration_test test_project_system_cli -- --nocapture` | Scaffolds/runs temp projects and checks CLI behaviors. |
| Build sanity | `cargo check --offline` | Compile-only validation; does not execute fixture programs. |

Runner caveats: `LAMA_FILTER=<substring>` filters filenames; `LAMA_RUN_SYS_TESTS=1` enables native syscalls; `// INPUT:` feeds stdin; `// EXPECT:` checks runtime output; `// COMPILER_EXPECT:` checks compiler-phase output; `// EXPECT_ERROR:` checks negative diagnostics. Timeout-only failures are deferred and retried serially at `timeout × 3`, clamped to 10–60 seconds; non-timeout failures are not retried.

- Directory suites run fixtures in fixed-size parallel chunks; failures include stdout/stderr and source directives in the log.
- Web (`tests/24_web_and_fastreact.lc`) and native syscall (`tests/23_native_syscalls.lc`) fixtures are opt-in and skipped by default.
- `run_interpreter_parity_tests` explicitly passes `--backend interpreter`; it has one worker to avoid CPU contention.
- `run_all_c99_tests` compares generated C99 runs with C++ where applicable and separately verifies `tests/c99/*.lc` expected failures.
- `run_expanded_golden_tests` is marked `#[ignore]`; macro/comptime expectations are covered by regular EXPECT fixtures instead.
- The 2026-12-28 CLI backend counts above are fresh; historical counts elsewhere in `STATUS.md` are not current.

## 7. Stale Docs / Discrepancies

- Older `docs/internal/STATUS.md` entries describe the interpreter as lacking match/handle dispatch and object destructuring; current `vm.rs` contains these paths. Historical `149`-fixture counts are superseded by the current CLI runs recorded above.
- `docs/internal/STATUS.md` older “Done” entries still describe `throw`, `handle error`, and `machine` behavior; current parser/AST is panic-based, `fail_104`–`fail_107` reject legacy exception forms, and function-local labels replace machine declarations.
- `docs/internal/todo.lc` is an old syntax/design draft using `micro`, legacy `method`/`set`, `try/catch`, and `throw`; do not use it as a feature reference.
- Historical test filenames for removed exception syntax may remain in Git/index history or deleted-file status; use the live filesystem and `git status` before treating search results as current fixtures.