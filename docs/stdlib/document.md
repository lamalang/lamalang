# std::document

Unified document model. The directory entry re-exports `core`, `htmldoc`, and `jsondoc`, so `import std::document::*;` exposes `Document`, `DocumentPayload`, `HtmlDocument`, `JsonDocument`, and the document block macros.

```rust
import std::document::*;
import std::fmt::*;

fn main() -> int32 {
    Document page = @html #{
        <div class="user-card">
            <h1>Welcome Lama</h1>
        </div>
    };
    println(page.render()); // -> <div class="user-card"><h1>Welcome Lama</h1></div>
    return 0;
}
```

## Submodules

| Submodule | Import | Contents |
| --- | --- | --- |
| [core](document/core.md) | `std::document::core::*` | `DocumentPayload`, `Document`, `@html`/`@json`/`@toml`/`@xml`/`@dependency` blocks |
| [htmldoc](document/htmldoc.md) | `std::document::htmldoc::*` | `HtmlDocument` |
| [jsondoc](document/jsondoc.md) | `std::document::jsondoc::*` | `JsonDocument` |

Document blocks are compile-time macros built on the sealed `_ffi_scope_` macro in `document/core.lc`. The scanner recognizes `@f{...}` as a template token, but the current document expansion path preserves that text literally; use explicit content in examples until interpolation is implemented end to end. Nested document blocks should likewise be treated as source text rather than runtime interpolation.

## Dynamic variant selection

Use the typed constructors `Document::Html(payload)`, `Document::Json(payload)`, and `Document::Toml(payload)`. Dynamic `Document["..."]` selection is not portable across the current interpreter/C++ code generators; do not use it for new code.

## Related

- [Compile-Time Execution](../language/compile-time.md) — document blocks expand at compile time.
- [Macros](../language/macros.md)
- [std::html](html.md) — HTML parser and builders.
- [std::http](http.md) — serving `Document` values.
