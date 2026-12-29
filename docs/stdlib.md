# Standard Library

The standard library lives in `src/std/` and is imported with `std::` modules. Native C helpers live in `src/std/clib/` and are bound through `@c` declarations.

```rust
import std::fmt::*;   // glob import
import std::io;       // qualified: io::read_all(...)
import std::time::*;
```

The [prelude](stdlib/std.md) loads automatically. A directory module re-exports its submodules from its entry file (`fmt/fmt.lc`, `collections/collections.lc`, and so on).

`std::dom` and `std::web` do not exist. Use [std::document](stdlib/document.md), [std::html](stdlib/html.md), and [std::http](stdlib/http.md).

## Core

| Module | Import | Contents |
| --- | --- | --- |
| [`std`](stdlib/std.md) | prelude, loaded automatically | `Backend`, `System`, `CompilerFlag`, `cast`, `rand`, `rand_range`, `typeof`, `sizeof`, `deepCopy`, `todo`, `@sys::exit`; re-exports `std::types` and `std::error` |
| [`std::error`](stdlib/error.md) | `std::error::*` | `Error`, `IndexError`, `TypeError`, `KeyError`, `labelLimitError`, compile-time `$panic` |

## Types

| Module | Import | Contents |
| --- | --- | --- |
| [`std::types`](stdlib/types.md) | `std::types::*` | Re-exports `primitives`, `option`, `result`, `collections`, `error`, and `comptime` |
| [`std::types::primitives`](stdlib/types/primitives.md) | `std::types::primitives::*` | `Backend`, `System`, `shared` counter |
| [`std::types::option`](stdlib/types/option.md) | `std::types::option::*` | `Option<T>` and its methods |
| [`std::types::result`](stdlib/types/result.md) | `std::types::result::*` | `Result<T, E = char[]>` and its methods |
| [`std::types::error`](stdlib/types/error.md) | `std::types::*` | Re-exports `std::error` |
| [`std::types::comptime`](stdlib/types/comptime.md) | `std::types::comptime::*` | `TokenKind`, `Token`, `TokenStream`, `MemberType` inside `@compile` |
| [`std::types::collections`](stdlib/types/collections.md) | `std::types::collections::*` | Re-exports the array, string-array, char, iterator, and smart-pointer modules |
| [`std::types::collections::array`](stdlib/types/collections/array.md) | `std::types::collections::array::*` | Generic `array<T>` methods and handles |
| [`std::types::collections::array_string`](stdlib/types/collections/array_string.md) | `std::types::collections::array_string::*` | `array<char>`, `array<uchar>`, `array<char[]>`, `array<uchar[]>` helpers |
| [`std::types::collections::char_impl`](stdlib/types/collections/char_impl.md) | `std::types::collections::char_impl::*` | `char` methods |
| [`std::types::collections::iterator`](stdlib/types/collections/iterator.md) | `std::types::collections::iterator::*` | `iterator<T>` blueprint |
| [`std::types::collections::pointers`](stdlib/types/collections/pointers.md) | `std::types::collections::pointers::*` | `pointer<T>`, `ref<...T>`, `mutRef<...T>`, `unique<T>` |

## Formatting

| Module | Import | Contents |
| --- | --- | --- |
| [`std::fmt`](stdlib/fmt.md) | `std::fmt::*` | Re-exports `print` and `convert` |
| [`std::fmt::print`](stdlib/fmt/print.md) | `std::fmt::print::*` | `print`, `println`, `eprint`, `eprintln`, `input` |
| [`std::fmt::convert`](stdlib/fmt/convert.md) | `std::fmt::convert::*` | `numberfy`, `stringify` |

## Collections

| Module | Import | Contents |
| --- | --- | --- |
| [`std::collections`](stdlib/collections.md) | `std::collections::*` | Re-exports `list`, `map`, and `set`; `_map_` macro |
| [`std::collections::list`](stdlib/collections/list.md) | `std::collections::list::*` | `list<T>`, `node<T>`, `list_iter<T>` |
| [`std::collections::map`](stdlib/collections/map.md) | `std::collections::map::*` | `HashMap<K, V>`, `KeyValuePair<K, V>` |
| [`std::collections::set`](stdlib/collections/set.md) | `std::collections::set::*` | `HashSet<T>` |

