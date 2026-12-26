# Lama

Lama is an evolving, statically typed native programming language built around compile-time validation and expansion, explicit types, native interoperability, and practical systems development. Its goal is to make fast code easier to write by moving suitable checks, syntactic expansion, and backend code generation into the compiler; actual runtime performance depends on the program and target.

The repository contains the compiler, standard library, project tooling, and language documentation. Lama is actively evolving; some language and backend areas remain experimental or planned.

## Download and install

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/lamalang/lamalang/master/installer/scripts/install.ps1 | iex
```

Linux and macOS:

```sh
curl -fsSL https://raw.githubusercontent.com/lamalang/lamalang/master/installer/scripts/install.sh | sh
```

The [Lama releases page](https://github.com/lamalang/lamalang/releases/latest) has these assets for each release (all names start with `lama-<version>-`):

| OS | Architecture | Assets |
| --- | --- | --- |
| Windows | x64 | `-windows-x64-setup.exe`, `-windows-x64.zip`, `-windows-x64-portable.zip` |
| Windows | x86 (32-bit) | `-windows-x86-setup.exe`, `-windows-x86.zip` |
| Windows | arm64 | `-windows-arm64.zip` |
| Linux | x64 | `-linux-x64.tar.gz`, `.deb`, `.rpm` |
| Linux | arm64 | `-linux-arm64.tar.gz`, `.deb`, `.rpm` |
| Linux | x86 (32-bit) | `-linux-x86.tar.gz` |
| macOS (CI-built) | arm64, x64 | `-macos-arm64.tar.gz`, `-macos-x64.tar.gz` |

`SHA256SUMS.txt` lists the checksum of every asset. Existing installations can update with `lama update`.

The standard library is embedded in `lama(.exe)`, so a lone executable runs interpreter programs from a USB drive with no `std/` folder. The Windows x64 portable archive adds a `tcc/` sidecar for C99 compiles (C99 only; not used for C++).

To build the compiler from source:

```text
git clone https://github.com/lamalang/lamalang.git
cd lamalang
cargo build --release
```

## About

Lama combines:

- statically checked primitive, generic, object, enum, and collection types
- explicit pointers, references, mutable references, and cleanup capabilities
- functions, methods, overloads, generics, lambdas, and variadic calls
- structured control flow, pattern matching, and state machines
- syntax-matched macros with explicit AST injection, `$`-local hygiene, and expansion diagnostics
- compile-time reflection, validation, and backend-aware expansion through `@compile`
- C99, C++20, Cranelift, and interpreter backends (supported language surface varies by backend)
- C-compatible foreign functions and native library linking
- standard-library support for I/O, networking, documents, web applications, time, threads, and SQLite

## Get started

### Requirements

Release installers are available for Windows (x64, x86, arm64), Linux (x64, arm64, x86), and macOS (arm64, x64; built by CI). Building the compiler from source requires Rust; building a Lama program for a native backend also requires the corresponding native toolchain.

### Build a project

After installing the compiler, place its executable on `PATH` as `lama`, or invoke it directly.

### Create and run a project

```text
lama new hello -y
cd hello
lama run
```

A project normally contains:

```text
hello/
├── Lama.toml
└── src/
    └── main.lc
```

### Minimal program

```rust
import std::fmt::*;

fn main() -> int32 {
    println("Hello, Lama!");
    return 0;
}
```

## Language tour

### Functions and inference

```rust
fn identity<T>(value: T) -> T {
    return value;
}

name := "Lama";
int32 answer = identity(42);
```

### Objects and implementations

```rust
struct Point {
    int32 x;
    int32 y;
}

impl Point -> {
    fn label() -> str {
        return "(" + this.x + ", " + this.y + ")";
    }
}
```

### Enums and matching

```rust
enum Status {
    Pending,
    Active(int32),
    Done(str),
}

fn describe(status: Status) -> void {
    match (status) -> {
        Pending => println("waiting");
        Active(id) => println("active: ", id);
        Done(message) => println(message);
        _ => println("unknown");
    }
}
```

### Compile-time programming

```rust
fn require_printable<T>(value: T) -> void {
    @compile {
        if (!typeof(value).printable()) {
            @compile::throw new Error("value is not printable");
        }
    }(value);
}
```

The selected backend and compile-time execution context are separate queries. This pattern follows `tests/30_compiler_flags.lc`:

```rust
import std::document::*;

fn main() -> int32 {
    @compile {
        if (!@compile::is_comptime()) {
            @compile::throw new Error("expected compile-time evaluation");
        }
        if (@compile::backend() == Backend::Cpp) {
            @compile::print_line("expanding for C++");
        }
    }
    return 0;
}
```

### Pattern macros

Macros can match syntax and inject code at the call site. This value-returning form follows the tested `double_val` macro in `tests/03_functions_and_overloading.lc`:

```rust
macro double_val(value: int32) -> int32 {
    return in {
        value * 2
    }
}

