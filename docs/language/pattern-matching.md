# Pattern Matching

`match (value) -> { ... }` selects one branch by matching patterns against a value. It is a statement, not an expression.

## Basic patterns

```rust
int32 num = 2;
int32 res = 0;

match (num) -> {
    1 => {
        res = 100;
    }
    2 => {
        res = 200;
    }
    _ => {
        res = -1;
    }
}
println(res); // -> 200
```

- A literal pattern matches that value: `1 => { ... }`.
- `_` is the wildcard and matches any value.
- `a | b | c` is an alternation and matches any listed value.

```rust
int32 val = 5;
match (val) -> {
    1 | 2 | 3 => {
        println("low");
    }
    4 | 5 | 6 => {
        println("mid"); // -> mid
    }
    _ => {
        println("other");
    }
}
```

## Matching enums

Match an enum value with qualified variant names (`Enum::Variant`), or bring variants into scope with `using EnumName;`:

```rust
enum Status {
    Active,
    Inactive,
    Pending(int32),
}

fn describe(s: Status) -> void {
    match (s) -> {
        Status::Active => {
            println("active");
        }
        Status::Pending(code) => {
            println("pending: ", code);
        }
        _ => {
            println("other");
        }
    }
}

fn short_check() -> void {
    using Status;

    Status s = Active;
    match (s) -> {
        Active => {
            println("active"); // -> active
        }
        _ => {
            println("other");
        }
    }
}
```

## Tuple payload patterns

A tuple-payload variant binds its fields by position. Use `_` for fields you do not need:

```rust
enum ResultCode {
    Pending(int32, bool),
    Complete,
}

ResultCode status = ResultCode::Pending(404, true);

match (status) -> {
    ResultCode::Pending(code, _) => {
        println("pending: ", code); // -> pending: 404
    }
    ResultCode::Complete => {
        println("complete");
    }
    _ => {
        println("unknown");
    }
}
```

## Struct payload patterns

A struct-payload variant binds named fields by field name:

```rust
enum AppEvent -> {
    Click {
        int32 x;
        int32 y;
    },
    Quit,
}

AppEvent ev = AppEvent::Click { x = 15, y = 25 };

match (ev) -> {
    AppEvent::Click { x, y } => {
        println("clicked at: ", x, ", ", y); // -> clicked at: 15, 25
    }
    AppEvent::Quit => {
        println("quit event");
    }
}
```

## Exhaustiveness

Cover every variant, or add a `_` fallback branch. A `match` used as a statement does not produce a value; assign inside each branch when a result is needed.

## Related pages

- [Enums](enums.md) — variant declarations, payloads, indexed enums, and variant `impl` blocks.
- [Control Flow](control-flow.md) — `if`, loops, and inline `if`.
- [Errors & Result](errors.md) — matching `Option` and `Result`.
