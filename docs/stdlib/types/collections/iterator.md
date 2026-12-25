# std::types::collections::iterator

`iterator<T>` is the blueprint used by `for x in collection` loops. Arrays build one through their `iter()` handle, called with the handle access operator `-.`; `list<T>` returns its own `list_iter<T>`.

```rust
import std::types::collections::*;
import std::fmt::*;

fn main() -> int32 {
    int32 arr[] = [10, 20];
    iterator<int32> it = arr-.iter();
    while (!it-.is_done_iter()) {
        println(it-.next()); // -> 10, then 20
    }
    return 0;
}
```

## Blueprint

```rust
public blueprint iterator<T> -> {
    T* ptr = undefined;
    usize total = 0;
    usize idx = 0;
}
```

## Handles

| Handle | Signature | Behavior |
| --- | --- | --- |
| `is_done_iter` | `is_done_iter() -> bool` | `true` when `idx >= total` |
| `next` | `next() -> T` | Returns `ptr[idx]`, then increments `idx` |

## Related

- [array](array.md) — `iter()` handle.
- [std::collections::list](../../collections/list.md) — `list_iter<T>`.
