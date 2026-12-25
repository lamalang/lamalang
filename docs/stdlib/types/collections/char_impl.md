# std::types::collections::char_impl

Methods and handles on the primitive `char` type.

```rust
import std::types::collections::char_impl::*;
import std::fmt::*;

fn main() -> int32 {
    char c = '5';
    println(c.is_digit());    // -> true
    println('a'.to_upper());  // -> A
    println('Z'.to_lower());  // -> z
    println('5'.to_int());    // -> 5
    println('A'.to_hex());    // -> 41
    println('A'.to_bin());    // -> 01000001
    return 0;
}
```

## Methods

| Method | Signature | Notes |
| --- | --- | --- |
| `is_digit` | `is_digit() -> bool` | `'0'` to `'9'` |
| `is_alpha` | `is_alpha() -> bool` | ASCII letters |
| `is_alphanumeric` | `is_alphanumeric() -> bool` | ASCII letters or digits |
| `is_whitespace` | `is_whitespace() -> bool` | Space, tab, newline, or carriage return |
| `is_space` | `is_space() -> bool` | Space, tab, or carriage return |
| `to_upper` | `to_upper() -> char` | ASCII only; returns the character unchanged when not a lowercase letter |
| `to_lower` | `to_lower() -> char` | ASCII only |
| `to_int` | `to_int() -> int32` | Digit value for `'0'` to `'9'`, otherwise the character's integer value |
| `to_hex` | `to_hex() -> str` | Two lowercase hex digits |
| `to_bin` | `to_bin() -> str` | Eight binary digits |

## Handles

| Handle | Signature |
| --- | --- |
| `default` | `default() -> char` — returns `' '` |
| `add` | `add(other: char[]) -> char[]` — prepends this character to `other` |

## Related

- [array_string](array_string.md) — `trim`, `to_upper`, `split`, and `join` on character arrays.
- [Strings](../../../language/strings.md)
