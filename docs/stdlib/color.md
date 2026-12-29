# std::color

ANSI TrueColor terminal colors. The module is pure Lama with **no imports**, so it runs on the interpreter, C++ and C99 backends. It exports a `public struct Color` with `handle display`, so passing a color to `print` / `println` emits its escape sequence automatically.

```rust
import std::fmt::*;
import std::color::*;

fn main() -> int32 {
    println(Color::RED, "error text", Color::RESET);
    println(new Color(255, 128, 0), "custom", Color::RESET);
    println(Color::GREEN.paint("ok"));
    return 0;
}
```

`std::fmt` does not re-export `std::color`, so a program that only writes `import std::fmt::*;` can still declare its own `struct Color`.

## `struct Color`

Fields: `uint8 r`, `uint8 g`, `uint8 b`, and `bool is_reset`. `RESET` has `is_reset = true`, which keeps it distinct from `BLACK` (`0, 0, 0`).

| Member | Result |
| --- | --- |
| `Color::RESET` | `\x1b[0m` |
| `Color::BLACK`, `RED`, `GREEN`, `YELLOW`, `BLUE`, `MAGENTA`, `CYAN`, `WHITE` | RGB TrueColor codes: `\x1b[38;2;r;g;bm` |
| `Color(r, g, b)` / `new Color(r, g, b)` | Constructs an RGB color with `is_reset = false` |
| `color.to_ansi()` | `\x1b[0m` when `is_reset`, else `\x1b[38;2;r;g;bm` |
| `color.paint(text)` | `color.to_ansi() + text + Color::RESET.to_ansi()` |
| `handle display` | Returns `this.to_ansi()`, so `print` / `println` colorize automatically |

The constants are also reachable with dot access (`Color.RED`). The implementation writes the ANSI escapes directly with `"\x1b["` string literals (`\xNN` escapes are supported by the lexer and emitted safely by C++/C99). `println` concatenates its arguments directly with no separator, so `println(Color::RED, "error", Color::RESET)` writes `\x1b[38;2;255;0;0merror\x1b[0m` plus a newline. `typeof(Color::RED).has_handle("display")` reports `true` on all three backends.

`eprint` and `eprintln` write red error text with a trailing reset to stderr. ANSI output for `eprint` is disabled when `NO_COLOR` is set to a non-empty value. On Windows the console runtime enables `ENABLE_VIRTUAL_TERMINAL_PROCESSING` for stdout and stderr.

## Related

- [Standard Library overview](../stdlib.md)
- [std::fmt::print](fmt/print.md)
