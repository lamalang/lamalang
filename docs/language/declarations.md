# Declarations

## Variables and constants

```rust
int32 value = 10;
auto inferred = 20;          // `auto` is a declaration keyword, not a type
inferred2 := 30;             // concise inferred declaration
const str greeting = "hello";
int32 uninitialized = undefined;
```

- `auto` infers the variable type from the initializer.
- `:=` is the shorthand inferred declaration.
- `const` declares a constant.
- `undefined` marks a value that must be assigned before use.

## Functions

```rust
fn add(a: int32, b: int32) -> int32 {
    return a + b;
}

fn log_message(text: str) {
    println(text);
}
```

An omitted return type means `void`. Parameters can have defaults written as `b: int32 = 10` (preferred), `b := 20`, or `b := 10 as int64`. See [Functions](functions.md) for all default forms, overloads, generics, and lambdas.

## Structs

Structs declare fields, methods, and handles:

```rust
struct Point -> {
    public -> {
        int32 x = 0;
        int32 y = 0;
    }

    handle -> {
        fn display() -> char[] {
            return "(" + this.x + ", " + this.y + ")";
        }
    }
}

Point p = new Point();
p.x = 10;
```

A constructor is an `impl` function named `init`:

```rust
struct User -> {
    public -> {
        str username = "";
    }
}

impl User -> {
    fn init(name: str) -> User {
        this.username = name;
        return this;
    }
}
```

## Blueprints

A blueprint is a data/shape declaration used for aggregate literals and struct-like values. Blueprints can have defaults, generic parameters, and `share` hooks. Both `blueprint Name -> { ... }` and `blueprint Name = { ... }` forms are valid.

```rust
blueprint PointBp = {
    int32 x = 100;
    int32 y;
}

PointBp p = PointBp {
    y: 200;
};

// p.x -> 100, p.y -> 200
```

## Methods via `impl`

Methods can be declared inside a struct's `handle`/visibility blocks or added with `impl`:

```rust
struct Counter -> {
    public -> {
        int32 value = 0;
    }
}

impl Counter -> {
    fn increment() -> void {
        this.value += 1;
    }
}
```

`this` refers to the receiver. Handle methods (`display`, `drop`, operators) belong inside `handle -> { ... }`; see [Handles](handles.md) and [Objects](objects.md).

## Visibility

Members and modules group visibility in blocks:

```rust
struct Account -> {
    private -> {
        int32 pin = 0;
    }
    public -> {
        int32 balance = 0;
    }
    protected -> {
        int32 audit_count = 0;
    }
}
```

`public`, `private`, and `protected` can also be applied inline to individual declarations. Top-level modules can be marked public, for example `public math_ops :: { ... }`. See [Modules](modules.md).

## Inheritance and extension

Use `#[extend(Parent)]` on a struct and `#[override]` on methods that replace inherited behavior:

```rust
struct Animal -> {
}

impl Animal -> {
    fn speak() -> str {
        return "Animal sound";
    }
}

#[extend(Animal)]
struct Dog -> {
}

impl Dog -> {
    #[override]
    fn speak() -> str {
        return "Woof!";
    }
}
```

`Dog` inherits the parent's shape while `speak` overrides the implementation. See [Attributes](attributes.md) for `#[abstract]`, `#[sealed]`, and `#[instance]`.

## Enums, modules, and attributes

- `enum Name { ... }` or `enum Name -> { ... }`: see [Enums](enums.md).
- `module_name :: { ... }`: see [Modules](modules.md).
- `@compile :: { ... }`: compile-time declarations; see [Compile-Time Execution](compile-time.md).
- `#[...]` attributes are attached before declarations; see [Attributes](attributes.md).

## Constants and top-level declarations

Top-level variables, functions, structs, blueprints, enums, modules, `impl` blocks, and `handle` blocks are allowed. Top-level executable statements belong inside `main`, a named executable block, or a compile-time block.
