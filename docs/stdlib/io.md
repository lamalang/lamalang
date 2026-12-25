# std::io

Layered file system I/O. Low-level functions wrap `@c` helpers from `clib/io.h`; high-level `open` loads a file into a `Document`. The functions live in the `io::` namespace.

```rust
import std::io::*;
import std::document::*;
import std::fmt::*;

fn main() -> int32 {
    str content = io::read_all("notes.txt");
    println(content);

    uchar raw[] = io::read_all_u("data.bin");
    str text = io::to_utf8(raw);

    Document doc = io::open("page.html");
    println(doc.get_name()); // -> page.html
    return 0;
}
```

## Low-level API

| Function | Signature | Notes |
| --- | --- | --- |
| `sys_open` | `sys_open(path: str, flags: int32 := 0, mode: int32 := 0) -> int32` | Opens a file descriptor |
| `c_open` | `c_open(path: str, flags: int32 := 0, mode: int32 := 0) -> int32` | Alias for `sys_open` |
| `sys_close` | `sys_close(fd: int32) -> int32` | Closes a descriptor |
| `close` | `close(fd: int32) -> int32` | Alias for `sys_close` |
| `sys_read` | `sys_read(fd: int32, buf: auto, count: usize) -> usize` | Reads up to `count` bytes into `buf` |
| `read` | `read(fd: int32, buf: auto, count: usize) -> usize` | Alias for `sys_read` |
| `sys_write` | `sys_write(fd: int32, buf: auto, count: usize) -> usize` | Writes `count` bytes |
| `write` | `write(fd: int32, buf: auto, count: usize) -> usize` | Alias for `sys_write` |
| `sys_read_all` | `sys_read_all(path: str) -> str` | Reads a whole file as text |
| `read_all` | `read_all(path: str) -> str` | Alias for `sys_read_all` |
| `read_all_u` | `read_all_u(path: str) -> uchar[]` | Reads a whole file as `uchar[]` |
| `to_utf8` | `to_utf8(u: uchar[]) -> str` | Converts a `uchar[]` buffer to `str` |

## High-level `open`

| Function | Signature | Notes |
| --- | --- | --- |
| `open` | `open(path: str) -> Document` | Reads the file and selects `Document[ext](payload)` from the extension after the last `.`. Keys `html`, `json`, and `toml` select those variants; any other extension falls back to `Raw`. `payload.name` is set to `path`. |
| `open` | `open(path: str, flags: int32, mode: int32 := 0) -> int32` | Opens a raw file descriptor through `sys_open` |
| `open_document` | `open_document(path: str) -> Document` | Alias for `open(path)` |

The extension is the text after the last `.` in `path`. A path with no `.` returns `Document::Raw`.

## Backend note

The native helpers live in `clib/io.c` and are declared from `clib/io.h`. `open(path)` stamps `created` and `updated` with `Time::now()`.

## Related

- [std::document::core](document/core.md) — `Document` variants and payload.
- [std::mem](mem.md) — raw allocation helpers.
- [FFI & Native C](../language/ffi.md)
