# std::coroutine

**Status: Paused / Discontinued.** `src/std/coroutine.lc` contains an early `go` struct. It is not part of the stable API and receives no new feature work.

```rust
import std::coroutine::*;
import std::fmt::*;

fn main() -> int32 {
    go g = go::init(4);
    println(g.capacity); // -> 4
    return 0;
}
```

## `go`

Public fields: `int32 capacity = 10`, `bool is_done = false`, and `int32 result = 0`.

Constructors:

| Constructor | Signature |
| --- | --- |
| `init` | `init(cap: int32) -> go` — stores `capacity` |
| `init` | `init(task: fn<void>) -> go` — runs `task` once, then marks this `go` value done |

Handles:

| Handle | Signature | Behavior |
| --- | --- | --- |
| `call` | `call(task: fn<() -> void>) -> void` | Calls `task` once unless this `go` value is already done |
| `call` | `call(task: fn<() -> int32>) -> int32` | Calls `task` once unless already done, stores the result, and returns it |

## Related

- [Standard Library overview](../stdlib.md)
- [Roadmap](../roadmap.md) — listed under Paused / Discontinued.
