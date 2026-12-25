# std::html::htmx

HTMX conversion helpers and element builders that return `HtmlDocument`.

```rust
import std::html::*;
import std::fmt::*;

fn main() -> int32 {
    HtmlDocument title = h1("Lama Web Engine");
    println(title.render()); // -> <h1>Lama Web Engine</h1>

    HtmlDocument btn = button("Like Post", "/api/like", "btn btn-primary");
    println(btn.render()); // -> <button class="btn btn-primary" onclick="/api/like">Like Post</button>

    HtmlDocument email = input_tag("email", "user_email", "you@domain.com");
    println(email.render()); // -> <input type="email" name="user_email" placeholder="you@domain.com" />
    return 0;
}
```

## Conversion functions

| Function | Signature | Notes |
| --- | --- | --- |
| `to_htmx` | `to_htmx(doc: HtmlDocument) -> HtmlDocument` | Parses `doc` content, applies `HtmlNode::to_htmx()`, stores the rendered result, and sets `is_htmx = true` |
| `htmx` | `htmx(doc: HtmlDocument) -> HtmlDocument` | Alias for `to_htmx(doc)` |
| `htmx` | `htmx(node: HtmlNode) -> HtmlNode` | Calls `node.to_htmx()` |
| `htmx` | `htmx(content: str) -> str` | Returns `html(content).to_htmx().render()` |

Attribute rules are listed in [`HtmlNode::to_htmx()`](node.md).

## Element builders

All builders return `HtmlDocument`.

| Function | Signature | Output |
| --- | --- | --- |
| `h1` | `h1(text: str) -> HtmlDocument` | `<h1>text</h1>` |
| `h2` | `h2(text: str) -> HtmlDocument` | `<h2>text</h2>` |
| `h3` | `h3(text: str) -> HtmlDocument` | `<h3>text</h3>` |
| `p` | `p(text: str := "") -> HtmlDocument` | `<p>text</p>` |
| `span` | `span(text: str := "") -> HtmlDocument` | `<span>text</span>` |
| `div` | `div(text: str := "") -> HtmlDocument` | `<div>text</div>` |
| `div` | `div(child_doc: HtmlDocument) -> HtmlDocument` | `<div>child.render()</div>` |
| `button` | `button(btn_text: str := "Button", on_click: str := "", class_name: str := "") -> HtmlDocument` | Adds `class` and `onclick` attributes when non-empty |
| `a` | `a(link_text: str, target_href: str, class_name: str := "") -> HtmlDocument` | Adds `href` when non-empty and `class` when non-empty |
| `input_tag` | `input_tag(input_type: str := "text", input_name: str := "", placeholder_text: str := "") -> HtmlDocument` | Emits `<input ... />` with non-empty attributes |
| `card` | `card(title_text: str, body_doc: HtmlDocument, class_name: str := "card") -> HtmlDocument` | `<div class="..."><h2>title</h2>body</div>` |

## Related

- [node](node.md)
- [std::document::htmldoc](../document/htmldoc.md)
- [std::http::response](../http/response.md) — sends HTML and injects the HTMX script tag.
