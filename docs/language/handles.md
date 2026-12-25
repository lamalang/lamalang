# Handles

A **handle** is a function declared inside a type's `handle -> { ... }` block. Handles give a type behavior for operators, lifecycle events, iteration, and access. Call a handle directly with the handle access operator `-.`:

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
println(p-.display()); // -> CustomPrinter:Lama
```

Regular methods declared in `impl` or visibility blocks use `.` (for example `p.regular_method()`). Handle functions use `-.`. Many handles are also dispatched automatically by the language, for example `p + q` calls `add`, `p[0]` calls `index_access`, and `println(p)` calls `display`.

`this` refers to the receiver inside every handle. A handle may be named with a `$` sigil alias where listed below (for example `$display` instead of `display`).

## Access and assignment handles

| Handle | Dispatched by | Example |
| --- | --- | --- |
| `index_access(index)` | `value[index]` | `nums[0]`, `probe[2]` |
| `property_access(prop)` | `.` on a proxy type | `proxy.code` |
| `handle_access(prop)` | `-.` access on a proxy type | `proxy-.code` |
| `namespace_access(prop)` | `::` access on a proxy type | `proxy::code` |
| `arrow(prop)` | `->` read access, and `->` reassignment | `b -> 100` calls `arrow` |
| `arrow_assign(v)` | `->` in a declaration | `AssignBox b -> 42;` |
| `fat_arrow(prop)` | `=>` access on a proxy type | `proxy=>code` |
| `equal(v)` | `=` reassignment | `b = 200` calls `equal` |
| `equal_assign(v)` | `=` in a declaration | `AssignBox b = 50;` |

```rust
struct AssignBox -> {
    public -> {
        int32 val = 0;
        str log = "";
    }
    handle -> {
        fn arrow_assign(v: int32) -> void {
            this.val = v;
            this.log = "arrow_assign:" + v;
        }
        fn arrow(v: int32) -> void {
            this.val = v;
            this.log = "arrow:" + v;
        }
        fn equal_assign(v: int32) -> void {
            this.val = v;
            this.log = "equal_assign:" + v;
        }
        fn equal(v: int32) -> void {
            this.val = v;
            this.log = "equal:" + v;
        }
    }
}

fn main() -> int32 {
    AssignBox b1 -> 42; // calls arrow_assign
    b1 -> 100;          // calls arrow
    AssignBox b2 = 50;  // calls equal_assign
    b2 = 200;           // calls equal
    println(b1.log, " ", b2.log); // -> arrow:100 equal:200
    return 0;
}
```

`index_access` gives a type subscript behavior:

```rust
struct IndexProbe -> {
    public -> {
        int32 bias = 0;
    }
    handle -> {
        fn index_access(index: int32) -> int32 {
            return this.bias + index;
        }
    }
}

IndexProbe probe = IndexProbe { bias: 40 };
println(probe[2]); // -> 42
```

Access handles receive a `MemberType` (`name`, `ty`) and return `unknown*` (or the pointed value). They can also be written through:

```rust
blueprint InnerPayload = {
    int32 code;
    str message;
}

blueprint AccessOverload = {
    InnerPayload* ptr = undefined;
}

impl AccessOverload {
    handle -> {
        fn property_access(prop: MemberType) -> unknown* {
            return @compile::access(this.ptr, prop);
        }
        fn handle_access(prop: MemberType) -> unknown* {
            return @compile::access(this.ptr, prop);
        }
        fn namespace_access(prop: MemberType) -> unknown* {
            return @compile::access(this.ptr, prop);
        }
        fn arrow(prop: MemberType) -> unknown* {
            return @compile::access(this.ptr, prop);
        }
        fn fat_arrow(prop: MemberType) -> unknown* {
            return @compile::access(this.ptr, prop);
        }
    }
}

InnerPayload payload = InnerPayload { code = 200, message = "Success" };
AccessOverload proxy = AccessOverload { ptr = &payload };

println(proxy.code);      // -> 200  (property_access)
println(proxy-.code);     // -> 200  (handle_access)
println(proxy::code);     // -> 200  (namespace_access)
println(proxy->code);     // -> 200  (arrow)
println(proxy=>code);     // -> 200  (fat_arrow)

