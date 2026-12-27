# std::error

Error types and the compile-time `$panic` macro.

```rust
import std::error::*;
import std::fmt::*;

fn main() -> int32 {
    Error e = new Error("something failed", 7);
    println(e.message, " ", e.code); // -> something failed 7

    IndexError idx = new IndexError("bad index");
    println(idx.code); // -> 1
    return 0;
}
```

## Types

All errors have public fields `message: char[]` and `code: int32`, and each type provides a `panic()` handle that returns an `Error` subtype.

| Type | Constructors | Default `code` | Extra fields |
| --- | --- | --- | --- |
| `Error` | `Error(err: Error)`, `Error(msg: char[])`, `Error(code: int32)`, `Error(msg: char[], code: int32)` | `1` | — |
| `IndexError` | `IndexError(msg: char[])`, `IndexError(msg: char[], code: int32)` | `1` | — |
| `TypeError` | `TypeError(msg: char[])`, `TypeError(msg: char[], code: int32)` | `2` | — |
| `KeyError` | `KeyError(msg: char[])`, `KeyError(msg: char[], code: int32)` | `3` | — |
| `labelLimitError` | `labelLimitError(labelname: char[], limit: int32, count: int32)` | `5` | `labelname: char[]`, `limit: int32`, `count: int32` |

- `IndexError`, `TypeError`, `KeyError`, and `labelLimitError` extend `Error` with `#[extend(Error)]`.
- `Error` has a `display() -> char[]` handle that formats `{ message: ..., code: ... }`.
- `Error(code)` sets `message` to `"Error happened with code"` and stores `code`.
- `labelLimitError(labelname, limit, count)` sets `message` to `"Label limit exceeded for '<labelname>'"` and `code` to `5`.

## Compile-time `$panic`

`std::error` declares `$panic` inside `@compile`:

```rust
public @compile :: {
    macro $panic[e: auto] -> { ... }
}
```

Use it inside a compile-time block to abort compilation with an error value.

## Related

- [Panics & Result](../language/errors.md) — `panic`, `@sys::exit`, and `Result`.
- [std::types::error](types/error.md) — re-export under `std::types`.
