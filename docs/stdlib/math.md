# std::math

Numeric functions. On the interpreter and during compile-time evaluation, calls use `@compile::` intrinsics; on native backends they call helpers from `clib/math.c`.

```rust
import std::math::*;
import std::fmt::*;

fn main() -> int32 {
    println(sqrt(144.0)); // -> 12
    println(pow(2.0, 8.0)); // -> 256
    println(floor(2.7));    // -> 2
    println(ceil(2.1));     // -> 3
    println(square(7));     // -> 49
    println(square(2.5));   // -> 6.25
    println(abs(-42));      // -> 42
    return 0;
}
```

## API

| Function | Signature | Notes |
| --- | --- | --- |
| `sqrt` | `sqrt(x: float64) -> float64` | |
| `pow` | `pow(base: float64, exp: float64) -> float64` | |
| `sin` | `sin(x: float64) -> float64` | |
| `cos` | `cos(x: float64) -> float64` | |
| `tan` | `tan(x: float64) -> float64` | |
| `floor` | `floor(x: float64) -> float64` | |
| `ceil` | `ceil(x: float64) -> float64` | |
| `square` | `square(x: int32) -> int32`, `square(x: int64) -> int64`, `square(x: usize) -> usize`, `square(x: uint32) -> uint32`, `square(x: float32) -> float32`, `square(x: float64) -> float64` | `x * x` |
| `abs` | `abs(x: int64) -> int64`, `abs(x: uint64) -> uint64`, `abs(x: uint32) -> uint32`, `abs(x: float32) -> float32`, `abs(x: float64) -> float64` | No `abs(int32)` overload; `int32` arguments resolve to C `abs` on C/C++ backends |

The `float64` functions accept integer arguments and convert them to `float64`.

## Related

- [Operators](../language/operators.md)
- [Types](../language/types.md) — numeric types.
