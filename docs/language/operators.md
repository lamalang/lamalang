# Operators

## Built-in operators

| Category | Operators |
| --- | --- |
| Arithmetic | `+`, `-`, `*`, `/`, `%` |
| Assignment | `=`, `+=`, `-=`, `*=`, `/=`, `%=`, `++`, `--` |
| Comparison | `==`, `!=`, `<`, `>`, `<=`, `>=` |
| Logical | `&&`, `\|\|`, `!` |
| Bitwise | `&`, `\|`, `^`, `~`, `<<`, `>>` |
| Other | `as` cast, `? :` ternary, `&` address-of, `*` dereference, `del` cleanup, `..` range macro, `...` spread |

```rust
int32 x = 1 << 4;
int32 y = x + 3;
bool ok = (y >= 10) && !false;
str label = ok ? "yes" : "no";
```

Postfix `if`, inline `if`, and `match` expressions are covered in [Control Flow](control-flow.md).

## Handle access `-.`

Lifecycle and operator functions declared in a `handle -> { ... }` block are invoked with `-.`:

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
str s = p-.display(); // -> CustomPrinter:Lama
```

This also applies to standard-library handles:

```rust
int32 nums[] = [10, 20, 30];
int32 first = nums-.index_access(0); // -> 10
auto it = nums-.iter();
bool done = it-.is_done_iter();      // -> false
int32 next = it-.next();             // -> 10

int32 a = 100;
int32* ptr = &a;
int32* raw_copy = ptr-.copy();
auto copied = deepCopy(a);           // -> 100
```

Regular methods from `impl` use `.`, for example `c.bump(5)`. See [Handles](handles.md) for every handle name.

## Operator overloading with handles

Types supply operator methods in their `handle` block:

```rust
struct ComplexNumber -> {
    public -> {
        int32 r = 0;
        int32 i = 0;
    }
    handle -> {
        fn add(other: ComplexNumber) -> ComplexNumber {
            ComplexNumber res;
            res.r = this.r + other.r;
            res.i = this.i + other.i;
            return res;
        }
        fn index_access(idx: int32) -> int32 {
            if (idx == 0) {
                return this.r;
            }
            return this.i;
        }
        fn partial_equal(other: ComplexNumber) -> bool {
            return (this.r == other.r) && (this.i == other.i);
        }
        fn cast<T>() -> T {
            return this.r;
        }
    }
}

ComplexNumber sum = c1 + c2;
int32 real = sum[0];
bool eq = c1 == c2;
int32 value = c1 as int32;
```

Handle-based operator behavior includes:

- `add` / `sub` / `mul` / `div` / `mod` for arithmetic;
- `add_reassign`, `sub_reassign`, `mul_reassign`, `div_reassign`, `mod_reassign` for compound assignment;
- `index_access` for `obj[index]` (including multi-index calls such as `mat[3, 7]`);
- `partial_equal` and `not_equal` for `==` and `!=`;
- `less_than`, `greater_than`, `less_than_equal`, and `greater_than_equal` for comparisons;
- `cast<T>` for `as T`;
- `default()` and `copy()` lifecycle helpers;
- `share()` and `drop()` ownership hooks;
- `display()` for printable values and `println`;
- `panic()` for panic-capable values;
- `arrow`, `arrow_assign`, `equal`, `equal_assign`, `property_access`, `handle_access`, `namespace_access`, and `fat_arrow` for access and assignment hooks.

Assignment hooks example:

```rust
struct AssignBox -> {
    public -> {
        int32 val = 0;
    }
    handle -> {
        fn arrow_assign(v: int32) -> void {
            this.val = v;
        }
        fn arrow(v: int32) -> void {
            this.val = v;
        }
    }
}

AssignBox b -> 42; // calls arrow_assign
b -> 100;          // calls arrow
// b.val -> 100
```

Note that `=`, `+=`, and the other assignment operators are not overloadable for every type as C++ operators; they dispatch to handle methods when the declared type provides them.

## Access operators

| Operator | Name | Dispatch hook |
| --- | --- | --- |
| `.` | member / property access | `property_access` |
| `-.` | handle access | `handle_access` |
| `::` | namespace / enum / module access | `namespace_access` |
| `->` | arrow access and transition | `arrow` / `arrow_assign` |
| `=>` | fat arrow / match arm | `fat_arrow` |

See [Handles](handles.md#access-and-assignment-handles) for proxy examples.

## Precedence notes

- Unary operators and shifts bind by precedence; use parentheses when mixing bit shifts with arithmetic.
- `as` casts bind tighter than binary operators; use parentheses to cast a result.
- A postfix `if` doesn't accept an `else` branch.
- `? :` is the ternary conditional operator; `?` does not propagate `Result`.

## Related pages

- [Handles](handles.md) — full handle catalog with examples.
- [Objects and Blueprints](objects.md) — handle declarations.
- [Errors](errors.md) — `panic()` and panic-capable types.
- [Memory and Ownership](memory.md) — copy/share/drop hooks.
- [Collections](collections.md) — `index_access`, iterators, `..`, spread.
