# Compile-time programming

Lama evaluates explicit `@compile` validation blocks and compile-time intrinsics before final backend generation. Compile-time code can inspect compile-time values, reject invalid programs, and emit diagnostics or syntax through the documented facilities.

## Context and backend queries

The selected target and the current evaluation context are separate. `@compile::backend()` always reports the selected target backend, including inside an `@compile` block. `@compile::is_comptime()` is true while compile-time code is being evaluated and false during ordinary runtime code. The behavior is covered across `-b i`, `-b c99`, and `-b cpp` in `tests/30_compiler_flags.lc`.

```fast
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

Other compiler queries include `typeof`, `sizeof`, `cast`, `system`, `runtime`, and compiler-flag inspection. The standard library wraps supported operations as ordinary-looking functions and methods.

## Validation blocks

Use a validation block when a call must be checked using compile-time values:

```fast
fn require_printable<T>(value: T) -> void {
    @compile {
        if (!typeof(value).printable()) {
            @compile::throw new Error("value is not printable");
        }
    }(value);
}
```

The validation block is evaluated during compilation and is not emitted as runtime code. Parameterized validation blocks receive the arguments from their call sites.

## Compiler flags

`CompilerFlag` currently defines `Debug`, `Release`, `Test`, `Benchmark`, and `Verbose`; query them with `@compile::is_active(flag)`. In the current implementation, `Debug` and `Verbose` can report active according to compiler options; `Release`, `Test`, and `Benchmark` currently report false. `std::document` uses `CompilerFlag::Verbose` to gate its dependency-recorded confirmation message.

## Output, errors, and I/O

`@compile::throw` stops compilation with a language-level diagnostic. `@compile::print` and `@compile::print_line` emit compiler-phase output, separate from the program's runtime stdout; `std::fmt` routes printing according to both the compile-time context and selected backend. Compile-time file I/O is supported through explicit compiler services where available and is not restricted to pure evaluation.

Compile-time expressions use values available to the compiler and supported compiler services; runtime-only state is not automatically available as a compile-time fact. Broader mixed compile-time/runtime APIs remain planned.

