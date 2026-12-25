# std::http::response

`HttpResponse` writes HTTP responses to a client socket, and `WebAction` describes an HTMX-targeted update.

```rust
import std::http::*;
import std::document::*;
import std::fmt::*;

using http;

fn main() -> int32 {
    Document content = @html #{
        <div id="results"><p>Found 1 item</p></div>
    };
    WebAction act = action("#results", "outerHTML", content);
    println(act.target, " ", act.swap, " ", act.render());
    // -> #results outerHTML <div id="results"><p>Found 1 item</p></div>
    return 0;
}
```

## `WebAction`

Public fields: `str target = ""`, `str swap = "outerHTML"`, `Document content` (empty `Document::Html` by default). Method `render() -> str` returns `content.as_str()`.

| Function | Signature | Notes |
| --- | --- | --- |
| `action` | `action(target: str, swap: str, content: Document) -> WebAction` | |
| `action` | `action(target: str, content: Document) -> WebAction` | `swap` defaults to `"outerHTML"` |
| `action` | `action(target: str, swap: str, content: HtmlDocument) -> WebAction` | Converts via `to_document()` |
| `action` | `action(target: str, content: HtmlDocument) -> WebAction` | `swap` defaults to `"outerHTML"` |

`send_action` writes `HX-Retarget` and `HX-Reswap` headers from `target` and `swap` when they are non-empty.

## `HttpResponse`

Public field: `int32 client_fd = -1`. Every send method does nothing when `client_fd == -1`; when it writes, it closes the socket and resets `client_fd` to `-1`.

| Method | Signature | Behavior |
| --- | --- | --- |
| `send` | `send(content: str, content_type: str := "text/plain") -> void` | Sends `200 OK` with `Content-Length` and `Connection: close` |
| `redirect` | `redirect(location: str) -> void` | Sends `302 Found` with `Location` |
| `send_u` | `send_u(content: uchar[], content_type: str := "text/html; charset=utf-8") -> void` | Converts with `io::to_utf8` and calls `send` |
| `send_html` | `send_html(doc: HtmlDocument) -> void`, `send_html(doc: Document) -> void` | `HtmlDocument`: injects the HTMX script and sends as `text/html; charset=utf-8`. `Document`: calls `send_doc` |
| `send_page` | `send_page(doc: HtmlDocument) -> void`, `send_page(doc: Document) -> void` | Injects the HTMX script and sends as `text/html; charset=utf-8` |
| `send_component` | `send_component(comp: HtmlDocument) -> void`, `send_component(comp: Document) -> void` | Sends the fragment as `text/html; charset=utf-8` without script injection |
| `send_action` | `send_action(act: WebAction) -> void` | Sends the action body with optional `HX-Retarget` and `HX-Reswap` headers |
| `send_json` | `send_json(doc: Document) -> void` | Sends as `application/json` |
| `send_doc` | `send_doc(doc: Document) -> void` | Content type by variant: `Html` → `text/html; charset=utf-8`, `Json` → `application/json`, `Toml` → `application/toml`, `Raw` → `text/plain` |

### Script injection

`send_html(HtmlDocument)` and `send_page` insert `<script src="https://unpkg.com/htmx.org@1.9.10"></script>` immediately before `</head>` when the document contains `</head>` and does not already contain the text `htmx`. Documents without `</head>` are sent unchanged.

## Related

- [std::http::request](request.md)
- [std::http::router](router.md) — handlers receive `(req: HttpRequest, res: HttpResponse)`.
- [std::document::core](../document/core.md) — `Document` variants.
