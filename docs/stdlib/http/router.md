# std::http::router

`Server` is a route table over `HttpServer` with `GET` and `POST` handlers.

```rust
import std::http::*;
import std::html::*;
import std::fmt::*;

fn main() -> int32 {
    Server app = new Server();

    app.get("/", fn _(req: HttpRequest, res: HttpResponse) -> void {
        res.send_html(h1("Lama home"));
    });

    app.post("/increment", fn _(req: HttpRequest, res: HttpResponse) -> void {
        Document partial = @html #{
            <p>Updated</p>
        };
        res.send_component(partial);
    });

    app.listen(() -> {
        println("Listening on http://localhost:8080");
    }, 8080);
    return 0;
}
```

## `Server`

Public fields: `int32 port = 8080`, `int32 max_routes = 64`, `int32 route_count = 0`, `str route_methods[64]`, `str route_paths[64]`, `Fn<(HttpRequest, HttpResponse), void> route_handlers[64]`.

| Method | Signature | Notes |
| --- | --- | --- |
| `get` | `get(path: str, h: Fn<(HttpRequest, HttpResponse), void>) -> void` | Adds a `GET` route when `route_count < max_routes` |
| `post` | `post(path: str, h: Fn<(HttpRequest, HttpResponse), void>) -> void` | Adds a `POST` route when `route_count < max_routes` |
| `dispatch` | `dispatch(req: HttpRequest, res: HttpResponse) -> bool` | Matches `http_method` and either `req.path` or `req.route_path()`; calls the first matching handler and returns `true` |
| `listen` | `listen(lmd: fn<() -> void>, p := 8080) -> void` | Binds `HttpServer(p)`, calls `lmd()`, then loops forever accepting and dispatching requests |
| `step` | `step(http_server: HttpServer) -> bool` | Accepts and dispatches one request; returns `true` when a connection was handled |

- Route limits: at most 64 routes (`max_routes`). `get` and `post` ignore registrations after the limit without an error.
- `listen` and `step` send `"404 Not Found"` with `text/plain` when `dispatch` returns `false`.
- Paths match exactly; query strings are ignored during matching.

## Related

- [server](server.md) — `HttpServer` and `serve_once`.
- [request](request.md) — `route_path()`, `query()`, and `form()`.
- [response](response.md) — `send_html`, `send_component`, `send_action`.
- `examples/htmx_counter_server.lc` — router and HTMX component example.
