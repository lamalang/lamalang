# Functions

## Function declarations

```rust
fn add(a: int32, b: int32) -> int32 {
    return a + b;
}

fn greet(name: str) -> void {
    println("Hello, ", name);
}
```

An omitted return type means `void`. Every `return` value must match the declared return type; missing returns on non-void paths are compile-time errors.

A function can be forward-declared with a body-less prototype and defined later in the same module. Prototype parameters may be named or unnamed:

```rust
fn add(a: int32, b: int32) -> int32;
fn mul(int32, int32) -> int32;

fn add(a: int32, b: int32) -> int32 {
    return a + b;
}
fn mul(x: int32, y: int32) -> int32 {
    return x * y;
}
```

## Default parameters

Lama has three default-parameter forms. Use the explicit typed form first.

### 1. Explicit typed default (preferred)

```rust
fn test(a: int32, b: int32 = 10) -> int32 {
    return a + b;
}

test(5);    // -> 15
test(5, 20); // -> 25
```

The default is checked against the declared parameter type.

### 2. Inferred default with `:=`

```rust
fn inferred(a: int32, b := 20) -> int32 {
    return a + b;
}

inferred(1);    // -> 21
inferred(1, 2); // -> 3
```

The type of `b` is inferred from the default value.

### 3. Casted default with `as`

```rust
fn casted(a: int32, b := 10 as int64) -> int64 {
    return a + b;
}

casted(1);    // -> 11
casted(1, 2); // -> 3
```

The cast fixes the inferred parameter type.

Defaults also work on `init` and methods, and generic parameters can have default types:

```rust
struct Counter -> {
    public -> {
        int32 n;
    }
}

impl Counter -> {
    fn init(n: int32 = 100) -> Counter {
        this.n = n;
        return this;
    }
    fn bump(k: int32 = 1) -> int32 {
        this.n = this.n + k;
        return this.n;
    }
}

fn make<T = int32>(v: T) -> T {
    return v;
}
```

## Grouped parameters

Parameters with the same type can share one annotation by grouping their names:

```rust
fn test_grouped((a, b): int32, c: float) -> int32 {
    println("a = ", a, ", b = ", b, ", c = ", c);
    return a + b;
}

fn test_grouped_defaults((x, y) := 10 as int8, z: int32 := 5) -> int32 {
    return x + y + z; // -> 25
}
```

## Variadic parameters

### Homogeneous variadics

`...name: T` accepts zero or more arguments of type `T`. The parameter is a typed array inside the function:

```rust
fn sum(...nums: int32) -> int32 {
    int32 total = 0;
    for (n in nums) {
        total += n;
    }
    if (nums.len > 0) {
        total += nums[0];
    }
    return total;
}

fn count_chars(...chars: char) -> int32 {
    return chars.len;
}

sum();                // -> 0
sum(1, 2, 3, 4);      // -> 11
int32 values[] = [5, 6];
sum(...values);       // -> 16 (spread into the variadic)
count_chars(..."hey"); // -> 3 (string spread)
```

### Heterogeneous variadics

`...args: ...T` with a generic parameter accepts arguments of different types. Each argument keeps its own type and can be inspected with `typeof(arg)`:

```rust
fn print_args<...T>(...args: ...T) -> void {
    for arg in args {
        println(arg);
    }
}

fn count_args<...T>(...args: ...T) -> int32 {
    int32 count = 0;
    for _arg in args {
        count += 1;
    }
    return count;
}

count_args(12, "hello", true); // -> 3
print_args("text", 7, false);  // prints text, 7, false
```

A variadic parameter can be forwarded with spread, for example `count_args(...args)`.

## Overloading

Multiple functions with the same name and different parameter types are resolved at compile time:

```rust
fn square(x: int32) -> int32 { return x * x; }
fn square(x: int64) -> int64 { return x * x; }
fn square(x: float64) -> float64 { return x * x; }
```

The standard library uses this pattern, for example in `std::math::square` and `std::math::abs`. Overload resolution does not use runtime values.

## Generics

```rust
fn identity<T>(value: T) -> T {
    return value;
}
```

Generic parameters are supplied at the call site through type inference or explicit arguments. Standard examples include `cast<Target, Source>`, `rand<T>`, and `Result<T, E = char[]>`.

Return types can be computed with type expressions:

```rust
fn echo_num(n: int32) -> typeof(n) {
    return n;
}
```

## Return tuples and destructuring

A function can return a tuple with labels. Callers destructure it or access fields:

```rust
fn divide(x: int32, y: int32) -> (res: int32, ok: bool) {
    if (y == 0) {
        return (0, false);
    }
    return (x / y, true);
}

fn main() -> int32 {
    (res, ok) := divide(10, 2);
    println(res, " ", ok); // -> 5 true

    r := divide(10, 0);
    println(r.res, " ", r.ok); // -> 0 false
    return 0;
}
```

There is no dedicated `tuple` type yet. Tuples are deserialized on use by destructuring or labeled field access, and tuple return values can be returned and unpacked. Tuples are **not supported as function parameters**: a tuple-typed parameter fails in the interpreter, and the C99 backend rejects passing tuple values as arguments. Pass separate parameters or a struct instead.

## Lambdas

Lambdas, `Fn<...>` types, closures, and anonymous `fn _` functions have a dedicated page: [Lambdas](lambdas.md).

## Methods and `init`

Lama has no `class` or `method` keyword. Methods are functions declared inside `impl Type -> { ... }` or inside a struct's `handle`/visibility blocks.

- A function named `init` constructs the value. `init` uses `this` and returns `this`.
- Regular instance methods also use `this` and are called with `.`, for example `c.bump(5)`.
- Functions that do not use `this` are associated functions and are called with `Type::name(...)`.
- Operator and lifecycle functions live in `handle -> { ... }` and are called directly with `-.`, or dispatched by the language for operators such as `+`, `==`, `[]`, and `drop`.

See [Structs & Objects](objects.md), [Blueprints & Impl](blueprints.md), [Handles](handles.md), and [Operators](operators.md).
