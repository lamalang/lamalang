# std::time

Time, duration, timer, and monotonic clock helpers. On native backends these call helpers from `clib/time.c`; in compile-time evaluation and in the interpreter they use `@compile::time()`, `@compile::monotonic_ns()`, and `@compile::sleep_ms()`.

```rust
import std::time::*;
import std::fmt::*;

fn main() -> int32 {
    Time now = Time::now();
    println(now.year, "-", now.month, "-", now.day);

    Instant start = Instant::now();
    sleep(10); // milliseconds
    println(start.elapsed_millis() >= 0.0); // -> true

    Timer timer = Timer::new();
    timer.reset();
    timer.update();
    Time elapsed = timer.taken();
    println(elapsed.timestamp_ms >= 0); // -> true
    return 0;
}
```

## `Day`

Enum (`: int32`): `Sunday = 0`, `Monday`, `Tuesday`, `Wednesday`, `Thursday`, `Friday`, `Saturday`. Method `as_str() -> str`; handle `display() -> str`.

## `Time`

Blueprint fields: `year`, `month`, `day` (`int32`); `day_of_week: Day`; `hour`, `minute`, `second`, `millisecond` (`int32`); `days`, `hours`, `minutes`, `seconds`, `milliseconds` (`int32`); `timestamp_ms: int64`.

| Member | Signature | Notes |
| --- | --- | --- |
| `Time::now` | static `now() -> Time` | Current date and time |
| `sub` | handle `sub(other: Time) -> Time` | `a - b` returns a non-negative duration `Time` with `year = 0` and `days`/`hours`/`minutes`/`seconds`/`milliseconds` set |
| `display` | handle `display() -> str` | With `year > 0`: `Day YYYY-MM-DD HH:MM:SS.mmm`; otherwise `Xh Ym Zs Wms` |

## `Timer`

Private fields: `start`, `last_update`, `elapsed` (all `Time`).

| Member | Signature |
| --- | --- |
| `Timer::now` | static `now() -> Time` — returns `Time::now()` |
| `Timer::new` | static `$new() -> Timer` — creates a timer with current timestamps |
| `reset` | `reset() -> void` — resets `start` and `last_update` to `Time::now()` |
| `update` | `update() -> void` — sets `last_update` to `Time::now()` |
| `taken` | `taken() -> Time` — sets `elapsed = Time::now() - start` and returns it |

## `Instant`

Blueprint field: `int64 nanos`.

| Member | Signature | Notes |
| --- | --- | --- |
| `Instant::now` | static `now() -> Instant` | Monotonic timestamp |
| `elapsed_nanos` | `elapsed_nanos() -> int64` | |
| `elapsed_micros` | `elapsed_micros() -> float64` | |
| `elapsed_millis` | `elapsed_millis() -> float64` | |
| `display` | handle `display() -> char[]` | Returns `nanos` as text |

## Functions

| Function | Signature |
| --- | --- |
| `time` | `time() -> Time` |
| `sleep` | `sleep(ms: int64) -> void` |

`@compile::time() -> Time` is available inside compile-time code.

## Related

- [std::thread](thread.md) — `thread::sleep(ms: int32)`.
- [std::document::core](document/core.md) — `DocumentPayload` stores `created` and `updated` timestamps.
