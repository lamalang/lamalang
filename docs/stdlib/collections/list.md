# std::collections::list

`list<T>` is a singly linked list, `node<T>` is its node type, and `list_iter<T>` is its iterator.

```rust
import std::collections::*;
import std::fmt::*;

fn main() -> int32 {
    list<int32> li -> [1, 2, 3];
    li.push(4);
    println(li);        // -> [4, 3, 2, 1]
    println(li.size()); // -> 4

    match (li.pop()) -> {
        Some(val) => { println("popped: ", val); } // -> popped: 4
        None => { println("popped: none"); }
    }
    return 0;
}
```

## `list<T>`

Private fields: `head: Option<mutRef<node<T>>>`, `current: Option<mutRef<node<T>>>`, `length: usize`.

Constructors: `list<T>()` (empty) and `list<T>(arr: T[])`. The `arrow`/`arrow_assign` handles also fill a list from an array, so `list<int32> li -> [1, 2, 3];` works.

| Method | Signature | Notes |
| --- | --- | --- |
| `set_head` | `set_head(node_ptr: Option<mutRef<node<T>>>) -> void` | Replaces the head and increments `length` |
| `get_head` | `get_head() -> Option<mutRef<node<T>>>` | |
| `push` | `push(item: T) -> void` | Adds at the head; `length` increments |
| `pop` | `pop() -> Option<T>` | Removes and returns the head; `None` when empty |
| `extend_from_array` | `extend_from_array(arr: T[]) -> void` | Pushes each element in order |
| `sort` | `sort(compare: lambda<(T, T) -> int32>) -> void` | Bubble sort on node values; swaps while `compare(a, b) > 0` |
| `contains` | `contains(item: T) -> bool` | Linear search |
| `remove_first` | `remove_first(item: T) -> bool` | Removes the first matching node |
| `size` | `size() -> usize` | |
| `as_array` | `as_array() -> T[]` | Pops all elements into a new array; consumes the list |
| `as_str` | `as_str() -> str` | Head-to-tail `[a, b, c]` text |

Handles:

| Handle | Signature | Notes |
| --- | --- | --- |
| `index_access` | `index_access(index: usize) -> Option<mutRef<T>>` | Walks from the head; `None` when out of range |
| `arrow` | `arrow(arr: T[]) -> void` | Calls `extend_from_array` |
| `arrow_assign` | `arrow_assign(arr: T[]) -> void` | Calls `extend_from_array` |
| `iter` | `iter() -> list_iter<T>` | |
| `drop` | `drop() -> void` | Deletes head and current links |
| `display` | `display() -> char[]` | Returns `as_str()` |

## `node<T>`

Private fields: `value: T`, `next: Option<mutRef<node<T>>>`. Constructor: `node<T>(v: T)`.

| Method | Signature |
| --- | --- |
| `get_value` | `get_value() -> T` |
| `set_value` | `set_value(v: T) -> void` |
| `get_next` | `get_next() -> Option<mutRef<node<T>>>` |
| `set_next` | `set_next(n: Option<mutRef<node<T>>>) -> void` |
| `value_mut` | `value_mut() -> mutRef<T>` |
| `as_str` | `as_str() -> str` |

Handles: `drop() -> void`, `display() -> char[]`.

## `list_iter<T>`

Blueprint with field `current: Option<mutRef<node<T>>> = None`.

| Handle | Signature |
| --- | --- |
| `is_done_iter` | `is_done_iter() -> bool` |
| `next` | `next() -> T` — panics with `Error("Cannot advance an exhausted list iterator")` when done |

## Related

- [std::collections](../collections.md)
- [map](map.md) — `HashMap` uses `list<KeyValuePair<K, V>>` internally.
- [set](set.md) — `HashSet` uses `list<T>` internally.
