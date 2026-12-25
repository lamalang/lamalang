# std::html

HTML parsing, a small DOM, HTMX attribute conversion, and element builders. The directory entry re-exports `node`, `parser`, and `htmx`. `std::document` provides `HtmlDocument`.

```rust
import std::html::*;
import std::fmt::*;

fn main() -> int32 {
    HtmlDocument title = h1("Lama");
    HtmlDocument body = p("Running on Lama.");
    HtmlDocument page = card("Title", body);
    println(page.render());
    // -> <div class="card"><h2>Title</h2><p>Running on Lama.</p></div>

    HtmlNode root = html("<div id=\"app\"><p>Hi</p></div>");
    println(root.render()); // -> <root><div id="app"><p>Hi</p></div></root>
    return 0;
}
```

## Submodules

| Submodule | Import | Contents |
| --- | --- | --- |
| [node](html/node.md) | `std::html::node::*` | `Attribute`, `HtmlNode`, `to_htmx()` |
| [parser](html/parser.md) | `std::html::parser::*` | `html(input)`, `HtmlDocument::set_slot`, `HtmlDocument::to_node` |
| [htmx](html/htmx.md) | `std::html::htmx::*` | `htmx(...)`, `to_htmx(...)`, element builders `h1`..`card` |

## Related

- [std::document::htmldoc](document/htmldoc.md) — `HtmlDocument`.
- [std::document::core](document/core.md) — `@html` blocks and FastReact attribute rewriting.
- [std::http](http.md) — serving HTML responses.
