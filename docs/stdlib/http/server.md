# std::http::server

Low-level HTTP server: accepts socket connections, reads requests, and dispatches them to a handler.

```rust
import std::http::*;
import std::fmt::*;
import std::document::*;

using http;

fn main() -> int32 {
    int32 port = 8080;
    HttpServer server = new HttpServer(port);

    Document page = @html #{
        <h1>Hello from Lama</h1>
    };

    while (true) {
        http::serve_once(server, fn _(req: HttpRequest, res: HttpResponse) -> void {
            println(req.http_method, " ", req.path);
            res.send_html(page);
        });
    }
    return 0;
}
```

## `HttpServer`

Public fields: `int32 port = 8080`, `int32 server_fd = -1`. Constructors: `HttpServer()` (port `8080`, no socket) and `HttpServer(p: int32)` (binds and listens on `p` with `net::listen(p)`).

| Member | Signature | Notes |
| --- | --- | --- |
| `bind` | `bind(p: int32) -> void` | Sets `port` and calls `net::listen(p)` |
| `accept_request` | `accept_request() -> HttpResponse` | Accepts one socket and returns a response with `client_fd` set |
| `read_request` | `read_request(res: HttpResponse) -> HttpRequest` | Reads up to 4096 bytes from `res.client_fd` and parses the request |
| `close` | `close() -> void` | Closes `server_fd` when open |
| `drop` | handle `drop() -> void` | Calls `close()` |

## Functions

| Function | Signature | Notes |
| --- | --- | --- |
| `parse_request` | `parse_request(raw: str) -> HttpRequest` | Parses the request line (`METHOD /path HTTP/...`) and the body after `\r\n\r\n` or `\n\n` |
| `serve_once` | `serve_once(server: HttpServer, handler: fn(HttpRequest, HttpResponse) -> void) -> void` | Accepts one connection, reads the request, then calls `handler(req, res)` |
| `serve_threaded` | `serve_threaded(server: HttpServer, handler: auto) -> void` | Accepts one connection and calls `handler(req, res)` on a new thread from `thread::spawn` |

`read_request` reads a single 4096-byte chunk. Headers are not stored on `HttpRequest`.

## Related

- [router](router.md) — `Server` route table built on `HttpServer`.
- [std::net](../net.md) — socket primitives.
- `examples/http_server.lc` — complete server example.
