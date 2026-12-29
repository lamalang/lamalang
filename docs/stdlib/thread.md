# std::thread

Threads, mutexes, and yielding. Native helpers come from `clib/thread.h`; the functions live in the `thread::` namespace. The interpreter runs spawned bodies on a fresh VM thread and currently does not transfer captured locals.

```rust
import std::thread::*;
import std::fmt::*;

fn main() -> int32 {
    Mutex m = new Mutex();
    m.lock();
    m.unlock();

    Thread t = thread::spawn(fn _() -> void {
        println("worker");
    });
    t.join();

    thread::sleep(5);
    thread::thread_yield();
    return 0;
}
```

## `Mutex`

Private fields: `raw_handle: void*`, `is_initialized: bool`. Constructor: `Mutex()` (via `new Mutex()`), which creates the native handle immediately.

| Member | Signature | Notes |
| --- | --- | --- |
| `lock` | `lock() -> void` | Creates the native handle lazily if needed, then locks |
| `unlock` | `unlock() -> void` | Unlocks when initialized |
| `drop` | handle `drop() -> void` | Destroys the native handle |

## `Thread`

Private fields: `raw_handle: void*`, `has_joined: bool`. Constructors: `Thread()` (already joined, no handle) and `Thread(h: void*)`.

| Member | Signature | Notes |
| --- | --- | --- |
| `set_handle` | `set_handle(h: void*) -> void` | Sets the handle and marks the thread unjoined |
| `get_handle` | `get_handle() -> void*` | |
| `join` | `join() -> int32` | Joins once and returns the native result; later calls return `0` |
| `drop` | handle `drop() -> void` | Joins when not already joined |

## Functions

| Function | Signature | Notes |
| --- | --- | --- |
| `spawn` | `spawn(action: fn() -> void) -> Thread` | Starts a native thread that runs `action`; interpreter-spawned bodies must not depend on captured locals |
| `sleep` | `sleep(ms: int32) -> void` | Sleeps for `ms` milliseconds |
| `thread_yield` | `thread_yield() -> void` | Yields the current time slice |

## Related

- [std::http::server](http/server.md) — `http::serve_threaded` uses `thread::spawn`.
- [std::time](time.md) — `time::sleep(ms: int64)`.
