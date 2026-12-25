# std::http::request

`HttpRequest` holds the parsed method, path, and body of an incoming HTTP request.

```rust
import std::http::*;
import std::fmt::*;

using http;

fn main() -> int32 {
    HttpRequest req = http::parse_request("GET /search?q=calculator&faculty=Engineering HTTP/1.1\r\nHost: localhost\r\n\r\n");

    println(req.http_method);       // -> GET
    println(req.route_path());      // -> /search
    println(req.query("q"));        // -> calculator
    println(req.query("faculty"));  // -> Engineering
    return 0;
}
```

## `HttpRequest`

Public fields: `str http_method = "GET"`, `str path = "/"`, `str body = ""`.

| Method | Signature | Notes |
| --- | --- | --- |
| `form` | `form(key: str) -> str` | Searches `body` for `key=` at the start or after `&`; returns the value up to `&`, CR, or LF. `+` becomes a space. Returns `""` when absent. |
| `query` | `query(key: str) -> str` | Searches `path` after `?` for `key=` at the start or after `&`; returns the value up to `&`, space, CR, or LF. `+` becomes a space. Returns `""` when absent. |
| `route_path` | `route_path() -> str` | Returns `path` without the `?query` part |

`form` and `query` use plain substring matching and do not percent-decode values. `parse_request` fills `http_method`, `path`, and `body`; header lines are ignored.

## Related

- [std::http::server](server.md) — `parse_request` and `read_request`.
- [std::http::router](router.md) — route matching on `http_method` and `route_path()`.
