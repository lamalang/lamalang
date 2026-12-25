# Foreign Functions and Native Libraries

FFI is a core language feature. Lama can import native headers and declare C-compatible functions, types, enums, and structs. Native declarations are used directly by the native backends and through a small FFI bridge in the interpreter.

## Header imports and declarations

```rust
import @c "math.h";
import @c "stdlib.h";

extern @c :: {
    fn sqrt(x: float64) -> float64;
}

extern @c fn abs(n: int32) -> int32;

extern @c "math.h" :: {
    fn cos(x: float64) -> float64;
}
```

`extern @c :: { ... }` declares functions in the body. A header path on `extern @c "header.h" :: { ... }` declares symbols from that header, and `extern @c fn name(...) -> ...;` declares a single function.

## Custom header, types, enums, and structs

```rust
extern @c "mydev.h" :: {
    type CustomDevId = int32;
    enum TestStatus : int32 {
        [0] = TEST_STATUS_OFF,
        [1] = TEST_STATUS_ON,
        [2] = TEST_STATUS_UNKNOWN
    }
    struct TestDevice {
        int32 id;
        int32 val;
        float64 scale;
    }
    fn make_device(id: int32, val: int32, scale: float64) -> TestDevice;
    fn compute_device_score(dev: TestDevice) -> int32;
}
```

Call declared functions like ordinary Lama functions:

```rust
float64 val = 144.0;
float64 root = sqrt(val);       // -> 12
int32 pos = abs(-42);           // -> 42
float64 c = cos(0.0);           // -> 1

CustomDevId my_id = 10;
TestDevice dev = make_device(my_id, 20, 2.0);
println(dev.id);                // -> 10
int32 score = compute_device_score(dev); // -> 50
```

Struct declarations in `extern @c` blocks map fields by type and layout. Use `#[repr(C)]` on Lama structs passed to or returned from C when exact C layout is required.

## Calling from `@c::` and wrapping

Functions declared in a named `extern @c "header.h" :: { ... }` block can be called through `@c::name(...)` inside the same module, and imported functions directly by name:

```rust
import @c "mylib.h";

extern @c "mylib.h" :: {
    fn window_open(w: int32, h: int32) -> int32;
}

public fn open_window(width: int32, height: int32) -> void {
    window_open(width, height);
}
```

Prefer wrapping native calls in a public Lama function so application code does not depend on raw C declarations.

- Native C runtime support lives in `src/std/clib/`.
- `package.link_flags` in `Lama.toml` passes extra linker flags or libraries; search paths live in `[paths] libraries` or the global configuration. See [Projects](../projects.md).
- Header availability, ABI compatibility, and linker names remain platform and toolchain concerns.
- Native backends (`cpp` and `c99`) compile and link the declarations with the system C/C++ toolchain (`g++` or `gcc`/`clang`).

## Pointers, strings, and structs

Pass pointers for output buffers and use `str` for C string parameters. A C header function such as:

```c
int32_t read_bytes(int32_t fd, void* buf, size_t count);
```

binds in Lama as:

```rust
extern @c "myio.h" :: {
    fn read_bytes(fd: int32, buf: auto, count: usize) -> int32;
}

char buf[] = new char[](256);
int32 n = read_bytes(fd, buf, 256);
```

`auto` parameters accept pointers or strings (`void*`/`const char*`). Structs by value work on the native backends for C-compatible layouts.

## Interpreter FFI limits

The interpreter uses a restricted FFI registry in `src/middle_end/interpreter/ffi.rs`:

- Calls support at most **6 arguments**.
- C structs by value are limited to the explicit `FfiI32I32F64 { first: i32, second: i32, third: f64 }` special cases:
  - `[I64, I64, F64]` can return that struct as `(i32, i32, f64)`;
  - passing that struct can return `I64`.
- General struct-by-value, callbacks, and variadic calls are not supported by the interpreter.
- Mixed 3-argument calls of the form `(Opaque|String, I32|I64, I32|I64) -> I32|I64` route through `ptr3_i_i!(i32, ...)`. There is no `i64`-return overload in that path, so an `i64` return value is truncated to `i32`.
- The related `ptr3_i_f` pointer path also returns `i32`.

Use the C++ or C99 backend when an FFI API needs general structs, callbacks, variadics, or full-width integer returns. `std::sql` documents a concrete workaround for constructing a statement from a pointer-valued FFI result; see [Backends & Known Limitations](../backends.md).

## Related pages

- [Backends & Known Limitations](../backends.md) — interpreter FFI limits and backend support.
- [Projects and `Lama.toml`](../projects.md) — `link_flags` and library paths.
- [Compile-Time Execution](compile-time.md) — `@dependency` and compile-time hooks.
- [Standard Library](../stdlib.md) — modules built on `@c` declarations.
