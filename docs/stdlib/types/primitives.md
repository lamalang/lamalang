# std::types::primitives

Primitive enums and the shared ownership counter used by smart pointers.

```rust
import std::types::primitives::*;
import std::fmt::*;

blueprint Tracked -> {
    int32* ptr = undefined;
    shared* counter = undefined;
    share counter if (this.ptr == other.ptr);
}

fn main() -> int32 {
    Tracked t;
    int32 value = 5;
    t.ptr = &value;
    println(*t.ptr); // -> 5
    return 0;
}
```

## API

| Item | Definition |
| --- | --- |
| `Backend` | Enum: `Cpp`, `Cranelift`, `C99`, `Interpreter` |
| `System` | Enum: `Linux`, `Windows`, `MacOS` |
| `shared` | Blueprint: `int32 owners = 0`, `bool owns_ptr = false`; handle `share() -> void` increments `owners` |

`pointer<T>`, `mutRef<...T>`, and `unique<T>` hold a `shared* counter` to track owners. The `share` handle is not a normal method: a blueprint binds it with a `share counter if (this.ptr == other.ptr);` clause, and the compiler calls it when two wrappers reference the same address.

## Related

- [Smart pointers](collections/pointers.md)
- [Compile-Time Execution](../../language/compile-time.md) — `@compile::backend()` and `@compile::system()`.
