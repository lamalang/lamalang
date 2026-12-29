# Structs and Objects

Lama uses structs, blueprints, `impl` blocks, and `handle` blocks. There is no `class` keyword.

## Structs and construction

```rust
struct User -> {
    public -> {
        int32 id = 0;
        str username = "";
    }
}

impl User -> {
    fn init(id: int32, name: str) -> User {
        this.id = id;
        this.username = name;
        return this;
    }
}

User u = new User(1, "Ada");
```

- `struct Name -> { ... }` declares fields, visibility blocks, static blocks, and handles.
- A function named `init` in an `impl` block constructs the value; `init` returns `this`.
- Constructors can be overloaded by parameter list. Both `Pair(6, 7)` and `new Pair(8, 9)` construct values; `new` produces a pointer.
- A value can also be declared without `init`, for example `Vault v;`, and its fields are default-initialized.
- A free function named `init` is unrelated to constructors and stays callable.

`this` refers to the receiver inside `init`, regular methods, and handle functions:

```rust
struct Counter -> {
    public -> {
        int32 count = 0;
    }
}

impl Counter -> {
    fn inc() -> void {
        this.count += 1;
    }
}

Counter c;
c.inc();          // regular instance method: call with `.`
println(c.count); // -> 1
```

A method that uses `this` is an instance method and is called on a value with `.`. A method that does not use `this` is an associated function and is called as `Type::name(...)`:

```rust
blueprint Point -> {
    int32 x;
    int32 y;
}

impl Point -> {
    fn make() -> int32 {
        return 42;          // no this: associated function
    }
    fn sum() -> int32 {
        return this.x + this.y; // uses this: instance method
    }
}

int32 m = Point::make(); // -> 42
Point p;
p.x = 7;
p.y = 35;
println(p.sum());        // -> 42
```

## Visibility

Struct fields and methods use `public`, `private`, or `protected`, inline or in blocks:

```rust
struct Vault -> {
    public int32 code = 0;
    private int32 secret = 0;
    protected int32 internal_id = 0;

    public -> {
        int32 shown = 0;
    }
    private -> {
        int32 hidden = 0;
    }
    protected -> {
        int32 sub_code = 0;
    }
}
```

`private` members are accessible inside the type's own methods; `protected` members are accessible in extended types; `public` members are accessible to callers. See [Visibility](visibility.md) for the full rules and diagnostics.

## Methods and `handle` blocks

Regular methods are declared in `impl` or visibility blocks and called with `.`. Lifecycle and operator behavior are declared in `handle -> { ... }` and called directly with `-.`:

```rust
struct CustomPrinter -> {
    public -> {
        str name = "Lama";
    }
    handle -> {
        fn display() -> str {
            return "CustomPrinter:" + this.name;
        }
    }
}

CustomPrinter p = new CustomPrinter();
str text = p-.display(); // -> CustomPrinter:Lama
```

Calling a handle function directly with `.` is rejected on the built-in handle dispatch path; regular methods use `.`. The full list of handles and their operators is on [Handles](handles.md) and [Operators](operators.md).

## Inheritance and extension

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

- `#[extend(Parent)]` lowers the parent's fields and methods into the child at compile time.
- `#[override]` marks a method that replaces a parent implementation; replacing an inherited method without it is an error.
- The parent implementation can be called explicitly as `super.method()`, which binds `this` implicitly. Passing an explicit receiver to a base call is rejected.
- `#[abstract]` methods must be implemented by every extending struct.
- `#[sealed]` forbids overriding a method.
- `#[instance]` marks an instance-scoped helper.
- Parent fields are laid out first in the lowered representation.

See [Attributes](attributes.md) for every supported attribute.

## Static blocks

Associated functions can be grouped in a `static { ... }` block inside a struct or `impl`, or in an `impl static for Type` block. See [Blueprints & Impl](blueprints.md#static-blocks).

## Blueprints

Data shapes with defaults, aggregate literals, generics, and share hooks use `blueprint`. See [Blueprints & Impl](blueprints.md).

## Reflection helpers

`typeof(value)` returns a compile-time type value with query methods:

```rust
int32 n = 42;
bool prim = typeof(n).primitive();
bool printable = typeof(n).printable();
int32 d = int32.default();
bool hasDisplay = typeof(obj).has_handle("display");
bool hasField = typeof(obj).has_field("val");
```

Queries include `primitive()`, `printable()`, `copyable()`, `castable()`, `castable_to(type)`, `panicable()`, `has_handle("name")`, `has_field("name")`, `size()`, `default()`, `undefined()`, `runtime()`, and `comptime()`. The `type<T>` compile-time helper also exposes `add_field`, `prepend_body`, `append_body`, `add_attr`, `remove_attr`, and related mutation methods.

## Related pages

- [Blueprints & Impl](blueprints.md) — blueprint declarations, `impl` blocks, constructors, static blocks, and share hooks.
- [Visibility](visibility.md) — `public`/`private`/`protected` rules.
- [Handles](handles.md) — all handle names and call syntax.
- [Attributes](attributes.md) — `#[extend]`, `#[override]`, and the rest.
- [Operators](operators.md) — handle-based operator dispatch.
- [Memory and Ownership](memory.md) — `new`, `del`, drop, and smart pointers.
- [Errors](errors.md) — panic-capable types.
