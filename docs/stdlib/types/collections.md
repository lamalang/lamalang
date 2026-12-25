# std::types::collections

Directory entry for the core collection and pointer implementations. It re-exports five submodules, so `import std::types::collections::*;` exposes all of them.

```rust
import std::types::collections::*;
import std::fmt::*;

fn main() -> int32 {
    int32 arr[] = [3, 1, 2];
    arr.reverse();
    println(arr); // -> [2, 1, 3]
    return 0;
}
```

## Submodules

| Submodule | Import | Contents |
| --- | --- | --- |
| [array](collections/array.md) | `std::types::collections::array::*` | `impl array<T>` methods and handles |
| [array_string](collections/array_string.md) | `std::types::collections::array_string::*` | `array<char>`, `array<uchar>`, `array<char[]>`, `array<uchar[]>` helpers |
| [char_impl](collections/char_impl.md) | `std::types::collections::char_impl::*` | `impl char` methods and handles |
| [iterator](collections/iterator.md) | `std::types::collections::iterator::*` | `iterator<T>` blueprint |
| [pointers](collections/pointers.md) | `std::types::collections::pointers::*` | `pointer<T>`, `ref<...T>`, `mutRef<...T>`, `unique<T>` |

## Related

- [Strings](../../language/strings.md) — string literals, interpolation, escapes.
- [Collections](../../language/collections.md) — array syntax and spread.
- [Memory and Ownership](../../language/memory.md) — smart pointers and cleanup.
