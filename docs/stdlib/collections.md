# std::collections

Unified collections: `list`, `HashSet`, and `HashMap`. The directory entry re-exports the `list`, `set`, and `map` submodules and defines the `_map_` macro.

```rust
import std::collections::*;
import std::fmt::*;

fn main() -> int32 {
    list<int32> li = new list<int32>([1, 2, 3]);
    li.push(4);
    println(li);        // -> [4, 3, 2, 1]
    println(li.size()); // -> 4

    HashMap<str, int32> map = new HashMap<str, int32>();
    map.insert("a", 1);
    println(map.get("a")); // -> Some(1)

    HashSet<str> set = new HashSet<str>();
    set.add("x");
    println(set.contains("x")); // -> true
    return 0;
}
```

## Submodules

| Submodule | Import | Contents |
| --- | --- | --- |
| [list](collections/list.md) | `std::collections::list::*` | `list<T>`, `node<T>`, `list_iter<T>` |
| [map](collections/map.md) | `std::collections::map::*` | `HashMap<K, V>`, `KeyValuePair<K, V>` |
| [set](collections/set.md) | `std::collections::set::*` | `HashSet<T>` |

## `_map_` macro

`_map_<K, V>` fills an existing `HashMap` from `key : value` entries:

```rust
import std::collections::*;
import std::fmt::*;

fn main() -> int32 {
    HashMap<str, int32> scores = new HashMap<str, int32>();
    scores {
        "alice" : 90,
        "bob" : 85,
    };
    println(scores.get("alice").get_or(0)); // -> 90
    return 0;
}
```

## Related

- [Collections](../language/collections.md) — array methods and spread.
- [Map and set details](collections/map.md).
