# std::collections::set

`HashSet<T>` stores unique values in insertion order.

```rust
import std::collections::*;
import std::fmt::*;

fn main() -> int32 {
    HashSet<int32> s -> [1, 2, 3];
    s.add(2);                   // already present, ignored
    println(s.size());          // -> 3
    println(s.contains(3));     // -> true
    println(s[0]);              // -> 1
    s.remove(2);
    println(s.contains(2));     // -> false
    println(s.as_array());      // -> [1, 3]
    return 0;
}
```

## `HashSet<T>`

Private field: `items: list<T>`. Constructors: `HashSet<T>()` (empty) and `HashSet<T>(arr: T[])` (adds each element). The `arrow` and `arrow_assign` handles also fill a set from an array, so `HashSet<int32> s -> [1, 2, 3];` works.

| Member | Signature | Notes |
| --- | --- | --- |
| `add` | `add(item: T) -> void` | Ignores an item that already exists |
| `remove` | `remove(item: T) -> void` | Removes the first matching item |
| `contains` | `contains(item: T) -> bool` | Linear search over `list<T>` |
| `size` | `size() -> usize` | |
| `as_array` | `as_array() -> T[]` | Pops all items into a new array; consumes the set |
| `drop` | `drop() -> void` | Deletes the internal list |
| `index_access` | `index_access(index: usize) -> T` | Indexes the internal list |
| `arrow` | `arrow(arr: T[]) -> void` | Calls `add` for each element |
| `arrow_assign` | `arrow_assign(arr: T[]) -> void` | Calls `add` for each element |
| `display` | `display() -> char[]` | Formats like the internal list |

## Related

- [std::collections](../collections.md)
- [list](list.md)
