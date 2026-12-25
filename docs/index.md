---
layout: home
title: Lama
titleTemplate: false
hero:
  name: Lama
  text: A statically typed language that compiles to native code
  tagline: "Pattern macros, compile-time hooks, explicit ownership, native FFI, and optional reactive web helpers."
  image:
    src: /assets/hero-llama.jpg
    alt: Geometric ivory and amber llama head on a dark slate grid
  actions:
    - theme: brand
      text: Quickstart
      link: /getting-started/quickstart
    - theme: alt
      text: Install
      link: /getting-started/install
    - theme: alt
      text: Language Reference
      link: /language-guide
features:
  - title: Pattern macros
    details: Shape-matched compile-time rules generate declarations, statements, and expressions.
  - title: Compile-time hooks
    details: Inspect the active backend, configuration, and compiler flags while expanding code.
  - title: Explicit memory model
    details: Raw pointers, address references, ref/mutRef/unique wrappers, and handle-based drop/display.
  - title: Native FFI
    details: Call C functions through extern declarations with explicit type and limit rules.
---

## First program

```rust
import std::fmt::*;

fn main() -> int32 {
    println("Hello from Lama!");
    return 0;
}
```

Run it directly with the interpreter:

```bash
lama run hello.lc -b interpreter
```

Or create a project with `lama new hello -y`, then run and build it with the default manifest backend (`cpp`). See [Quickstart](getting-started/quickstart.md) for the full project workflow.

## Documentation map

- [Install](getting-started/install.md) — platform downloads, compiler prerequisites, and installation checks.
- [Quickstart](getting-started/quickstart.md) — a complete first project with `Lama.toml`.
- [CLI reference](getting-started/cli.md) — subcommands, flags, and backend selection.
- [Language Guide](language-guide.md) — syntax, types, operators, strings, lambdas, objects, blueprints, handles, attributes, enums, pattern matching, visibility, modules, errors, ownership, macros, and FFI.
- [Standard Library](stdlib.md) — modules in `src/std/` with API lists.
- [Document, HTML & HTTP](stdlib/document.md) — `@html`, `Document`, `HtmlDocument`, `Server`, and HTMX helpers.
- [Backends & Known Limitations](backends.md) — feature status for interpreter, C99, C++, and Cranelift.
- [Release Notes](release-notes.md) — highlights for `0.1.6-s3nsnf`.
