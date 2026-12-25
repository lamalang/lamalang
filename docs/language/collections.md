# Arrays and Collections

## Arrays

```rust
int32 nums[] = [10, 20, 30];
println(nums[0]); // -> 10
println(nums.len); // -> 3

int32 fixed[3] = [1, 2, 3];
int32* heap = new int32[](5);
```

Arrays are homogeneous and index from `0`. Supported forms include:

- dynamic arrays `T[]` initialized with `[ ... ]`;
- fixed-size arrays `T[N]`;
- heap allocation with `new T[](size)` or a literal `new int32[1, 2, 3]`;
- multi-index access when a type supplies `index_access(...)`, for example `mat[3, 7]`;
- spread into a new array: `int32 all[] = [1, ...a, 5];`;
- element-wise cast to another array type when supported, for example `float64 floats[] = nums as float64;`.

Array helpers:

```rust
int32 arr[] = [10, 20, 30];
bool empty = arr.is_empty();      // false
Option<int32> first = arr.first(); // Some(10)
Option<int32> last = arr.last();   // Some(30)
bool has20 = arr.contains(20);     // true
Option<usize> idx = arr.index_of(20); // Some(1)
usize n = arr.count(10);           // 1
int32 part[] = arr.slice(1, 3);    // [20, 30]
int32 joined[] = arr.chain([40]);  // [10, 20, 30, 40]

arr.map(|x: int32| x * 2);         // arr becomes [20, 40, 60]
arr.reverse();                     // arr becomes [60, 40, 20]
arr.sort(|a: int32, b: int32| a - b); // ascending
arr.replace(20, 25);               // replaces matching elements
```

`first()` and `last()` return `Option<T>`, so match on `Some`/`None` or use the option helpers. Arrays also provide `index_access`, `iter`, and iterator handles through `-.`; see [Handles](handles.md#iterator-handles).

## Strings and characters

`str` is the native string type; `char[]` buffers and `uchar`/`ustr` Unicode values are covered with their methods on the dedicated [Strings](strings.md) page.

## Tuples and destructuring

```rust
int32 (x, y, z) = 10, 20, 30;
auto pair = (42, true);
(var, ok) := result.get();
```

There is no dedicated `tuple` type yet. Tuple values are unpacked with destructuring or labeled field access (`pair._0`, `r.res`). Tuples work as return values, not as function parameters. See [Types](types.md#tuples).

## `list<T>`

`std::collections` provides `list<T>`, a linked-list stack:

```rust
import std::collections::*;

list<int32> li -> [1, 2, 3]; // extends the list
li.push(4);                  // adds at the head
int32 len = li.size();       // 4
Option<int32> top = li.pop(); // Some(4), removes the head
```

`push` adds at the head and `pop` removes the head, so `list<T>` behaves as a LIFO stack. Other methods: `extend_from_array(arr)`, `contains(item)`, `remove_first(item)`, `sort(compare)`, `as_array()`, `as_str()`, and `index_access(index)` returning `Option<mutRef<T>>`. Iterate with `for item in li`.

## `HashMap<K, V>`

```rust
import std::collections::*;

HashMap<str, int32> scores = new HashMap<str, int32>();
scores.insert("alice", 90);
scores.insert("bob", 85);

Option<int32> a = scores.get("alice");    // Some(90)
Option<int32> b = scores["alice"];        // Some(90)
bool has = scores.contains_key("bob");    // true
scores.insert("bob", 91);                 // updates existing key
bool removed = scores.remove("bob");      // true
usize count = scores.size();              // 1
```

`HashMap<K, V>` also provides `is_empty()`. `KeyValuePair<K, V>` exposes `key`, `value`, `get_key()`, `get_value()`, and `set_value(v)`.

Map literal syntax uses the `_map_` macro:

```rust
HashMap<str, int32> scores = new HashMap<str, int32>();
scores {
    "alice" : 90,
    "bob" : 85,
};
println(scores.get("alice").get_or(0)); // -> 90
```

Commas or semicolons separate entries.

## `HashSet<T>`

```rust
import std::collections::*;

HashSet<int32> seen = new HashSet<int32>();
seen.add(10);
seen.add(20);
seen.add(10);        // duplicate ignored
bool has = seen.contains(10); // true
seen.remove(20);
usize n = seen.size();        // 1
int32 arr[] = seen.as_array();
```

`HashSet<T>` also supports `HashSet<T>(arr)` initialization and handle access via `arrow`/`arrow_assign` to add array elements.

## Ranges

```rust
import std::range::*;

for x in range(1, 10) {
    print(x);
}
for x in range(1, 10, 2) {
    print(x);
}
for c in range('a', 'e') {
    print(c);
}
for r in 0..10 {
    print(r);
}
```

`range` supports integers, characters, and floats (with optional step). Ranges exclude the end value.

## Printing collections

`println(li)` uses the collection's display behavior. `list`, `HashMap`, `HashSet`, `Option`, and `Result` implement `display`; arrays expose `as_str()` and `-.display()`.
