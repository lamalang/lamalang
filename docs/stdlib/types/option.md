# std::types::option

`Option<T>` represents a value that may be present (`Some`) or absent (`None`).

```rust
import std::fmt::*;

fn main() -> int32 {
    Option<int32> some_val = Some(42);
    Option<int32> none_val = None;

    (v, ok) := some_val.get();
    println(v, " ", ok); // -> 42 true

    (v2, ok2) := none_val.get();
    println(v2, " ", ok2); // -> 0 false

    println(none_val.get_or(7)); // -> 7
    println(none_val.is_none()); // -> true
    return 0;
}
```

## API

| Member | Signature |
| --- | --- |
| `Some` | Variant with payload `T` |
| `None` | Variant with no payload |
| `is_some` | `is_some() -> bool` |
| `is_none` | `is_none() -> bool` |
| `is_Some` | `is_Some() -> bool` |
| `is_None` | `is_None() -> bool` |
| `get` | `get() -> (val: T, ok: bool)` — `ok` is `false` for `None`; `val` is `T.default()` |
| `get_or` | `get_or(default_val := T.default()) -> T` |
| `unwrap_or` | `unwrap_or(default_val: T) -> T` |
| `get_else` | `get_else(msg: fn<() -> void>) -> T` — calls `msg()` on `None`, then returns `T.default()` |
| `as_str` | `as_str() -> str` — `"Some(value)"` or `"None"` |

## Handles

| Handle | Signature |
| --- | --- |
| `default` | `default() -> Option<T>` — returns `None` |
| `partial_equal` | `partial_equal(other: Option<T>) -> bool` — `Some` compares payloads with `==` |
| `not_equal` | `not_equal(other: Option<T>) -> bool` |
| `display` | `display() -> str` |
| `drop` | `drop() -> void` |

`Option<T>` is re-exported by the [std prelude](../std.md) and by `std::types::*`.

## Related

- [Pattern Matching](../../language/pattern-matching.md) — `Some(x)` / `None` matching.
- [Errors & Result](../../language/errors.md) — `Result<T, E>`.
