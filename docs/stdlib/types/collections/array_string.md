# std::types::collections::array_string

Helpers for `array<char>`, `array<uchar>`, `array<char[]>`, and `array<uchar[]>`. For language-level string syntax, see [Strings](../../../language/strings.md).

```rust
import std::types::collections::array_string::*;
import std::fmt::*;

fn main() -> int32 {
    char line[] = "  lama,lang  ".trim();
    array<char[]> parts = line.split(',');
    println(parts[0], " | ", parts[1]); // -> lama | lang

    char joined[] = parts.join('-');
    println(joined);                     // -> lama-lang
    println("abc".to_upper());           // -> ABC
    return 0;
}
```

## `array<char>`

| Member | Signature |
| --- | --- |
| `to_upper` | `to_upper() -> char[]` |
| `to_lower` | `to_lower() -> char[]` |
| `is_empty` | `is_empty() -> bool` |
| `first` | `first() -> Option<char>` |
| `last` | `last() -> Option<char>` |
| `trim` | `trim() -> char[]` — removes leading and trailing `is_whitespace()` characters |
| `trim_start` | `trim_start() -> char[]` |
| `trim_end` | `trim_end() -> char[]` |
| `trim_chars` | `trim_chars(chars: char[]) -> char[]` — removes any character present in `chars` from both ends |
| `split` | `split(delimiter: char) -> char[][]` |
| `to_hex` | `to_hex() -> str` — two lowercase hex digits per character |
| `to_bin` | `to_bin() -> str` — eight binary digits per character |
| `as_str` | `as_str() -> str` — returns the same array |

Handles: `default() -> char[]` (returns `['\0']`), `add(other: char[]) -> char[]`, `add(other: char) -> char[]`, `add(other: uchar[]) -> uchar[]`, `add(other: uchar) -> uchar[]`, and `add<Other>(other: Other) -> char[]` (uses `other.as_str()`).

## `array<uchar>`

| Member | Signature |
| --- | --- |
| `is_empty` | `is_empty() -> bool` |
| `trim` | `trim() -> uchar[]` |
| `trim_start` | `trim_start() -> uchar[]` |
| `trim_end` | `trim_end() -> uchar[]` |
| `trim_chars` | `trim_chars(chars: uchar[]) -> uchar[]` |
| `split` | `split(delimiter: uchar) -> uchar[][]` |

Handles: `add(other: uchar[]) -> uchar[]`, `add(other: uchar) -> uchar[]`, `add(other: char[]) -> uchar[]`, `add(other: char) -> uchar[]`.

## `array<char[]>` and `array<uchar[]>`

| Type | Method |
| --- | --- |
| `array<char[]>` | `join(separator: char) -> char[]` |
| `array<uchar[]>` | `join(separator: uchar) -> uchar[]` |

`join` inserts `separator` between each element and returns one flat array.

## Related

- [array](array.md) — generic `array<T>` methods.
- [char_impl](char_impl.md) — the `char` methods used by `trim` and friends.
- [std::string](../../string.md) — mutable heap string struct.
