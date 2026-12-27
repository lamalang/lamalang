# std::fmt::convert

String-to-number and number-to-string conversion helpers.

```rust
import std::fmt::convert::*;

fn main() -> int32 {
    int32 hex = numberfy("0x1F");        // 31
    int32 neg_bin = numberfy("-0B1111"); // -15
    float64 f = numberfy("3.14");        // 3.14

    str bin = stringify(10, 2, 8);       // "00001010"
    str hx = stringify(-1, 16, 4);       // "FFFF"
    str dec = stringify(-42, 10, 0);     // "-42"
    return 0;
}
```

## API

| Function | Signature | Behavior |
| --- | --- | --- |
| `numberfy` | `numberfy(s: char[]) -> number` | Parses signed decimal, `0x`/`0X` hex, `0b`/`0B` binary, and `#`/`#hex` hex strings. Accepts one decimal point. Throws `Error` on empty input, a lone sign, bad digits, or multiple decimal points. |
| `stringify` | `stringify(value: int32, base: int32, width: int32) -> str` | Converts to base `2`, `10`, or `16`. Other bases panic with `Error`. A `width` larger than the output pads with leading `'0'` characters. Negative binary and hex values are normalized to 16-bit two's complement (`value + 65536`); decimal values get a leading `'-'`. |

`numberfy` returns the `number` type, so assign to `int32`, `int64`, or `float64` as needed.

## Related

- [std::fmt](../fmt.md)
- [Strings](../../language/strings.md) — `char[]` helpers such as `to_hex` and `to_bin`.
