# Blueprints and Impl

A blueprint declares a data shape with field defaults, generic parameters, and optional share hooks. It supports aggregate literals and `impl` blocks. `struct` is the other data declaration form; see [Structs & Objects](objects.md).

## Blueprint declarations

Both `blueprint Name = { ... }` and `blueprint Name -> { ... }` are valid:

```rust
blueprint PointBp = {
    x := 100;
    int32 y;
}

PointBp p = PointBp {
    y: 200;
};

// p.x -> 100, p.y -> 200
```

- Fields can be explicitly typed (`int32 y;`) or inferred from a default (`x := 100;`).
- Field initializers accept `=` or `:` and separate with `,` or `;`:

```rust
blueprint InnerPayload = {
    int32 code;
    str message;
}

InnerPayload payload = InnerPayload { code = 200, message = "Success" };
```

- A value can also be declared without an initializer (`PointBp p;`); its fields are default-initialized.

## Generic blueprints

```rust
blueprint Box<T> -> {
    T* value = undefined;
}
```

The standard library uses blueprints for `Option`, `Result`, `HtmlNode`, `HtmlDocument`, `pointer<T>`, `ref<T>`, `mutRef<T>`, and `unique<T>`.

## `impl` blocks

Attach methods to a blueprint (or struct or enum variant) with `impl Type -> { ... }`:

```rust
blueprint CounterBp -> {
    int32 count = 0;
}

impl CounterBp -> {
    fn inc() -> void {
        this.count += 1;
    }
    fn get() -> int32 {
        return this.count;
    }
}

CounterBp c;
c.inc();
println(c.get()); // -> 1
```

- A method that uses `this` is an instance method and is called with `.`.
- A method that does not use `this` is an associated function and is called with `Type::name(...)`:

```rust
impl Point -> {
    fn make() -> int32 {
        return 42;
    }
    fn get_x() -> int32 {
        return this.x;
    }
}

int32 m = Point::make(); // -> 42
Point p;
p.x = 7;
println(p.get_x());      // -> 7
```

- Constructor functions are named `init`, use `this`, and return the type:

```rust
struct Pair -> {
    public -> {
        int32 left = 0;
        int32 right = 0;
    }
}

impl Pair -> {
    fn init(left: int32) -> Pair {
        this.left = left;
        this.right = 0;
        return this;
    }
    fn init(left: int32, right: int32) -> Pair {
        this.left = left;
        this.right = right;
        return this;
    }
}

Pair single = Pair(6);          // init(left)
Pair pair = Pair(6, 7);         // init(left, right)
Pair* heap_pair = new Pair(8, 9);
```

`init` overloads select by argument list. `new Pair(...)` and the direct `Pair(...)` call both construct values; `new` produces a pointer. A free function named `init` is unrelated to constructors and remains callable.

- Operator and lifecycle functions live in a `handle -> { ... }` block and are called with `-.` or dispatched by the language. See [Handles](handles.md).

## Static blocks

Associated functions can be grouped in a `static { ... }` block inside a struct, blueprint, or `impl`, or in an `impl static for Type` block:

```rust
struct StaticDemo {
    int32 val;

    static {
        fn compute(a: int32, b: int32) -> int32 {
            return a + b;
        }
    }
}

impl StaticDemo {
    static {
        fn multiply(a: int32, b: int32) -> int32 {
            return a * b;
        }
    }
}

impl static for StaticDemo {
    fn greet() -> str {
        return "Static block works!";
    }
}

int32 sum = StaticDemo::compute(10, 20);   // -> 30
int32 prod = StaticDemo::multiply(5, 6);   // -> 30
str msg = StaticDemo::greet();              // -> Static block works!
```

## Share hooks

A blueprint can declare a field-level `share` hook that runs with the source and destination values available as `this` and `other`:

```rust
blueprint ShareCell -> {
    int32 owners = 0;
}

impl ShareCell -> {
    handle -> {
        fn share() -> void {
            this.owners = this.owners + 1;
        }
    }
}

blueprint UniqueTracker<T> -> {
    T* ptr = undefined;
    ShareCell* cell = undefined;
    int32 sync_count = 0;
    share cell if (this.ptr == other.ptr) {
        this.sync_count = this.sync_count + 1;
    }
}

fn main() -> int32 {
    int32 val = 42;
    UniqueTracker<int32> u1 = &val;
    UniqueTracker<int32> u2 = u1;
    println("u1 sync: ", u1.sync_count); // -> u1 sync: 0
    println("u2 sync: ", u2.sync_count); // -> u2 sync: 1
    return 0;
}
```

The `share cell` hook names the shared cell field (`ShareCell` in this example) and runs the guarded block when the two tracked pointers are equal.

## Blueprints vs structs

| Form | Use for |
| --- | --- |
| `blueprint Name = { ... }` / `blueprint Name -> { ... }` | Data shapes with field defaults, aggregate literals, generics, and share hooks. |
| `struct Name -> { ... }` | Types with visibility blocks, `#[extend]` inheritance, handles, and `init` constructors. |

Both forms accept `impl` blocks, static blocks, and handle blocks. See [Structs & Objects](objects.md), [Attributes](attributes.md), and [Visibility](visibility.md).
