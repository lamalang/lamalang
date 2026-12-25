# std::types::error

Re-exports `std::error` under `std::types`. The module file contains only a public import, so no new names are defined here.

```rust
import std::types::*;
import std::fmt::*;

fn main() -> int32 {
    Error e = new Error("via types");
    println(e.message); // -> via types
    return 0;
}
```

Import `std::types::*` (or the [std prelude](../std.md)) to get `Error` and its subclasses this way. The types themselves are documented in [std::error](../error.md).