proxy->code = 300;        // writes through arrow
proxy=>code = 400;        // writes through fat_arrow
proxy-.code = 500;        // writes through handle_access
proxy::code = 600;        // writes through namespace_access
proxy.code = 700;         // writes through property_access

println(proxy.get_code());   // method call through property_access
println(proxy->get_code());  // method call through arrow
```

## Arithmetic, comparison, and bitwise handles

| Handle | Operator |
| --- | --- |
| `add(other)` | `+` |
| `sub(other)` | `-` |
| `mul(other)` | `*` |
| `div(other)` | `/` |
| `mod(other)` | `%` |
| `add_reassign(v)` | `+=` |
| `sub_reassign(v)` | `-=` |
| `mul_reassign(v)` | `*=` |
| `div_reassign(v)` | `/=` |
| `mod_reassign(v)` | `%=` |
| `negate()` | unary `-` |
| `not()` | `!` |
| `increment()` / `pre_increment()` | `++` |
| `decrement()` / `pre_decrement()` | `--` |
| `shift_left(v)` | `<<` |
| `shift_right(v)` | `>>` |
| `caret(v)` | `^` |
| `and(v)` / `or(v)` | `&&` / `\|\|` (names exist in the handle table; `and`/`or` are keywords and cannot be declared as function names) |
| `equal(other)` | `==` on value assignment |
| `partial_equal(other)` | `==` on values without total equality |
| `not_equal(other)` | `!=` |
| `greater_than(other)` | `>` |
| `less_than(other)` | `<` |
| `greater_than_equal(other)` | `>=` |
| `less_than_equal(other)` | `<=` |

`partial_equal` and `not_equal` can both be implemented; `==` dispatches to `partial_equal` when present. The `add_reassign` family falls back to the matching binary handle when no reassign handle exists.

Comparison operators dispatch to the declared handles and return their actual results:

```rust
struct Gate -> {
    public -> {
        int32 v = 0;
    }
    handle -> {
        fn not_equal(other: Gate) -> bool {
            return this.v < other.v;
        }
        fn partial_equal(other: Gate) -> bool {
            return this.v == other.v;
        }
        fn less_than(other: Gate) -> bool {
            return this.v > other.v; // deliberately inverted
        }
        fn greater_than_equal(other: Gate) -> bool {
            return this.v <= other.v;
        }
    }
}

Gate a = Gate { v: 1 };
Gate b = Gate { v: 2 };
println(a != b); // -> true  (not_equal: 1 < 2)
println(a == b); // -> false (partial_equal: 1 == 2)
println(a < b);  // -> false (less_than returns 1 > 2)
println(a >= b); // -> true  (greater_than_equal returns 1 <= 2)
```

```rust
struct Number -> {
    public -> {
        int32 r = 0;
    }
    handle -> {
        fn add(other: Number) -> Number {
            Number res;
            res.r = this.r + other.r;
            return res;
        }
        fn sub(other: Number) -> Number {
            Number res;
            res.r = this.r - other.r;
            return res;
        }
        fn partial_equal(other: Number) -> bool {
            return this.r == other.r;
        }
        fn less_than(other: Number) -> bool {
            return this.r < other.r;
        }
        fn cast<T>() -> T {
            return this.r;
        }
    }
}

Number a = Number { r = 10 };
Number b = Number { r = 3 };
Number c = a + b;
println(c.r);        // -> 13
println(a == b);     // -> false
println(b < a);      // -> true
int32 raw = a as int32; // -> 10 (cast handle)
```

## Lifecycle, conversion, and ownership handles

| Handle | Purpose |
| --- | --- |
| `display()` / `$display()` | Text used by `println` and formatting. |
| `drop()` | Cleanup on `del` and at scope exit. |
| `copy()` / `$copy()` | Custom copy behavior; called as `-.copy()` and by `deepCopy`. |
| `cast<T>()` | Conversion used by `as T`. |
| `default()` | Default value factory; used by `T.default()`. |
| `deref()` | Dereference behavior for wrapper types such as `ref<T>`. |
| `call<...Args>(...args)` | Call forwarding for wrapper types such as `ref<T>` and `mutRef<T>`. |
| `share()` / `$share()` | Ownership counter hook. |
| `throw()` / `$throw()` | Marks a type as throwable and returns the error value. |
| `is_done()` | Completion flag used by `go`/task-like types. |

```rust
struct CustomException -> {
    public -> {
        str detail = "";
    }
    handle -> {
        fn throw() -> CustomException {
            return this;
        }
        fn $display() -> str {
            return this.detail;
        }
    }
}

