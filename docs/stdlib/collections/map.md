# std::collections::map

`HashMap<K, V>` and its `KeyValuePair<K, V>` entry type.

```rust
import std::collections::*;
import std::fmt::*;

fn main() -> int32 {
    HashMap<str, int32> map = new HashMap<str, int32>();
    map.insert("a", 1);
    map.insert("a", 2); // overwrites the existing entry
    println(map.contains_key("a")); // -> true
    println(map.size());            // -> 1

    match (map["a"]) -> {
        Some(v) => { println(v); }  // -> 2
        None => { println("missing"); }
    }

    println(map.remove("a"));       // -> true
    return 0;
}
```

## `HashMap<K, V>`

Private fields: `entries: list<KeyValuePair<K, V>>`, `count: usize`. Constructor: `HashMap<K, V>()`. The map is an association list over `list<KeyValuePair<K, V>>`, so lookups are linear.

| Member | Signature | Notes |
| --- | --- | --- |
| `insert` | `insert(key: K, value: V) -> void` | Updates the value when the key exists, otherwise appends a new entry |
| `get` | `get(key: K) -> Option<V>` | |
| `contains_key` | `contains_key(key: K) -> bool` | |
| `remove` | `remove(key: K) -> bool` | Returns `false` when the key is absent |
| `size` | `size() -> usize` | |
| `is_empty` | `is_empty() -> bool` | |
| `drop` | `drop() -> void` | Deletes the internal list |
| `display` | `display() -> char[]` | Returns the entries list as text |
| `index_access` | `index_access(key: K) -> Option<V>` | Same as `get(key)`, used by `map[key]` |

## `KeyValuePair<K, V>`

Public fields: `key: K`, `value: V`. Constructor: `KeyValuePair<K, V>(k: K, v: V)`.

| Member | Signature |
| --- | --- |
| `get_key` | `get_key() -> K` |
| `get_value` | `get_value() -> V` |
| `set_value` | `set_value(v: V) -> void` |
| `as_str` | `as_str() -> str` — `{ key : value }` |
| `display` | `display() -> char[]` — returns `as_str()` |

## Related

- [std::collections](../collections.md) — the `_map_` macro fills a map from `key : value` entries.
- [list](list.md)
