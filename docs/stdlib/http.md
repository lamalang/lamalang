# std::http

HTTP request/response types, a low-level `HttpServer`, and a router `Server`. The directory entry re-exports `std::document::*` plus the `request`, `response`, `server`, and `router` submodules. The types and functions are declared in the `http::` namespace, and the re-exports also make them available unqualified after `import std::http::*;`.

```rust
import std::http::*;
import std::html::*;
import std::fmt::*;

using http;

fn main() -> int32 {
    Server app = new Server();

    app.get("/", fn _(req: HttpRequest, res: HttpResponse) -> void {
        res.send_html(h1("Hello"));
    });

    app.listen(() -> {
        println("Listening on http://localhost:8080");
    }, 8080);
    return 0;
}
```

## Submodules

| Submodule | Import | Contents |
| --- | --- | --- |
| [request](http/request.md) | `std::http::request::*` | `HttpRequest` |
| [response](http/response.md) | `std::http::response::*` | `HttpResponse`, `WebAction`, `action(...)` |
| [server](http/server.md) | `std::http::server::*` | `HttpServer`, `parse_request`, `serve_once`, `serve_threaded` |
| [router](http/router.md) | `std::http::router::*` | `Server` |

`std::http` also re-exports `std::document::*`, so `Document`, `DocumentPayload`, `HtmlDocument`, and the document block macros are visible with the same import.

## Related

- [std::net](net.md) — sockets used by the server.
- [std::thread](thread.md) — `serve_threaded` spawns a thread per request.
- [std::html](html.md) — element builders and `HtmlDocument`.
- [Projects and `Lama.toml`](../projects.md) — `link_flags` for native web dependencies.
