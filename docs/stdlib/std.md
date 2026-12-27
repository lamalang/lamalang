# std

Auto-loaded prelude. Every program gets these names without an import. `std` re-exports `std::types` and `std::error`, and exposes `Option`, `Result`, `Backend`, and `System`.

```rust
import std::fmt::*;

fn main() -> int32 {
    int32 x = cast<int64>(5);      // compile-time cast to int64
    int32 r = rand<int32>(1, 10);  // random value in [1, 9]
    type t = typeof(x);            // type value
    uint32 size = sizeof(x);       // 4
    int32 copy = deepCopy(x);      // copy via the type's copy handle

    println(t.as_str(), " ", size, " ", r, " ", copy);
    // -> int32 4 <random> 5
    @sys::exit(0);
}
```

## API

| Item | Signature / behavior |
| --- | --- |
| `CompilerFlag` | Enum: `Debug`, `Release`, `Test`, `Benchmark`, `Verbose` |
| `Backend` | Enum: `Cpp`, `Cranelift`, `C99`, `Interpreter` |
| `System` | Enum: `Linux`, `Windows`, `MacOS` |
| `cast` | `cast<Target, Source>(val: Source) -> Target` — primitive casts only |
| `typeof` | `typeof<T>(val: T) -> type` |
| `sizeof` | `sizeof<T>(val: T) -> uint32` |
| `rand<T>()` | Random value in the default range (`[0, 100]` for integers, `[0.0, 1.0)` for floats) |
| `rand<T>(max: T)` | Random value from `0` to `max` |
| `rand<T>(min: T, max: T)` | Random value between `min` and `max` |
| `rand<T>(min: T, max: T, step: T)` | Random value from `min` to `max` in `step` increments |
| `rand_range<T>(size: int32) -> T[]` | Array of `size` random values |
| `deepCopy<T>(val: T) -> T` | Copy that calls the value's `copy` handle |
| `todo` | Macro: `todo("msg")` or `todo "msg"` panics with `Error("TODO: " + msg)` |
| `@sys::exit(code: int32)` | Exit the process with `code` |

`rand` accepts numeric types. For integer types the bounds are inclusive; for floating types the range is half-open. If `min > max`, the bounds are swapped. `step` must be greater than zero.

`@compile::` services (`backend()`, `is_comptime()`, `is_active(flag)`, `system()`, `runtime()`, `monotonic_ns()`, `sleep_ms(ms)`, `time()`, `typeof`, `sizeof`, `rand`, `cast`, `print`, `input`, `open`, `write`, `toml`, `transform_fastreact_html`, `insert_dependency`) are listed in [Compile-Time Execution](../language/compile-time.md).

## Related

- [std::types](types.md) — `Option`, `Result`, `Backend`, `System`, arrays, pointers, compile-time tokens.
- [std::error](error.md) — `Error` and subclasses.
