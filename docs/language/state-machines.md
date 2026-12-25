# State Machines

Lama has no `machine` declaration keyword. State machines are function-local labeled transition blocks.

## Syntax

A labeled block is written as:

```text
@label -> {
    ...
} [limit];
```

Inside a function, labels execute as a small state machine:

- Execution starts at the first label.
- `goto -> @label;` jumps to another label.
- `continue;` moves to the next label in source order.
- `leave;` exits the function through the `handle` block's `leave()` function.
- Falling off the end of a label block also leaves implicitly unless a jump/continue was executed.
- The optional `[limit]` bounds how many times that label may run. An empty `[]` is accepted.

Exceeding a label limit calls the function's `handle` `error(e: labelLimitError)` function.

## Example

```rust
import std::error::*;

fn steps() -> int32 {
    @start -> {
        goto -> @done;
    } [1];

    @done -> {
        leave;
    } [1];

    handle -> {
        fn leave() -> int32 {
            return 42;
        }
        fn error(e: labelLimitError) -> int32 {
            return -1;
        }
    }
}
```

The `handle` block can also define helper logic for transitions and can jump out of an error handler with `goto -> @label;`.

## Counter example

```rust
int32 counter_count = 0;

fn CounterMachine() -> int32 {
    @init -> {
        counter_count = 0;
        goto -> @step1;
    } [1];

    @step1 -> {
        counter_count = counter_count + 1;
        if (counter_count >= 5) {
            goto -> @finish;
        }
        goto -> @step1;
    } [2];

    @step2 -> {
        counter_count = counter_count + 1;
        if (counter_count >= 5) {
            goto -> @finish;
        }
        goto -> @step2;
    } [];

    @finish -> {
        leave;
    } [1];

    handle -> {
        fn leave() -> int32 {
            return counter_count;
        }
        fn error(e: labelLimitError) -> int32 {
            println("Label limit exceeded: ", e.labelname);
            if (e.labelname == @step1) {
                goto -> @step2;
            }
            goto -> @finish;
        }
    }
}
```

`@step1` has limit `2`; after two visits an error is raised, the handler compares `e.labelname == @step1`, and jumps to `@step2`, which then finishes at `@finish`. The result is `5`.

## Labels and names

- Labels are local to the function, not global jump targets.
- Label names can look like foreign scopes. For example, `@cpp` is a safe function-local label name.
- `leave` and `error` are resolved through the function's `handle` block; if a label completes normally, the implicit leave path is used.
- A function with labels can be called like any other function: `int32 result = CounterMachine();`.

## Error handling

`labelLimitError` is defined in `std::error` and extends `Error` with `labelname`, `limit`, and `count` fields. See [Errors](errors.md) and [Handles](handles.md#control-and-state-machine-handles).
