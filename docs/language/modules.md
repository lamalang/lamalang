# Modules

## Imports

```rust
import std;
import std::fmt::*;
import std::http;
import probe_mod;
import probe_mod as pm;
import my_package::auth;
```

- Standard modules are imported with `std::` paths.
- `*` imports all public symbols from a module.
- An explicit `import probe_mod;` exposes qualified names only (`probe_mod::value()`). Add `using probe_mod;` to call symbols without the prefix.
- `import probe_mod as pm;` binds the module under the alias `pm` (`pm::value()`).
- `public import leaf_mod;` re-exports another module.
- The loader resolves standard modules, project files, and package modules. Standard-library lookup paths are described in [Install](../getting-started/install.md).
- Native headers use `import @c "header.h";`; see [Foreign Functions and Native Libraries](ffi.md).

## Public declarations

Declarations are private by default. Mark items intended for other modules as `public`:

```rust
public fn connect() -> void { }
public blueprint User -> { }
```

Imported code can access public functions, types, blueprints, namespaces, and macros. Private and protected implementation details stay scoped to the declaring type or module. See [Visibility](visibility.md).

## Inline module blocks

Declare a named module inline with `::`:

```rust
public math_ops :: {
    public fn multiply(a: int32, b: int32) -> int32 {
        return a * b;
    }
}

fn main() -> int32 {
    int32 result = math_ops::multiply(6, 7);
    return 0;
}
```

These block forms are different:

| Form | Meaning |
| --- | --- |
| `name :: { ... }` | Module/namespace block; members are accessed with `name::member`. |
| `@compile :: { ... }` | Compile-time namespace; members are accessed with `@compile::member`. |
| `@c :: { ... }` | Native C namespace for `extern @c` declarations; call with `@c::name(...)`. |
| `@sys :: { ... }` | Built-in system namespace (for example `@sys::exit`). |
| `name -> { ... }` | Named executable block, called like a function. |
| `name { ... }` | Bare executable block that runs immediately where it appears. |

## Namespaces and `::`

`::` is the namespace access operator. It resolves module members, namespace members, enum variants, and `impl` methods:

```rust
math_ops::multiply(6, 7);
http::serve_once(server, handler);
std::fmt::println("hello");
Status::Pending(404);
AttributeBase::get_value(this);
```

For handle-based operator dispatch, see [`::` in Handles](handles.md).

## `using`

`using` brings public symbols into the current scope:

```rust
import std::fmt::*;
import std::time::*;

using time;

using probe_mod;          // module symbols available unqualified
using probe_mod::other;   // one symbol in a local scope
```

A top-level `using time;` makes module members available throughout the file. `using probe_mod::other;` inside a function imports one symbol for that scope. The qualified name (`probe_mod::other()`) stays valid.

## Compile-time namespaces

`@compile :: { ... }` declares compile-time functions and macros callable through `@compile::name(...)`:

```rust
@compile :: {
    fn check_score(score: int32) -> int32 {
        if (score >= 90) {
            return 1;
        }
        return 0;
    }
}

int32 grade = @compile::check_score(95);
```

Compile-time namespaces are separate from regular modules. See [Compile-Time Execution](compile-time.md).

## Native and macro exports

- `import @c` and `extern @c` expose C headers and declarations; wrap them in public Lama functions for callers. See [FFI](ffi.md).
- `public macro` exports a pattern macro to importing modules (`public #[attribute(...)]` exports user attributes too; see [Attributes](attributes.md)).
- `public import` re-exports a module.

## Related pages

- [Visibility](visibility.md) — `public`/`private`/`protected` and module scoping.
- [Projects and `Lama.toml`](../projects.md) — package/module layout and dependencies.
- [Standard Library](../stdlib.md) — available `std::` modules.
- [Foreign Functions](ffi.md) — native declarations.
- [Compile-Time Execution](compile-time.md) — compile-time namespaces and evaluation.
