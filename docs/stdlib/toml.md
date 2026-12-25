# std::toml

Pure-Lama TOML parser and document model.

```rust
import std::toml::*;
import std::fmt::*;

fn main() -> int32 {
    TomlDocument doc = toml("[package]\nname = \"demo\"\nversion = \"0.1.0\"\n");
    println(doc.get("name")); // -> demo
    println(doc.get_in_section("package", "version")); // -> 0.1.0

    TomlDocument pkg = doc.select("package");
    pkg.set("license", "MIT");
    return 0;
}
```

## `toml(input: str) -> TomlDocument`

Parses `[section]` headers, `key = value` lines, and `#` comment lines. Keys, values, and section names are trimmed; matching surrounding single or double quotes are removed from values. Values are stored as text. Nested tables, arrays, inline tables, and multi-line strings are not interpreted.

## `TomlEntry`

Blueprint fields: `char key[]`, `char value[]`, `char section[]`.

## `TomlDocument`

Blueprint fields: `char raw[]`, `TomlEntry entries[]`.

| Member | Signature | Notes |
| --- | --- | --- |
| `get` | `get(k: str) -> str` | First entry with key `k` in any section; `""` when absent |
| `get_in_section` | `get_in_section(sec: str, k: str) -> str` | Entry with key `k` in section `sec`; `""` when absent |
| `select` | `select(sec: str) -> TomlDocument` | New document with the entries of section `sec`; `raw` is `""` |
| `set` | `set(k: str, v: str) -> void` | Updates an existing entry named `k` (in any section) or appends one in section `""` |
| `as_str` | `as_str() -> str` | Returns `raw` |
| `render` | `render() -> str` | Returns `raw` when non-empty; otherwise builds `key = "value"` lines from `entries`, with a `[section]` header before each entry that has a section |
| `display` | handle `display() -> str` | Returns `as_str()` |

## Compile-time TOML

`@compile::toml(path: str)` is a compile-time service. Its `select(section)` returns an array of matching entry lines as `str`. See [Compile-Time Execution](../language/compile-time.md).

## Related

- [Projects and `Lama.toml`](../projects.md) — manifest format.
- [std::document::core](document/core.md) — `@toml #{ ... }` document blocks.
