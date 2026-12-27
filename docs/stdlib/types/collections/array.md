# std::types::collections::array

Generic `array<T>` methods and handles.

```rust
import std::types::collections::array::*;
import std::fmt::*;

fn main() -> int32 {
    int32 arr[] = [10, 20, 30];
    arr.map(|x: int32| x * 2);
    println(arr);                 // -> [20, 40, 60]
    println(arr.contains(40));    // -> true
    println(arr.index_of(40));    // -> Some(1)
    println(arr.slice(1, 3));     // -> [40, 60]
    return 0;
}
```

## Methods

| Method | Signature | Notes |
| --- | --- | --- |
| `as_str` | `as_str() -> str` | Formats as `[a, b, c]` |
| `is_empty` | `is_empty() -> bool` | |
| `first` | `first() -> Option<T>` | `None` when empty |
| `last` | `last() -> Option<T>` | `None` when empty |
| `contains` | `contains(val: T) -> bool` | Uses `==` |
| `index_of` | `index_of(val: T) -> Option<usize>` | First match |
| `last_index_of` | `last_index_of(val: T) -> Option<usize>` | Last match |
| `count` | `count(val: T) -> usize` | |
| `replace` | `replace(old: T, replacement: T) -> void` | Replaces every match in place |
| `replace_first` | `replace_first(old: T, replacement: T) -> bool` | Returns `false` when no match |
| `sort` | `sort(compare: lambda<(T, T) -> int32>) -> void` | In-place bubble sort; swaps while `compare(a, b) > 0` |
| `reverse` | `reverse() -> void` | In place |
| `map` | `map(transform: lambda<(T) -> T>) -> void` | In place; assigns each result back |
| `map_indexed` | `map_indexed(transform: lambda<(T, usize) -> void>) -> void` | Calls `transform(value, index)` without assigning |
| `chain` | `chain(other: T[]) -> T[]` | New array with both parts |
| `slice` | `slice(start: usize, end: usize) -> T[]` | `end` excluded; panics with `Error` when out of range or `start > end` |

## Handles

| Handle | Signature | Notes |
| --- | --- | --- |
| `iter` | `iter() -> iterator<T>` | Feeds `for x in arr` |
| `index_access` | `index_access(idx: int32) -> T` | Throws `Error("Index out of bounds")` outside `0 <= idx < len` |
| `partial_equal` | `partial_equal(other: array<T>) -> bool` | Element-wise `==` |
| `not_equal` | `not_equal(other: array<T>) -> bool` | |
| `add` | `add(other: array<T>) -> array<T>`, `add(item: T) -> array<T>` | `+` concatenation and append |
| `cast<Target>` | `cast<Target>() -> Target[]` | Element-wise cast; source elements must be castable to `Target` |
| `default` | `default() -> T[]` | Array of the same length filled with `()` |
| `display` | `display() -> str` | Returns `as_str()` |

## Related

- [array_string](array_string.md) — helpers on `array<char>` and `array<uchar>`.
- [Collections](../../../language/collections.md) — array literals and spread.
