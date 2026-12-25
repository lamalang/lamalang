# std::types::collections::pointers

Smart-pointer blueprints: `pointer<T>`, `ref<...T>`, `mutRef<...T>`, and `unique<T>`.

```rust
import std::types::collections::pointers::*;
import std::fmt::*;

fn increment(m: mutRef<int32>) -> void {
    m += 10;
}

fn main() -> int32 {
    int32 num = 50;
    ref<int32> r = &num;
    println(*r); // -> 50

    mutRef<int32> m = &num;
    increment(m);
    println(num); // -> 60
    return 0;
}
```

## Blueprints

| Blueprint | Fields | Notes |
| --- | --- | --- |
| `pointer<T>` | `T* ptr = undefined`, `shared* counter = undefined` | Shares the counter when two pointers reference the same address |
| `ref<...T>` | `T* ptr = undefined`, `type inner = T` | Read-only reference wrapper |
| `mutRef<...T>` | `T* ptr = undefined`, `shared* counter = undefined`, `type inner = T`, `type expect[] = [...T]` | Mutable reference wrapper with reference counting |
| `unique<T>` | `T* ptr = undefined`, `shared* counter = undefined` | Copying steals ownership: the source wrapper is nulled when the counter has more than one owner |

## Methods and handles

| Type | Member | Signature |
| --- | --- | --- |
| `pointer<T>` | `claim` | `claim() -> void` — marks the counter as owning the pointer |
| `pointer<T>` | `display` | `display() -> char[]` — dereferenced value, or `"None"` when `ptr` is null |
| `pointer<T>` | `drop` | `drop() -> void` — deletes the pointee and counter on the last owner |
| `ref<...T>` | `deref` | `deref() -> T&` — returns `*ptr` |
| `ref<...T>` | `call` | `call<...Args>(...args: ...Args) -> auto` — invokes `(*ptr)(...args)` |
| `ref<...T>` | `display` | `display() -> char[]` |
| `mutRef<...T>` | `claim` | `claim() -> void` |
| `mutRef<...T>` | `call` | `call<...Args>(...args: ...Args) -> auto` |
| `mutRef<...T>` | `add_reassign` | `add_reassign(val: T) -> void` — `*ptr += val` |
| `mutRef<...T>` | `sub_reassign` | `sub_reassign(val: T) -> void` — `*ptr -= val` |
| `mutRef<...T>` | `mul_reassign` | `mul_reassign(val: T) -> void` — `*ptr *= val` |
| `mutRef<...T>` | `div_reassign` | `div_reassign(val: T) -> void` — `*ptr /= val` |
| `mutRef<...T>` | `display` | `display() -> char[]` |
| `mutRef<...T>` | `drop` | `drop() -> void` — reference-counted release |
| `unique<T>` | `claim` | `claim() -> void` |
| `unique<T>` | `drop` | `drop() -> void` — releases the pointer on the last owner |

`mutRef` compound assignments (`m += 10`) dispatch to the `*_reassign` handles. `pointer`, `mutRef`, and `unique` use the `shared` counter from [primitives](../primitives.md).

## Related

- [Memory and Ownership](../../../language/memory.md)
- [Handles](../../../language/handles.md)
