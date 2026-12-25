# std::string

`string` is a mutable heap-allocated string with a growable `char[]` buffer. This page is the API reference; for string literals, interpolation, escapes, and `char[]` helpers, see [Strings](../language/strings.md).

```rust
import std::string::*;
import std::fmt::*;

fn main() -> int32 {
    string s = new string("hello");
    s.push('!');
    println(s.len()); // -> 6
    println(s.cap()); // -> 12 (capacity doubled from 6 during push)
    println(s[0]);    // -> h
    return 0;
}
```

## `string`

Private fields: `buffer: char[] = []`, `length: int32 = 0`, `capacity: int32 = 8`.

Constructors: `string()` (empty buffer with capacity 8) and `string(s: str)` (copies `s` into a buffer of `s.len + 1` characters with a trailing NUL).

| Method | Signature | Notes |
| --- | --- | --- |
| `get_buffer` | `get_buffer() -> char[]` | Returns the internal buffer |
| `size` | `size() -> int32` | Same as `len()` |
| `len` | `len() -> int32` | Current character count |
| `cap` | `cap() -> int32` | Current buffer capacity |
| `as_str` | `as_str() -> str` | Returns the buffer |
| `is_empty` | `is_empty() -> bool` | `true` when `length == 0` |
| `push` | `push(c: char) -> void` | Appends one character; doubles capacity (minimum 8) when full and keeps a trailing NUL |

## Handles

| Handle | Signature | Notes |
| --- | --- | --- |
| `display` | `display() -> str` | Returns `as_str()` |
| `drop` | `drop() -> void` | Deletes the buffer |
| `arrow` | `arrow(arr: char[]) -> void` | Replaces the buffer, `length = arr.len`, `capacity = arr.len` |
| `arrow_assign` | `arrow_assign(arr: char[]) -> void` | Same as `arrow` |
| `index_access` | `index_access(index: int32) -> char` | Returns `buffer[index]` |

## Related

- [Strings](../language/strings.md) — language-level string syntax.
- [array_string](types/collections/array_string.md) — `trim`, `split`, `join`, `to_upper`, and other `char[]` helpers.
