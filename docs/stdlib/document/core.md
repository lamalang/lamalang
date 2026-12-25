# std::document::core

`DocumentPayload`, the `Document` enum, and the document block macros.

```rust
import std::document::*;
import std::fmt::*;

fn main() -> int32 {
    int32 count = 7;

    Document page = @html #{
        <div class="user-card">
            <h1>Welcome Lama</h1>
            <p>Notifications: 7</p>
        </div>
    };

    println(page.render());
    // -> <div class="user-card"><h1>Welcome Lama</h1><p>Notifications: 7</p></div>
    return 0;
}
```

## Document blocks

| Block | Result | Notes |
| --- | --- | --- |
| `@html #{ ... }` | `Document::Html` | Content runs through `@compile::transform_fastreact_html`, which rewrites FastReact attributes |
| `@json #{ ... }` | `Document::Json` | Block text is the JSON content; `@f{...}` substitutes values |
| `@toml #{ ... }` | `Document::Toml` | Block text is the TOML content |
| `@xml #{ ... }` | `Document::Raw` | `"xml"` is not a registered key, so the document falls back to `Raw`; `name` is `".xml"` |
| `@dependency #{ ... }` | none | Records the block text at compile time through `@compile::insert_dependency`; emits no runtime value |

Each document variant stores a `DocumentPayload` with `name` set to `"." + <kind>`. `@f{expression}` embeds a Lama expression at compile time. Use `@html #{ ... }` with the `#`; nested blocks are allowed inside `@f{ ... }`.

### FastReact attributes in `@html` blocks

| Authoring attribute | Rendered attribute |
| --- | --- |
| `onclick="/route"` | `hx-post="/route"` |
| `onsubmit="/route"` | `hx-post="/route"` |
| `target="#id"` | `hx-target="#id"` (`_blank`, `_self`, `_top`, and `_parent` are left unchanged) |
| `swap="outerHTML"` | `hx-swap="outerHTML"` |
| `swap="append"` | `hx-swap="beforeend"` |
| `swap="prepend"` | `hx-swap="afterbegin"` |
| `live="300ms"` | `hx-trigger="keyup changed delay:300ms"` |
| `live="true"` | `hx-trigger="keyup changed delay:300ms"` |
| `live="blur"` | `hx-trigger="blur"` |
| `live="change"` | `hx-trigger="change"` |

## `DocumentPayload`

Blueprint fields: `char name[]`, `char content[]`, `Time created`, `Time updated`.

| Member | Signature |
| --- | --- |
| `get_name` | `get_name() -> str` |
| `set_name` | `set_name(n: str) -> void` |
| `get_content` | `get_content() -> str` |
| `set_content` | `set_content(c: str) -> void` |
| `as_str` | `as_str() -> str` — returns `content` |
| `len` | `len() -> usize` — length of `content` |
| `display` | handle `display() -> str` — returns `content` |

## `Document`

String-keyed enum: `["html"] = Html(DocumentPayload)`, `["json"] = Json(DocumentPayload)`, default `("raw") = Raw(DocumentPayload)`, `["toml"] = Toml(DocumentPayload)`.

```rust
import std::document::*;
import std::time::*;

fn main() -> int32 {
    DocumentPayload payload;
    payload.name = "page.html";
    payload.content = "<h1>Hello</h1>";
    payload.created = Time::now();
    payload.updated = Time::now();

    Document doc = Document::Html(payload);
    println(doc.render()); // -> <h1>Hello</h1>

    Document raw = Document["unknown"](payload); // falls back to Raw
    return 0;
}
```

| Member | Signature |
| --- | --- |
| `as_str` | `as_str() -> str` — payload content |
| `get_content` | `get_content() -> str` — returns `as_str()` |
| `get_name` | `get_name() -> str` — payload name |
| `get_payload` | `get_payload() -> DocumentPayload` |
| `render` | `render() -> str` — returns `as_str()` |
| `display` | handle `display() -> str` — returns `as_str()` |

## `_ffi_scope_` macro

```rust
public #[sealed] macro _ffi_scope_ @[scope_kind : str]#{inner : TokenStream} -> { ... }
```

`scope_kind` selects the block behavior: `"dependency"` records a compile-time dependency and returns `in {}`; `"html"` transforms the content and builds an HTML document; other kinds build a document from raw text. `@f{...}` is currently preserved literally by document expansion. The macro is sealed; see [Attributes](../../language/attributes.md) for `#[sealed]`.

## Related

- [Document overview](../document.md)
- [HtmlDocument](htmldoc.md), [JsonDocument](jsondoc.md)
- [Compile-Time Execution](../../language/compile-time.md)
