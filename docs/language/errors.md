# Panics and Results

Lama has two error styles: **unrecoverable panics** with `panic`, and **non-throwing** `Option<T>` / `Result<T, E>` values returned by functions.

## Panic

`panic expr;` is a statement (keyword), not a function call. It stops the program immediately and cannot be caught by Lama code. The runtime resolves the message and exit code, runs `drop` cleanup for active scopes in last-in, first-out order, prints `[Lama Runtime Panic] <message> (at <file>:<line>:<col>)` to stderr, and exits with the resolved code.

```rust
import std::error::*;
import std::fmt::*;

fn check_index(i: int32) -> void {
    if (i < 0) {
        panic new IndexError("negative index", 101);
    }
    println("index: ", i);
}
```

Accepted operand types:

- An `Error` value (or a standard error that extends `Error`): prints `.message` and exits with `.code`.
- A `str`: prints the string and exits with code `1`.
- Any `Panicable` type whose `panic()` handle returns `Error` (or an `Error` subtype): the handle supplies both `.message` and `.code`. A handle with any other return type is rejected at compile time.
- Primitive values other than `str` are printed as text and exit with code `1`.

Default-constructed `Error` values have `code == 1`; pass an explicit code such as `new Error("msg", 7)` or `new Error("msg", 0)` to choose the exit code. Recoverable failures should return `Option<T>` or `Result<T, E>` instead.

`drop` cleanup order matches stack unwinding: C++ runs RAII destructors across all active caller frames, and the interpreter runs block-frame drops as an error propagates through callers. The C99 backend runs `drop` calls for all active scopes of the current function, then calls `exit(code)`; C99 does not unwind caller function frames (architectural limitation).

### Standard errors

`std::error` provides `Error`, plus these types that extend `Error`:

| Type | Default `code` |
| --- | --- |
| `Error` | `1` |
| `IndexError` | `1` |
| `TypeError` | `2` |
| `KeyError` | `3` |
| `labelLimitError` | `5` |

`Error` has constructors for `Error(err)`, `Error(msg)`, `Error(code)`, and `Error(msg, code)`.

### Custom panic values

Provide a `panic()` handle that returns `Error`:

```rust
struct CustomError -> {
    public -> {
        str detail = "custom";
    }
    handle -> {
        fn panic() -> Error {
            Error e = new Error(this.detail, 42);
            return e;
        }
    }
}
```

Any type with a valid `panic()` handle is panic-capable (`typeof(x).panicable() == true`).

## Exit

`@sys::exit(code)` ends the program with status `code` after running `drop` cleanup for all active scopes, matching the cleanup behavior of `panic` (C++ and interpreter unwind all caller frames; C99 cleans the current function's active scopes).

## `leave` vs `panic` vs `@sys::exit`

| Construct | Scope | Behavior |
| --- | --- | --- |
| `leave;` | Current state-machine function | Exits the parent label scope, runs its `leave` handle, and returns to the caller. |
| `@sys::exit(code)` | Whole program | Runs `drop` cleanup, then exits with `code` and no panic message. |
| `panic expr;` | Whole program | Prints the panic message and source location, runs `drop` cleanup, then exits with the resolved code. |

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

Accessors return values and flags:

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

`?` is the conditional operator (`condition ? a : b`). There is no `expr?` propagation operator for `Result`. To propagate errors, check the returned flag and return an `Err` explicitly.

## Compile-time panics

Inside `@compile` blocks, `panic` reports a compile-time error. `@compile::panic expr;` and the `std::error` `$panic` macro stop compilation immediately with a diagnostic at the call site (source file, line, and column). See [Compile-Time Execution](compile-time.md).
