# Lambdas

A lambda is an anonymous function value. Declare it with `|params| expression` or with an anonymous `fn _` block. Lambdas can be stored in variables, passed to functions, and used with array helpers such as `map`.

## Pipe lambdas

Declare a typed lambda variable with a signature after `lambda`:

```rust
lambda<(int32, int32) -> int32> add = |x: int32, y: int32| x + y;
int32 sum = add(15, 25); // -> 40
```

The argument list is required, but the `-> ReturnType` part is optional and is inferred from the lambda body or the declared target type:

```rust
lambda<(int32, int32)> multiply = |x: int32, y: int32| x * y;
int32 product = multiply(4, 5); // -> 20

lambda<(int32)> inc = |x: int32| x + 1;
println(inc(4)); // -> 5
```

Bare `lambda` (without `<(...)>` or `(...)`) is rejected; specify the parameter list. Variadic markers (`...`) are not supported inside `lambda`/`fn` type annotations and are rejected with a diagnostic; function declarations keep the regular `...name: T` variadic parameter syntax.

When the target type is known, parameter types can be omitted:

```rust
lambda<(int32, int32) -> int32> inferred = |x, y| x + y;
int32 total = inferred(100, 200); // -> 300
```

A lambda needs a type for each parameter, either written directly or supplied by a typed target signature. A lambda with neither is a compile error.

## `Fn<...>` types

`Fn<(ParamTypes), ReturnType>` names a function value type. It works as a variable type, as a direct parameter type, and under `ref<...>` for callbacks:

```rust
fn apply_op(x: int32, y: int32, op: ref<Fn<(int32, int32), int32>>) -> int32 {
    return op(x, y);
}

lambda<(int32, int32) -> int32> add = |x: int32, y: int32| x + y;
int32 result = apply_op(10, 5, add); // -> 15
```

```rust
Fn<(int32), int32> dbl = |x: int32| x * 2;
println(dbl(21)); // -> 42

Fn<(int32)> optional_ret = &add_two; // return inferred from add_two
```

Lowercase `fn((ParamTypes))` works as a parameter type with an optional `-> ReturnType`, for example `fn apply(f: fn(int32), v: int32) -> int32`. The return type is inferred from the callback's use in the body, the passed function/lambda, or the target declaration. Bare `fn` without a parameter list is rejected.

Call a function value with `(...)`. Callable `ref`/`mutRef` wrappers also forward calls and expose the `call` handle (`op-.call(x, y)`); see [Handles](handles.md#lifecycle-conversion-and-ownership-handles).

## Anonymous `fn _` lambdas

A block lambda uses `fn _` with a parameter list and a return type:

```rust
auto run_cb = fn _(v: int32) -> int32 {
    return v + 1;
};

println(run_cb(41)); // -> 42
```

The same form works inline as a callback. A wildcard `_` can replace an unused parameter:

```rust
http::serve_once(server, fn _(req: HttpRequest, res: HttpResponse) -> void {
    res.send("ok");
});

auto doubled = fn(_, b: int32) -> int32 {
    return b * 2;
};
```

## Closures and captures

A lambda can read locals from the enclosing function:

```rust
fn main() -> int32 {
    int32 base = 10;
    lambda<(int32) -> int32> add_base = |x: int32| x + base;
    println(add_base(5)); // -> 15
    return 0;
}
```

Captured locals work in the interpreter and C++ backends. The C99 backend does not support captured locals and rejects the generated code with an undeclared-identifier error.

## Lambdas in helpers

Array and collection helpers accept lambdas:

```rust
int32 arr[] = [1, 2, 3];
arr.map(|x: int32| x * 2);
println(arr[0], arr[1], arr[2]); // -> 246
```

`std::collections` and `std::http` accept lambdas for iteration recipes and request handlers.

## Related pages

- [Functions](functions.md) — declarations, defaults, overloading, generics, and variadics.
- [Handles](handles.md) — `call`, `deref`, and callable wrappers.
- [Collections](collections.md) — array helpers that accept lambdas.
