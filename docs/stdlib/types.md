# std::types

Core types and aliases. The directory entry re-exports six submodules, so `import std::types::*;` exposes all of them. The [std prelude](std.md) already re-exports this module.

```rust
import std::types::*;
import std::fmt::*;

fn main() -> int32 {
    Option<int32> maybe = Some(42);
    Result<int32> res = Ok(10);
    println(maybe.get_or(0), " ", res.get_or(0)); // -> 42 10
    return 0;
}
```

## Submodules

| Submodule | Import | Contents |
| --- | --- | --- |
| [primitives](types/primitives.md) | `std::types::primitives::*` | `Backend`, `System`, `shared` |
| [option](types/option.md) | `std::types::option::*` | `Option<T>` |
| [result](types/result.md) | `std::types::result::*` | `Result<T, E = char[]>` |
| [error](types/error.md) | `std::types::*` | Re-export of `std::error` |
| [comptime](types/comptime.md) | `std::types::comptime::*` | Compile-time tokens and streams |
| [collections](types/collections.md) | `std::types::collections::*` | Arrays, string arrays, `char` methods, iterators, smart pointers |
