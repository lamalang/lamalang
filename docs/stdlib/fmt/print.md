# std::fmt::print

Console output and input functions.

```rust
import std::fmt::print::*;

fn main() -> int32 {
    print("value: ", 42);   // no trailing newline
    println(" done");
    eprintln("to stderr");

    str name = input("Name: ");
    println("Hello, ", name);
    return 0;
}
```

## API

| Function | Signature | Notes |
| --- | --- | --- |
| `print` | `print<...T>(...args: ...T) -> void` | Writes all arguments without a newline |
| `println` | `println<...T>(...args: ...T) -> void` | Writes all arguments and a newline |
| `eprint` | `eprint<...T>(...args: ...T) -> void` | Same as `print` to stderr |
| `eprintln` | `eprintln<...T>(...args: ...T) -> void` | Same as `println` to stderr |
| `input` | `input(prompt := "") -> char[]` | Reads one line from stdin |

Printability is checked at compile time: every argument must satisfy `typeof(arg).printable()`. A non-printable argument fails compilation with `Error("Argument type is not printable")` (or `"Argument type is not printable: <type>"` for `println`/`eprintln`).

On native backends, output goes through `@c` helpers declared from `clib/fmt.h`. In compile-time evaluation and in the interpreter, the functions use the `@compile::print` / `@compile::print_line` intrinsics.

`eprint` and `eprintln` always write to stderr and wrap the message in ANSI red (`\x1b[31m` ... `\x1b[0m`) across the interpreter, C++ and C99 backends. Setting `NO_COLOR` to a non-empty value disables the color escape codes while keeping stderr output. On Windows, `clib/fmt.h` enables `ENABLE_VIRTUAL_TERMINAL_PROCESSING` on the stdout/stderr console handles so the escape codes render in PowerShell, cmd and Windows Terminal.

## Related

- [std::fmt](../fmt.md)
- [convert](convert.md) — `numberfy` and `stringify`.