## Text and data

| Module | Import | Contents |
| --- | --- | --- |
| [`std::string`](stdlib/string.md) | `std::string::*` | Mutable heap string struct `string` |
| [`std::toml`](stdlib/toml.md) | `std::toml::*` | `toml(input)`, `TomlDocument`, `TomlEntry` |
| [`std::document`](stdlib/document.md) | `std::document::*` | Re-exports `core`, `htmldoc`, and `jsondoc` |
| [`std::document::core`](stdlib/document/core.md) | `std::document::core::*` | `Document`, `DocumentPayload`, `@html`/`@json`/`@toml`/`@xml`/`@dependency` blocks |
| [`std::document::htmldoc`](stdlib/document/htmldoc.md) | `std::document::htmldoc::*` | `HtmlDocument` |
| [`std::document::jsondoc`](stdlib/document/jsondoc.md) | `std::document::jsondoc::*` | `JsonDocument` |

## Runtime and system

| Module | Import | Contents |
| --- | --- | --- |
| [`std::io`](stdlib/io.md) | `std::io::*` | File descriptors, read/write helpers, `open` |
| [`std::range`](stdlib/range.md) | `std::range::*` | `range(...)` overloads and `..` macros |
| [`std::math`](stdlib/math.md) | `std::math::*` | `sqrt`, `pow`, `sin`, `cos`, `tan`, `floor`, `ceil`, `square`, `abs` |
| [`std::time`](stdlib/time.md) | `std::time::*` | `Day`, `Time`, `Timer`, `Instant`, `time()`, `sleep(ms)` |
| [`std::mem`](stdlib/mem.md) | `std::mem::*` | `alloc`, `free` |
| [`std::thread`](stdlib/thread.md) | `std::thread::*` | `Mutex`, `Thread`, `spawn`, `sleep`, `thread_yield` |
| [`std::net`](stdlib/net.md) | `std::net::*` | Low-level sockets: `listen`, `connect`, `accept`, `read`, `write`, `close` |
| [`std::sql`](stdlib/sql.md) | `std::sql::*` | SQLite `Database`, `Statement`, `sql::open` |

## Web

| Module | Import | Contents |
| --- | --- | --- |
| [`std::html`](stdlib/html.md) | `std::html::*` | Re-exports `node`, `parser`, and `htmx` |
| [`std::html::node`](stdlib/html/node.md) | `std::html::node::*` | `HtmlNode`, `Attribute`, HTMX attribute conversion |
| [`std::html::parser`](stdlib/html/parser.md) | `std::html::parser::*` | `html(input)` parser and `HtmlDocument` slot helpers |
| [`std::html::htmx`](stdlib/html/htmx.md) | `std::html::htmx::*` | `htmx(...)`, `to_htmx(...)`, element builders |
| [`std::http`](stdlib/http.md) | `std::http::*` | Re-exports `std::document` and the `http` submodules |
| [`std::http::request`](stdlib/http/request.md) | `std::http::request::*` | `HttpRequest` |
| [`std::http::response`](stdlib/http/response.md) | `std::http::response::*` | `HttpResponse`, `WebAction`, `action(...)` |
| [`std::http::server`](stdlib/http/server.md) | `std::http::server::*` | `HttpServer`, `parse_request`, `serve_once`, `serve_threaded` |
| [`std::http::router`](stdlib/http/router.md) | `std::http::router::*` | `Server` route table and listen loop |

## Status

| Module | Status |
| --- | --- |
| [`std::color`](stdlib/color.md) | `std::color::*` | `struct Color` (RGB fields, `is_reset`), associated `RESET`/`BLACK`/`RED`/`GREEN`/`YELLOW`/`BLUE`/`MAGENTA`/`CYAN`/`WHITE`, `handle display`, `to_ansi()`, `paint()`; no imports |
| [`std::coroutine`](stdlib/coroutine.md) | **Paused / Discontinued** — early `go` struct, not part of the stable API. |