fn main() -> int32 {
    int32 answer = double_val(21);
    return answer;
}
```

Macro matching is syntactic today. Same-shape captures with different type annotations do not yet receive type-directed dispatch; see [macro limitations](docs/language/macros.md#same-shape-typed-overloads).

Foreign tokens can also be matched explicitly. The named macro form keeps its name as an anchor, as exercised by `tests/29_macro_unknown_and_inplace.lc`:

```rust
import std::fmt::*;

macro foreign_pi &&[π] -> {
    return in {
        println("foreign expression token matched");
    }
};

fn main() -> int32 {
    foreign_pi π;
    return 0;
}
```

### Native interoperability

```rust
extern @c "raylib.h" :: {
    fn InitWindow(width: int32, height: int32, title: str);
}
```

## Project workflow

```text
lama new NAME       Create a project
lama init           Initialize Lama.toml
lama run            Compile and run
lama build          Compile without running
lama clean          Remove build artifacts
lama --help         Show compiler and CLI options
lama --version      Print the compiler version
```

Source files can select a target explicitly, for example `lama run src/main.lc -b c99`, `-b cpp`, or `-b i` (`interpreter`). The full backend and option list is in the [compiler reference](docs/compiler.md).

Project configuration lives in `Lama.toml`. It defines package metadata, the entry point, backend selection, dependencies, scripts, and native link flags. Existing external projects may continue using  `fast.toml` and `.fast`/`.fs` source paths; the CLI loads these legacy names with a deprecation warning.

## Installers

The Windows setup wizard, release packaging scripts, branding assets, package manager manifest templates, and release build instructions are in [installer/README.md](installer/README.md).

## Documentation

The complete, feature-by-feature language and compiler documentation is available in the [Lama documentation index](docs/index.md).

The documentation is organized into independent pages for:

- [Syntax and declarations](docs/language/syntax.md)
- [Declarations and scopes](docs/language/declarations.md)
- [Types and values](docs/language/types.md)
- [Functions and lambdas](docs/language/functions.md)
- [Control flow and loops](docs/language/control-flow.md)
- [Collections and strings](docs/language/collections.md)
- [Objects and data types](docs/language/objects.md)
- [Enums and pattern matching](docs/language/enums.md)
- [Operators and handles](docs/language/operators.md)
- [Errors and results](docs/language/errors.md)
- [Modules and visibility](docs/language/modules.md)
- [Foreign functions and native libraries](docs/language/ffi.md)
- [State machines](docs/language/state-machines.md)
- [Macros](docs/language/macros.md)
- [Compile-time programming](docs/language/compile-time.md)
- [Memory and cleanup](docs/language/memory.md)
- [Web and document primitives](docs/stdlib/document.md)
- [Projects and Lama.toml](docs/projects.md)
- [Compiler CLI](docs/compiler.md)
- [Standard library](docs/stdlib.md)

For the short overview, see [language-guide.md](docs/language-guide.md). Publicly planned work is separated from implemented behavior in the [roadmap](docs/roadmap.md).

## Backend direction

Lama currently provides C99, C++20, Cranelift, and interpreter backends. Feature coverage differs across backends; consult the compiler reference for current command-line options and the roadmap for planned work.

## Why This Design Stands Out — Engineering Notes

The most distinctive implemented combination is compile-time validation and AST construction alongside explicit pattern-macro matching, hygiene support, and multiple code-generation targets. The implementation is concrete rather than purely declarative: macro expansion carries source provenance into diagnostics, and the interpreter evaluates compile-time blocks before backend generation.

There are meaningful trade-offs. Macro overload selection is still syntactic, so type-directed dispatch for same-shape typed captures is deferred; the standalone interpreter does not yet support the complete language surface; and general cross-module definition-site resolution for free identifiers is still future work. The current benchmark helper also measures a few paired workloads on Windows rather than establishing cross-platform performance claims.

## Planned / deferred

- Redesign macro import/export and controlled core-syntax overloading (public macro imports exist today; the redesign is not implemented).
- Add Pass-2 type-directed macro dispatch for same-shape typed captures.
- Explore lightweight `requires` and bounds-check-elision contracts inspired by verification-first languages.
- Improve memory management, borrow checking, and diagnostic coverage.
- Build a cross-platform benchmark harness with repeatable median measurements.
- Expand standalone interpreter support to the full language surface.

## License

Lama is distributed under the license declared by the project.
