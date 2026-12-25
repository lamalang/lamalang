# std::range

Range constructors for integers, characters, and floats, plus `..` infix macros.

```rust
import std::range::*;
import std::fmt::*;

fn main() -> int32 {
    println(range(1, 5));          // -> [1, 2, 3, 4]
    println(range(0, 10, 2));      // -> [0, 2, 4, 6, 8]
    println(range('a', 'e'));      // -> abcde
    println(range('a', 'e', 2));   // -> ace
    println(range(0.0, 1.0, 0.5).len); // -> 2
    println(0..4);                 // -> [0, 1, 2, 3]
    return 0;
}
```

## Functions

| Function | Signature | Bounds |
| --- | --- | --- |
| `range` | `range(start: int, end: int) -> int[]` | `end` excluded; empty when `end <= start` |
| `range` | `range(start: int, end: int, step: int) -> int[]` | `end` excluded; empty when `step <= 0` or `end < start` |
| `range` | `range(start: char, end: char) -> char[]` | `end` **included** |
| `range` | `range(start: char, end: char, step: int) -> char[]` | `end` included; `step` is a character count |
| `range` | `range(start: float64, end: float64) -> float64[]` | `end` excluded; step `1.0` |
| `range` | `range(start: float64, end: float64, step: float64) -> float64[]` | `end` excluded; empty when `step <= 0.0` |

`int` is an alias for `int32`. Character ranges loop while `c <= end`, so `range('a', 'e')` returns five characters.

## Macros

`..` expands to `range(start, end)`: `start..end` calls the overload for the operand types (`int`, `char`, or `float64`).

```rust
for x in 0..5 {
    print(x, " ");
}
// -> 0 1 2 3 4
```

The macros are declared as `_range_` in `src/std/range.lc`.

## Related

- [Control Flow](../language/control-flow.md) — `for` loops.
- [Collections](../language/collections.md)
