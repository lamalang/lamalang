# Errors and Results

Lama has two error styles: **thrown errors** with `throw`/`try`/`catch`, and **non-throwing** `Option<T>` / `Result<T, E>` values returned by functions.

## Throwing and catching

```rust
import std::error::*;

try {
    TypeError err = new TypeError("mismatched operand", 202);
    throw err;
} catch (e: IndexError) -> {
    println("index error: ", e.code);
} catch (e: TypeError) -> {
    println("type error: ", e.code); // -> type error: 202
} catch (e) -> {
    println("other error");
}
```

- `try { ... }` starts a protected block.
- Catch clauses are typed: `catch (e: Type) -> { ... }`, followed by an optional generic `catch (e) -> { ... }`.
- `throw expr;` raises a throwable value.
- `e.message` and `e.code` are available on standard error values.

### Standard errors

`std::error` provides `Error`, plus these types that extend `Error`:

| Type | Default `code` |
| --- | --- |
| `Error` | `0` |
| `IndexError` | `1` |
| `TypeError` | `2` |
| `KeyError` | `3` |
| `labelLimitError` | `5` |

`Error` has constructors for `Error(err)`, `Error(msg)`, `Error(code)`, and `Error(msg, code)`.

### Custom errors

Extend `Error` and supply a `throw()` handle:

```rust
#[extend(Error)]
struct CustomError -> {
    public -> {
        str detail = "custom";
    }
    handle -> {
        fn throw() -> CustomError { return this; }
    }
}
```

Any type with a `throw()` handle is throwable. A custom type that does not extend `Error` still catches in a generic `catch (e)` block.

## Option and Result

`std::types` defines non-throwing tagged values:

```rust
Option<int32> some_val = Some(42);
Option<int32> none_val = None;

Result<int32> ok_res = Ok(10);
Result<int32> err_res = Err("boom");
Result<int32, int32> custom_err = Err(404);
```

`Result<T>` defaults its error type to `char[]`.

### Extraction and checks

Accessors return values and flags instead of throwing:

```rust
(v, ok) := some_val.get();       // v = 42, ok = true
(v2, ok2) := none_val.get();     // v2 = 0 (type default), ok2 = false

int32 single = none_val.get_or();     // 0
int32 explicit = none_val.get_or(7);  // 7
int32 fallback = none_val.unwrap_or(8); // 8

(ev, eok) := err_res.get();          // ev = 0, eok = false
(emsg, emok) := err_res.get_err();   // emsg = "boom", emok = true
```

Checks and helpers:

- `is_Some()`, `is_some()`, `is_None()`, `is_none()`;
- `is_Ok()`, `is_ok()`, `is_Err()`, `is_err()`;
- `get() -> (val, ok)`, `get_err() -> (err, ok)`;
- `get_or(...)`, `unwrap_or(...)`, and `get_else(...)`.

An empty `Option` can also be created with `()` or `Option<int32>.default()`. Match tagged values with `match`:

```rust
match (some_val) {
    Some(v) => {
        println("value: ", v);
    }
    None => {
        println("nothing");
    }
}
```

## `?` is the ternary operator

`?` is the conditional operator (`condition ? a : b`). There is no `expr?` propagation operator for `Result`. To propagate errors, check the returned flag and `throw` or return an `Err` explicitly.

## Compile-time throws

Inside `@compile` blocks, `throw` reports a compile-time error. `std::error` also exposes the compile-time `$throw` macro. See [Compile-Time Execution](compile-time.md).
