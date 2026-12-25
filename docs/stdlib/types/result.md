# std::types::result

`Result<T, E = char[]>` holds either a success value (`Ok`) or an error value (`Err`). The error type defaults to `char[]`.

```rust
import std::fmt::*;

fn main() -> int32 {
    Result<int32> ok_res = Ok(10);
    Result<int32> err_res = Err("boom");

    (rv, rok) := ok_res.get();
    println(rv, " ", rok); // -> 10 true

    (emsg, emok) := err_res.get_err();
    println(emsg, " ", emok); // -> boom true

    println(err_res.get_or(99)); // -> 99

    Result<int32, int32> custom = Err(404);
    (code, cok) := custom.get_err();
    println(code, " ", cok); // -> 404 true
    return 0;
}
```

## API

| Member | Signature |
| --- | --- |
| `Ok` | Variant with payload `T` |
| `Err` | Variant with payload `E` (default `char[]`) |
| `is_ok` | `is_ok() -> bool` |
| `is_err` | `is_err() -> bool` |
| `is_Ok` | `is_Ok() -> bool` |
| `is_Err` | `is_Err() -> bool` |
| `get` | `get() -> (val: T, ok: bool)` — `ok` is `false` for `Err` |
| `get_err` | `get_err() -> (err: E, ok: bool)` — `ok` is `true` for `Err`, `false` for `Ok` with `err = E.default()` |
| `get_or` | `get_or(default_val := T.default()) -> T` |
| `unwrap_or` | `unwrap_or(default_val: T) -> T` |
| `get_else` | `get_else(fallback: fn<() -> T>) -> T` — calls `fallback()` on `Err` |

`Result<T, E>` is re-exported by the [std prelude](../std.md) and by `std::types::*`.

## Related

- [Errors & Result](../../language/errors.md)
- [Pattern Matching](../../language/pattern-matching.md)
