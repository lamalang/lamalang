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

Public field: `int32 capacity = 10`.

Constructors:

| Constructor | Signature |
| --- | --- |
| `init` | `init(cap: int32) -> go` — stores `capacity` |
| `init` | `init(task: fn<void>) -> go` — runs `task` while `!task.is_done`, then marks the coroutine done |

Handles:

| Handle | Signature | Behavior |
| --- | --- | --- |
| `call` | `call(task: fn<() -> void>) -> void` | Calls `task` while `!task.is_done`, then sets `is_done = true` |
| `call` | `call(task: fn<() -> int32>) -> int32` | Same loop; returns the last value produced by `task` |

## Related

- [Standard Library overview](../stdlib.md)
- [Roadmap](../roadmap.md) — listed under Paused / Discontinued.
