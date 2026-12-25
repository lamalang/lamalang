# Syntax

## Program entry point

A program defines `main`:

```rust
import std::fmt::*;

fn main() -> int32 {
    println("Hello from Lama!");
    return 0;
}
```

`main` can also return `void`. Imports load modules; `*` imports all public symbols, and `using name;` brings a module's symbols into scope (for example `using http;`). A function annotated `#[run(name)]` or `#[test]` can be selected with `lama run <name>`.

## Comments and statements

```rust
// Line comment
/* Block comment */

int32 count = 1;
count += 1;
```

Statements end with `;`. Blocks use `{ ... }`. Expressions can appear as statements, and the last expression in an inline `if` block can produce a value.

## Variables and constants

```rust
int32 typed = 10;
auto inferred = 20;          // `auto` is a declaration keyword
inferred2 := 42;             // concise inferred declaration
const answer := 100;
int32 uninitialized = undefined;
int32 a, b;
```

- `auto name = value;` infers the type from the initializer.
- `name := value;` also infers the type.
- `const name := value;` declares a constant.
- `undefined` marks a value that must be assigned before use.
- `auto` is a keyword, not a type name; there is no `any` type.
- Destructuring supports multiple declarations:

```rust
int32 (x, y, z) = 10, 20, 30;
```

Tuple and struct destructuring are covered under [Types](types.md) and [Objects](objects.md).

## Expressions and operators

```rust
int32 sum = 1 + 2 * 3;
bool ok = (sum >= 5) && !false;
int32 shifted = 1 << 4;
int32 converted = 3.5 as int32;
str label = ok ? "yes" : "no";
```

Operators include arithmetic, comparison, logical, bitwise, shifts, assignment and compound assignment, `as` casts, and `? :` ternary expressions. See [Operators](operators.md) for the complete list and handle-based operator overloading.

## Control flow at a glance

```rust
if (sum > 10) {
    println("large");
} else if (sum > 5) {
    println("medium");
} else {
    println("small");
}

for (int32 i = 0; i < 3; i += 1) {
    println(i);
}
```

Inline expressions, postfix `if`, loops, and `match` are covered in [Control Flow](control-flow.md).

## Blocks and executable blocks

Ordinary blocks limit scope:

```rust
{
    int32 inner = 5;
}
```

A named executable block runs code and can return a value. It is called like a function:

```rust
vars_blk -> int32 {
    int32 x = 41;
    return x + 1;
};

fn main() -> int32 {
    println(vars_blk()); // -> 42
    return 0;
}
```

Module blocks use `::` instead: `math_ops :: { ... }`. See [Modules](modules.md).

## Structure of documentation

- [Declarations](declarations.md) — functions, structs, blueprints, impls, visibility.
- [Types](types.md) — primitive and composite types.
- [Functions](functions.md) — parameters, defaults, generics, lambdas.
- [Objects](objects.md) — methods, handles, inheritance.
- [Enums](enums.md) — enums and pattern matching.
- [State Machines](state-machines.md) — function-local labeled transitions.
- [Handles](handles.md) and [Attributes](attributes.md).
- [Macros](macros.md) and [Compile-Time Execution](compile-time.md).
