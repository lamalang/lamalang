# std::html::node

`Attribute` and `HtmlNode`, the node type produced by the HTML parser and used for rendering and HTMX attribute conversion.

```rust
import std::html::*;
import std::fmt::*;

fn main() -> int32 {
    HtmlNode root = html("<button onclick=\"/save\" target=\"#panel\" swap=\"append\">Save</button>");
    println(root.to_htmx().render());
    // -> <root><button hx-post="/save" hx-target="#panel" hx-swap="beforeend">Save</button></root>
    return 0;
}
```

## `Attribute`

Blueprint fields: `char key[]`, `char value[]`.

## `HtmlNode`

Blueprint fields: `char tag[]`, `Attribute attrs[]`, `HtmlNode children[]`, `char text[]`, `char slot_name[]`, `char slot_val[]`, `bool is_slot`, `bool is_text`, `bool is_comment`, `bool is_self_closing`.

| Member | Signature | Notes |
| --- | --- | --- |
| `add_child` | `add_child(child: HtmlNode) -> void` | Appends to `children` |
| `add_attr` | `add_attr(k: str, v: str) -> void` | Appends an `Attribute` |
| `get_attr` | `get_attr(k: str) -> str` | Returns the first match, or `""` |
| `set_slot` | `set_slot(name: str, val: str) -> void` | Sets `slot_val` on matching slot nodes and recurses into children |
| `to_htmx` | `to_htmx() -> HtmlNode` | Returns a copy with FastReact attributes rewritten |
| `render` | `render() -> str` | Comments as `<!--text-->`; slots as `slot_val` or a brace-delimited placeholder when empty; text nodes as `text`; elements as `<tag attrs>children</tag>` or `<tag attrs />` when self-closing |
| `display` | handle `display() -> str` | Returns `render()` |

### `to_htmx()` attribute rules

- `onclick` and `onsubmit` become `hx-post`.
- `target` becomes `hx-target`, except when its value is `_blank`, `_self`, `_top`, or `_parent`.
- `swap` becomes `hx-swap`; `append` becomes `beforeend` and `prepend` becomes `afterbegin`.
- `live` becomes `hx-trigger`; `blur` and `change` keep their value, `true` becomes `keyup changed delay:300ms`, and any other value becomes `keyup changed delay:<value>`.

The compile-time `@html` rewrite uses the same mapping; see [std::document::core](../document/core.md).

## Related

- [parser](parser.md) — builds `HtmlNode` trees with `html(input)`.
- [htmx](htmx.md) — element builders and `htmx(...)` helpers.
