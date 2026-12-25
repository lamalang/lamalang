# std::fmt

Formatted console I/O and value conversion. The directory entry re-exports `print` and `convert`, so `import std::fmt::*;` makes `println`, `numberfy`, and `stringify` available directly.

```rust
import std::fmt::*;

fn main() -> int32 {
    println("answer: ", 42);
    eprintln("to stderr");
    str hex = stringify(255, 16, 4);
    println(hex); // -> 00FF
    return 0;
}
```

## Submodules

| Submodule | Import | Contents |
| --- | --- | --- |
| [print](fmt/print.md) | `std::fmt::print::*` | `print`, `println`, `eprint`, `eprintln`, `input` |
| [convert](fmt/convert.md) | `std::fmt::convert::*` | `numberfy`, `stringify` |

`import std::fmt;` loads the module without glob names; use `fmt::println(...)` or `using fmt;` to call unqualified.
