# Control Flow

## Conditions

```rust
if (score >= 90) {
    grade = "A";
} else if (score >= 75) {
    grade = "B";
} else {
    grade = "C";
}
```

Inline `if` is an expression; `else` is required when a value is produced:

```rust
auto a = if (10 > 5) 100 else 200;
auto c = if (true) {
    auto temp = 21;
    temp * 2
} else {
    0
};
```

## Postfix `if`

A statement can be guarded by a trailing `if (condition)`:

```rust
count = 10 if (true);
println("printed") if (true);
break if (i == 3);
return 999 if (val == 42);
```

Postfix `if` does not take an `else` branch. A `{}` block can also carry a postfix guard.

## Loops

```rust
int32 count = 0;
while (count < 5) {
    count += 1;
    if (count == 3) {
        continue;
    }
}

for (int32 i = 0; i < 5; i = i + 1) {
    println(i);
}

for x in range(1, 10, 2) {
    println(x);
}

do {
    count += 1;
} while (count < 3);
```

- `while (condition) { ... }`
- `do { ... } while (condition);`
- C-style `for (init; condition; step) { ... }`
- `for item in iterable { ... }` works with arrays, `range(...)` results, ranges written as `0..10`, and custom iterators.

The standard `std::range` module provides integer, character, and floating ranges. See [Collections](collections.md).

## Custom iteration

A type can be iterated when its `handle` block supplies an `iter()` method returning an iterator object with `is_done_iter()` and `next()`. A type can also provide `is_done_iter()` and `next()` directly:

```rust
struct CounterSeq -> {
    public -> {
        int32 current = 0;
        int32 max_val = 3;
    }
    handle -> {
        fn is_done_iter() -> bool {
            return this.current >= this.max_val;
        }
        fn next() -> int32 {
            int32 val = this.current;
            this.current = this.current + 1;
            return val;
        }
    }
}

CounterSeq seq = new CounterSeq();
for c in seq {
    println(c); // -> 0 1 2 (one per line)
}
```

For an iterator object returned by `iter()`, see [Handles](handles.md#iterator-handles).

## Match

`match` compares a value against patterns:

```rust
match (value) -> {
    1 | 2 | 3 => {
        println("small");
    }
    _ => {
        println("other");
    }
}
```

Patterns support:

- literals and alternation with `|`;
- wildcard `_`;
- enum variants with tuple payloads, for example `Pending(code) => { ... }`;
- enum variants with struct payloads, for example `AppEvent::Click { x, y } => { ... }`.

`match` is a statement, not an expression. Assign inside a branch when you need a result:

```rust
match (list.pop()) -> {
    Some(val) => {
        println("popped: ", val);
    }
    None => {
        println("none");
    }
}
```

Match branches use braces and do not require commas between arms. See [Pattern Matching](pattern-matching.md) for the complete pattern list.

## Scope and labels

Braces create lexical scope. Function-local labeled blocks provide state-machine control flow without a separate keyword; see [State Machines](state-machines.md). `leave` is used inside state-machine label blocks rather than as a general loop statement.
