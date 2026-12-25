# std::html::parser

`html(input)` parses HTML text into an `HtmlNode` tree. The module also extends `HtmlDocument` with `set_slot` and `to_node`.

```rust
import std::html::*;
import std::fmt::*;

fn main() -> int32 {
    HtmlNode root = html("<div id=\"app\"><p>Hi</p></div>");
    println(root.render()); // -> <root><div id="app"><p>Hi</p></div></root>

    Document slot_doc = @html #{ <p>{{name}}</p> };
    HtmlNode slot_root = html(slot_doc.as_str());
    slot_root.set_slot("name", "Lama");
    println(slot_root.render()); // -> <root><p>Lama</p></root>

    HtmlDocument page;
    page.content = slot_doc.as_str();
    page.set_slot("name", "Lama");
    println(page.render()); // -> <p>Lama</p>
    return 0;
}
```

## `html(input: str) -> HtmlNode`

Returns a synthetic root node with `tag = "root"`; the parsed top-level nodes are its children. The parser handles:

- Elements with quoted or unquoted attributes, nested children of the same tag, and closing tags.
- Void elements (`area`, `base`, `br`, `col`, `embed`, `hr`, `img`, `input`, `link`, `meta`, `param`, `source`, `track`, `wbr`) and tags closed with `/>`.
- Comments (`<!-- ... -->`), text nodes, and `{{ slot_name }}` slots (whitespace inside the braces is ignored).

Top-level render output includes the synthetic root: `html("<p>hi</p>").render()` returns `<root><p>hi</p></root>`.

## `HtmlDocument` extensions

| Member | Signature | Notes |
| --- | --- | --- |
| `set_slot` | `set_slot(name: str, val: str) -> void` | Parses `content` with `html()`, sets the slot value, and stores the rendered result back in `content` |
| `to_node` | `to_node() -> HtmlNode` | Returns `html(content)` |

## Related

- [node](node.md) — `HtmlNode` and `Attribute`.
- [std::document::htmldoc](../document/htmldoc.md) — `HtmlDocument`.
