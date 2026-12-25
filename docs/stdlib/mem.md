# std::mem

Raw memory allocation and release over the C runtime (`fast_alloc` and `fast_free` from `clib/io.h`).

```rust
import std::mem::*;
import std::fmt::*;

fn main() -> int32 {
    auto ptr = alloc(64 as usize);
    free(ptr);
    println("allocated and freed"); // -> allocated and freed
    return 0;
}
```

## API

| Function | Signature | Notes |
| --- | --- | --- |
| `alloc` | `alloc(s: usize) -> auto` | Allocates `s` bytes |
| `free` | `free(ptr: auto) -> void` | Releases a pointer returned by `alloc` |

`alloc` and `free` wrap `@c::fast_alloc` and `@c::fast_free`. Free every allocation exactly once; these functions do not track ownership.

## Related

- [Memory and Ownership](../language/memory.md)
- [std::io](io.md) — file descriptor helpers.
