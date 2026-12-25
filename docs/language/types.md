# Types

## Primitive types

| Category | Types |
| --- | --- |
| Signed integers | `int8`, `int16`, `int32` (`int`), `int64`, `int128` |
| Unsigned integers | `uint8` (`byte`), `uint16`, `uint32` (`uint`), `uint64`, `uint128` |
| Pointer-sized integers | `isize`, `usize` |
| Floating point | `float32` (`float`), `float64`, `float128` |
| Text and characters | `char`, `uchar`, `str`, `ustr` |
| Other | `bool`, `void` |

`byte` is an alias for `uint8`, `int` for `int32`, `uint` for `uint32`, and `float` for `float32`. The native backends support 8/16/32/64-bit integers and 32/64-bit floats; 128-bit types are recognized by the parser but are backend-dependent.

## `auto`, inference, and `undefined`

`auto` is a declaration keyword, not a type name. Use it with an initializer to infer the variable type:

```rust
auto count = 10;      // count is int32
auto ratio = 2.5;     // ratio is float64
auto name = "Lama";   // name is str
```

`:=` is the concise type-inference form:

```rust
inferred := 42;
```

There is no `any` type and no `auto` type. You cannot write `auto x;` without an initializer, or use `auto` as a parameter, field, or return type.

`undefined` is a value for uninitialized state, not a type:

```rust
int32 x = undefined;
x = 5;
```

There is no general `null` literal. Use `undefined` for uninitialized fields and wrapper state; check pointers and wrappers through their contents (`if (p.ptr)`).

Other special type names include `unknown`, `object`, `number`/`num`, and type-level `type`. `number` and `number::int32` are super-types; a `number` value can hold an integer or floating value.

## Pointers, addresses, and references

```rust
int32 value = 42;
int32* raw = &value;
ref<int32> read_ref = &value;
mutRef<int32> write_ref = &value;
```

- `T*` is a raw pointer.
- `T&` (or `&T` in type position) is an address type.
- `ref<T>`, `mutRef<T>`, `unique<T>`, and `pointer<T>` are standard-library wrappers from `std::types::collections::pointers`.

Use `&value` to take an address and `*ptr` to dereference. See [Memory and Ownership](memory.md).

## Arrays and slices

```rust
int32 numbers[] = [10, 20, 30]; // dynamically sized
int32 fixed[3] = [1, 2, 3];     // fixed size
```

- Arrays have `.len`, `is_empty()`, `first()`, `last()`, `contains(...)`, `slice(...)`, `sort(...)`, `reverse()`, `map(...)`, and other helpers. See [Collections](collections.md).
- Element-wise casts work for array conversions, for example `float64 floats[] = numbers as float64;`.
- Spread syntax builds new arrays: `int32 all[] = [1, ...numbers, 5];`.

## Strings

`str` is the primary string type; `char[]` is also used for string buffers and error messages. `uchar` and `ustr` represent wide/Unicode code units. String literals use double quotes, character literals use single quotes.

```rust
str message = "Hello";
char letter = 'L';
char buffer[] = "text";
```

## Tuples

```rust
int32 (x, y) = 10, 20;
auto result = (42, true);
(r, ok) := divide(10, 2);
```

Tuple syntax carries ordered values and labels in type position: `(res: int32, ok: bool)`. There is no dedicated `tuple` type yet. Tuples are destructured on use or read through labeled fields (`result.res`).

Tuples work as return values, local values, and destructuring patterns. They are **not supported as function parameters**. See [Functions](functions.md#return-tuples-and-destructuring).

## Function and lambda types

Two forms are used:

```rust
lambda<(int32, int32) -> int32> add = |x: int32, y: int32| x + y;

fn apply(x: int32, op: ref<Fn<(int32, int32), int32>>) -> int32 {
    return op(x, 1);
}
```

`lambda<(args) -> ret>` is used for lambda variables; `Fn<(args), ret>` is used as a function type, often behind `ref<...>` when passing a callable.

## Option and Result

`Option<T>` and `Result<T, E = char[]>` live in `std::types`:

```rust
Option<int32> maybe = Some(42);
Result<int32> ok = Ok(10);
Result<int32> error = Err("failed");
```

They are non-throwing tagged values. Extract their contents with `get()`, `get_err()`, `get_or(...)`, or `unwrap_or(...)`; see [Errors and Results](errors.md).

## Generic types

Types and functions can be generic. Standard examples include `list<int32>`, `ref<int32>`, `mutRef<int32>`, `unique<Tracked>`, `Option<int32>`, and `Result<int32, int32>`. Generic parameters can have defaults, as in `Result<T, E = char[]>` and `struct Boxed<T, Tag = int32>`. See [Functions](functions.md) and [Objects](objects.md).

## Casts and validation

`expr as Type` performs an explicit cast; `numberfy("123")` converts numeric strings in the standard library. A type mismatch is a compile-time error.
