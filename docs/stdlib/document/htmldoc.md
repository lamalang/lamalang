# std::document::htmldoc

`HtmlDocument` holds rendered HTML content. The `std::html` module adds slot and node helpers through an extension `impl`.

```rust
import std::document::*;
import std::html::*;
import std::fmt::*;

fn main() -> int32 {
    HtmlDocument title = h1("Lama Web Engine");
    println(title.render()); // -> <h1>Lama Web Engine</h1>

    HtmlDocument card_doc = card("Title", p("Running on Lama."));
    println(card_doc.render());
    // -> <div class="card"><h2>Title</h2><p>Running on Lama.</p></div>

    Document doc = title.to_document();
    println(doc.get_name()); // -> index.html
    return 0;
}
```

## `HtmlDocument`

Public fields: `char content[]`, `bool is_htmx`. Create a value with `HtmlDocument doc;` or `new HtmlDocument()`, or get one from an element builder in [std::html::htmx](../html/htmx.md).

| Member | Signature | Notes |
| --- | --- | --- |
| `render` | `render() -> str` | Returns `content` |
| `as_str` | `as_str() -> str` | Returns `content` |
| `get_content` | `get_content() -> str` | Returns `content` |
| `set_content` | `set_content(c: str) -> void` | Replaces `content` |
| `to_document` | `to_document(name: str := "index.html") -> Document` | Wraps the content in `Document::Html` with current `created`/`updated` times |
| `display` | handle `display() -> str` | Returns `content` |

## Extensions from `std::html::parser`

| Member | Signature | Notes |
| --- | --- | --- |
| `set_slot` | `set_slot(name: str, val: str) -> void` | Parses the content into an `HtmlNode`, fills `{{name}}` slots, and re-renders `content` |
| `to_node` | `to_node() -> HtmlNode` | Parses `content` with `html(...)` |

## Related

- [Document overview](../document.md)
- [std::html::node](../html/node.md) — `HtmlNode`
- [std::html::htmx](../html/htmx.md) — element builders that return `HtmlDocument`
