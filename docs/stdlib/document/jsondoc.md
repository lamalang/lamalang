# std::document::jsondoc

`JsonDocument` holds JSON text and supports a simple key lookup through `[]`.

```rust
import std::document::*;
import std::fmt::*;

fn main() -> int32 {
    JsonDocument doc;
    doc.content = "{\"name\":\"Lama\",\"count\":3}";

    println(doc["name"]);  // -> Lama
    println(doc["count"]); // -> 3
    println(doc.is_htmx);  // -> false

    Document d = doc.to_document();
    println(d.get_name()); // -> data.json
    return 0;
}
```

## `JsonDocument`

Public fields: `char content[]`, `bool is_htmx`.

| Member | Signature | Notes |
| --- | --- | --- |
| `as_str` | `as_str() -> str` | Returns `content` |
| `get_content` | `get_content() -> str` | Returns `content` |
| `set_content` | `set_content(c: str) -> void` | Replaces `content` |
| `to_document` | `to_document(name: str := "data.json") -> Document` | Wraps the content in `Document::Json` with current `created`/`updated` times |
| `display` | handle `display() -> str` | Returns `content` |
| `index_access` | handle `index_access(key: str) -> str` | Finds the first `"key"` in `content`, skips whitespace and `:`, and returns the following string body or bare token. Returns `""` for an empty document or a missing key. |

`[]` is a text scan, not a full JSON parser: it returns every value as `str`, does not convert types, and does not unescape string contents.

## Related

- [Document overview](../document.md)
- [JsonDocument from `@json`](core.md) — `@json #{ ... }` produces a `Document::Json` value.