impl CustomException -> {
    fn init(msg: str) -> CustomException {
        this.detail = msg;
        return this;
    }
}

CustomException ex = new CustomException("Custom error triggered");
println(ex); // -> Custom error triggered
```

Callable wrappers use `call`:

```rust
fn add_nums(a: int32, b: int32) -> int32 {
    return a + b;
}

mutRef<fn(int32, int32) -> int32> r_add = &add_nums;
auto direct = r_add(15, 25);          // -> 40
auto via_handle = r_add-.call(30, 70); // -> 100

ref<fn(int32, int32) -> int32> ref_add = &add_nums;
auto ref_result = ref_add(100, 200);   // -> 300
```

## Iterator handles

| Handle | Meaning |
| --- | --- |
| `iter()` | Return an iterator object for `for item in value`. |
| `is_done_iter()` | Return `true` when the iterator has no more items. |
| `next()` | Return the next item. |

A type is iterable when it has `iter()` returning an object with `is_done_iter()` and `next()`:

```rust
struct CounterSeq -> {
    public -> {
        int32 current = 0;
        int32 max_val = 3;
    }
    handle -> {
        fn is_done_iter() -> bool {
            return this.current >= this.max_val;
        }
        fn next() -> int32 {
            int32 val = this.current;
            this.current = this.current + 1;
            return val;
        }
    }
}

CounterSeq seq = new CounterSeq();
println(seq-.is_done_iter()); // -> false
println(seq-.next());         // -> 0

for c in seq {
    println(c);
}
```

Arrays provide `index_access`, `iter`, `next`, and `is_done_iter` directly:

```rust
int32 nums[] = [10, 20, 30];
int32 first_elem = nums-.index_access(0); // -> 10

it := nums-.iter();
println(it-.is_done_iter()); // -> false
println(it-.next());         // -> 10
```

## Control and state-machine handles

| Handle | Used by |
| --- | --- |
| `error(e)` | Function state-machine label-limit error handler (`e: labelLimitError`). |
| `leave` / `$leave` | `leave;` inside a state-machine label block. |
| `yield` / `$yield` | Yield-style constructs. |
| `break` / `$break`, `continue` / `$continue`, `return` / `$return` | Reserved control-handle names; ordinary loop and function control does not require declaring them. |

```rust
fn steps() -> int32 {
    @start -> {
        leave;
    } [1];

    handle -> {
        fn leave() -> int32 {
            return 42;
        }
        fn error(e: labelLimitError) -> int32 {
            return -1;
        }
    }
}
```

See [State Machines](state-machines.md) for `goto`, `continue;`, and label limits.

## Handle dispatch rules

- Declare handles inside `handle -> { ... }` in a `struct`, `blueprint`, or `impl`.
- Operator handles receive the other operand as a typed parameter and return the result type.
- `display` runs automatically when a value is printed; `drop` runs on `del` and scope exit.
- `iter`/`next`/`is_done_iter` power `for ... in ...`.
- Handle access `-.` works on values of any type with a matching handle, including arrays (`nums-.iter()`), wrappers (`ref<T>`), and standard-library types.
- Direct calls to handle functions use `-.`; regular methods from `impl` use `.`. Calling a handle with `.` is rejected on the built-in dispatch path.
- `$` sigil aliases exist for `$display`, `$copy`, `$share`, `$leave`, `$yield`, `$throw`, `$break`, `$continue`, and `$return`.

## Related pages

- [Operators](operators.md) — operator precedence and dispatch.
- [Structs & Objects](objects.md) — declaring structs, `impl`, and `handle` blocks.
- [Blueprints & Impl](blueprints.md) — blueprint handles and `impl` blocks.
- [Memory and Ownership](memory.md) — `drop`, `copy`, `share`, `unique<T>`.
- [State Machines](state-machines.md) — `leave` and `error` handles.
- [Errors](errors.md) — `throw` and `Option`/`Result`.
