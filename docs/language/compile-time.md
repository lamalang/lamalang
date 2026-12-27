# Compile-Time Execution

Lama evaluates explicit `@compile` blocks and compile-time intrinsics before final backend generation. Compile-time code can inspect compile-time values, reject invalid programs, and emit diagnostics or syntax.

## Context and backend queries

The selected target backend and the current evaluation context are separate:

- `@compile::backend()` reports the selected target backend, including inside an `@compile` block. It compares against `Backend::Cpp`, `Backend::C99`, `Backend::Interpreter`, and `Backend::Cranelift`.
- `@compile::is_comptime()` is `true` while compile-time code is evaluated and `false` in ordinary runtime code.

```rust
import std::error::*;

fn main() -> int32 {
    @compile {
        if (!@compile::is_comptime()) {
            @compile::panic new Error("expected compile-time evaluation");
        }
        if (@compile::backend() == Backend::Cpp) {
            @compile::print_line("expanding for C++");
        }
    }
    if (@compile::is_comptime()) {
        return 1;
    }
    return 0;
}
```

Other compiler queries include `typeof`, `sizeof`, `cast`, `system`, `runtime`, `monotonic_ns`, and compiler-flag inspection. `std::fmt` routes printing according to the compile-time context and selected backend.

## Validation blocks

A validation block checks calls using compile-time values:

```rust
fn validate_range(start: int32, end: int32) -> int32 {
    @compile {
        if (start >= end) {
            @compile::panic new Error("invalid range");
        }
    }(start, end);
    return start + end;
}
```

The block is evaluated during compilation and is not emitted as runtime code. Parameters referenced inside the block receive arguments from the call site. Validation blocks also work with generic parameters:

```rust
fn require_printable<T>(value: T) -> void {
    @compile {
        if (!typeof(value).printable()) {
            @compile::panic new Error("value is not printable");
        }
    }(value);
}
```

`@compile::panic expr;` (and `panic expr;` inside `@compile`) stops compilation immediately with a diagnostic at the call-site file, line, and column. `std::error` also exposes the `$panic` macro, which expands to the same compile-time panic. A runtime `panic` stops the program, prints `[Lama Runtime Panic] <message> (at <file>:<line>:<col>)`, runs `drop` cleanup, and exits with the resolved code. `@compile::print` and `@compile::print_line` emit compiler-phase output, separate from runtime stdout.

## Compile-time functions and declarations

Declare reusable compile-time functions in a `@compile :: { ... }` namespace:

```rust
@compile :: {
    fn check_score(score: int32) -> int32 {
        if (score >= 90) {
            return 1;
        } else if (score >= 75) {
            return 2;
        } else if (score >= 50) {
            return 3;
        } else {
            return 4;
        }
    }
}

int32 grade = @compile::check_score(95);
```

Compile-time functions can also be called from other compile-time blocks and macros:

```rust
macro test_micro_in_compile = () -> {
    @compile::print_line("test_micro_in_compile");
};
```

## Compiler flags

`CompilerFlag` defines `Debug`, `Release`, `Test`, `Benchmark`, and `Verbose`. Query them with `@compile::is_active(flag)`.

- `Debug` and `Verbose` report active according to compiler options.
- `Release`, `Test`, and `Benchmark` currently always report `false`.

`_ffi_scope_` and the document dependency record use `CompilerFlag::Verbose` to gate confirmation output. Enable `Verbose` with the `--verbose` CLI flag.

## `@dependency`

`@dependency #{ ... }` records a dependency block at compile time. It emits no runtime value; its confirmation output is gated by `CompilerFlag::Verbose`:

```rust
@dependency #{
[dependency]
sqlite3 = "3.36.0"
}
```

## Token streams

`#{ ... }` and `##{ ... }##` produce compile-time `TokenStream` or token values. `std::types::comptime` defines `Token`, `TokenStream`, `TokenKind`, and `MemberType` with helpers such as `kind_name()`, `as_str()`, `is_ident()`, `concat()`, and `nth()`. See [Standard Library](../stdlib.md).

## Limits

Compile-time expressions use values available to the compiler and supported compiler services; runtime-only state is not automatically available as a compile-time fact. Broader mixed compile-time/runtime APIs remain planned.

## Related pages

- [Macros](macros.md) — syntax templates and `@compile` inside macros.
- [Objects and Blueprints](objects.md) — `typeof` reflection helpers.
- [Errors](errors.md) — panics and compile-time panics.
- [Backends & Known Limitations](../backends.md) — flag and backend gaps.
