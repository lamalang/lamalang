# std::sql

Embedded SQLite wrapper: `Database`, `Statement`, and `sql::open`. Native calls come from `clib/sql.c`. The module declares `@dependency { sqlite3 = "3.36.0" }`.

Building from source requires `python installer/scripts/fetch_sqlite.py` before `cargo build`. The script fills the gitignored `src/std/clib/sqlite3.c`, which `build.rs` embeds into the binary.

```rust
import std::sql::*;
import std::fmt::*;

fn main() -> int32 {
    Database db = sql::open(":memory:");
    db.exec("CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT)");
    db.exec("INSERT INTO notes (body) VALUES ('hello')");

    Statement q = db.prepare("SELECT id, body FROM notes ORDER BY id");
    while (q.step()) -> {
        println(q.get_int(0), ": ", q.get_str(1)); // -> 1: hello
    }

    q.finalize();
    db.close();
    return 0;
}
```

## `sql::open(path: str) -> Database`

Opens a SQLite database at `path`. Use `":memory:"` for an in-memory database.

## `Database`

Public fields: `void* db_handle = undefined`, `bool is_open = false`. Constructors: `Database()` (closed) and `Database(path: str)` (opens immediately); `sql::open` is the usual entry point.

| Member | Signature | Notes |
| --- | --- | --- |
| `exec` | `exec(sql_str: str) -> int32` | Runs a statement; returns `-1` when the database is not open |
| `prepare` | `prepare(sql_str: str) -> Statement` | Returns an invalid `Statement` when the database is not open |
| `errmsg` | `errmsg() -> str` | Returns `"Database is not open"` when closed |
| `last_insert_rowid` | `last_insert_rowid() -> int64` | `0` when closed |
| `changes` | `changes() -> int32` | Rows changed by the most recent statement; `0` when closed |
| `close` | `close() -> void` | Closes an open database |
| `drop` | handle `drop() -> void` | Calls `close()` |

## `Statement`

Public fields: `void* stmt_handle = undefined`, `bool is_valid = false`. Constructors: `Statement()` (invalid) and `Statement(h: void*)` (wraps a native handle and marks it valid).

| Member | Signature | Notes |
| --- | --- | --- |
| `step` | `step() -> bool` | Advances one row; `true` for each result row, `false` when done or invalid |
| `get_int` | `get_int(col: int32) -> int32` | |
| `get_int64` | `get_int64(col: int32) -> int64` | |
| `get_float` | `get_float(col: int32) -> float64` | |
| `get_str` | `get_str(col: int32) -> str` | |
| `column_name` | `column_name(col: int32) -> str` | |
| `column_count` | `column_count() -> int32` | |
| `column_type` | `column_type(col: int32) -> int32` | Raw SQLite column type code |
| `bind_int` | `bind_int(index: int32, value: int32) -> int32` | |
| `bind_int64` | `bind_int64(index: int32, value: int64) -> int32` | |
| `bind_float` | `bind_float(index: int32, value: float64) -> int32` | |
| `bind_str` | `bind_str(index: int32, value: str) -> int32` | |
| `bind_null` | `bind_null(index: int32) -> int32` | |
| `reset` | `reset() -> int32` | Resets the statement for reuse |
| `finalize` | `finalize() -> void` | Finalizes and marks the statement invalid |
| `drop` | handle `drop() -> void` | Calls `finalize()` on non-interpreter backends |

Bind indexes follow SQLite parameter numbering.

## Backend note

In the interpreter, `Database::prepare` uses a direct construction path for `Statement`, and `Statement::drop()` skips `finalize()`. Call `finalize()` explicitly when you need deterministic cleanup.

## Related

- [Backends & Known Limitations](../backends.md)
- [FFI & Native C](../language/ffi.md)
