# Quickstart

## 1. Create a project

```bash
lama new hello -y
cd hello
```

The scaffold creates:

```text
hello/
  Lama.toml
  .gitignore
  src/
    main.lc
  packages/
```

`Lama.toml` declares a binary project with the C++ backend by default:

```toml
[package]
name = "hello"
version = "0.1.0"
type = "bin"
main = "src/main.lc"
license = "MIT"
backend = "cpp"

[scripts]

[dependencies]

[paths]
packages = "packages"
libraries = []
```

## 2. Write the first program

Put this program in `src/main.lc`:

```rust
import std::fmt::*;

fn main() -> int32 {
    println("Hello from Lama!");
    return 0;
}
```

## 3. Run it

Run with the interpreter, without compiling native code:

```bash
lama run src/main.lc -b interpreter
```

Run from the project root without `-b`. In a scaffolded project the manifest selects `backend = "cpp"`, so this compiles with `g++` and then runs the binary:

```bash
lama run
```

Outside a project, `lama run hello.lc -b interpreter` is the explicit interpreter command. If no manifest backend is set, no backend is passed, and no output path is requested, `lama run` selects the interpreter and can fall back to C99 for unsupported features.

## 4. Compile

Build using the manifest backend (`cpp`):

```bash
lama build
```

Build explicitly with the C99 backend:

```bash
lama build -b c99
```

Artifacts are written under the project's `build/` directory. On Windows the executable is `build/hello.exe`.

Backend-specific options such as `--emit-cpp`/`--cpp-only` are accepted only for C/C++ backends. See [CLI reference](cli.md) for every parsed option.

## 5. Next steps

- [Language Guide](../language-guide.md) — start with [Syntax](../language/syntax.md) and [Types](../language/types.md).
- [Projects](../projects.md) — `Lama.toml`, dependencies, and scripts.
- [Backends & Known Limitations](../backends.md) — feature status for interpreter, C99, C++, and Cranelift.
- [CLI reference](cli.md) — all subcommands and flags.
