# Compiler and command-line interface

## Invocation

The compiler executable is `lama` (Rust package `lama_lang`). It can
run a project command or compile a source file directly:

```text
lama run
lama run src/main.lc
lama build
lama src/main.lc
```

Common commands:

| Command | Purpose |
| --- | --- |
| `lama new NAME` | Create a project with a `Lama.toml` manifest |
| `lama init` | Initialize a manifest in the current directory |
| `lama run` | Compile and execute the project entry point |
| `lama build` | Compile without executing |
| `lama clean` | Remove generated build artifacts |
| `lama lib list` | Show configured native library paths |
| `lama lib add PATH` | Add a global native library search path |
| `lama pkg add NAME` | Add a package dependency |
| `lama pkg install` | Resolve and install package dependencies |

Use `lama --help` for the complete option list. `.lc` is the primary source
extension; external projects may still load `.fast` and `.fs` files with a
deprecation warning. `Fast.toml` remains a legacy manifest fallback when
`Lama.toml` is absent.

## Compiler options

Important options include:

```text
-b, --backend cpp|c99|cranelift|interpreter
-I, --include DIRECTORY
-o, --output PATH
--emit-ast [FILE], --ast
--emit-expanded [FILE]
--emit-cpp, --cpp-only           (C++ backend)
--emit-ir, --print-ir
--aot                            (Cranelift backend)
--target TARGET
--debug, --verbose
--debug-error, --debug-errors
--timings
--clean
-v, --v, --version
```

`-b i` is an accepted shorthand for the `interpreter` backend. Unsupported options are rejected, and backend-specific options are checked against the selected backend. The version options print `lama <version>` and exit successfully.

## Compilation pipeline

Conceptually, compilation proceeds through these stages:

1. Source loading and module resolution.
2. Lexing into Lama tokens.
3. Parsing into the Lama AST.
4. Declaration and macro registration.
5. Compile-time evaluation and AST expansion where requested.
6. Semantic analysis and type checking.
7. Reachability and generated-code preparation.
8. Backend code generation and native linking.

Compile-time expansion happens before final backend generation. A macro or
compile-time expression must therefore produce a valid result for the later
semantic and backend stages.

## Diagnostics

Compiler diagnostics identify the category of failure and, when available, the
source location. Typical categories are syntax errors, semantic/type errors,
compile-time errors, native compilation errors, and linker errors.

`--debug` enables compiler tracing. `--debug-errors` asks the analyzer to
collect more semantic errors before stopping. `--verbose` enables verbose
compiler output.

