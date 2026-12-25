# Memory and Ownership

Lama has raw pointers, explicit smart-pointer wrappers, `del`, and handle-based `drop`. Automatic drop and borrow rules are still being refined; the rules below describe the current model.

## Stack values and `new`

```rust
struct Resource -> {
    public -> {
        int32 id = 101;
    }
    handle -> {
        fn drop() -> void {
            println("Resource ", this.id, " dropped!");
        }
    }
}

impl Resource -> {
    fn init(val: int32) -> Resource {
        this.id = val;
        return this;
    }
}

Resource res = new Resource(42);
del res; // runs drop()
```

- `Resource r;` creates a value in the current scope.
- `new` allocates and calls the matching `init`.
- `del` destroys the value and calls its `drop()` handle when present.
- Deleting a stack value or deleting twice is rejected.

## Pointers and addresses

```rust
int32 value = 10;
int32* ptr = &value;
println(*ptr);       // -> 10
*ptr = 20;

int32* heap_num = new int32(42);
del heap_num;

int32* heap_arr = new int32[](5);
heap_arr[0] = 7;
int32* literal_arr = new int32[1, 2, 3, 4, 5];
del heap_arr;
del literal_arr;
```

- `T*` is a raw pointer; `&value` takes an address; `*ptr` dereferences.
- `new T(init)` allocates one value; `new T[](n)` allocates an array of length `n`; `new T[a, b, c]` allocates from a literal.
- `T&`/`&T` is an address type used as a parameter or declaration type.
- There is **no `null` keyword**. Use `undefined` for uninitialized fields; check pointer state through the pointer (`if (p.ptr)` or `if (p)`).

## `ref<T>`, `mutRef<T>`, `unique<T>`, and `pointer<T>`

`std::types::collections::pointers` (re-exported through `std::types`) provides smart wrappers:

```rust
import std::types::collections::pointers::*;

int32 num = 50;
ref<int32> read_ref = &num;
println(*read_ref);   // -> 50
println(read_ref);    // -> 50 (display forwards to the pointee)

mutRef<int32> write_ref = &num;
write_ref += 10;      // updates num to 60
```

- `ref<T>` is a read-through wrapper. It displays the pointee and forwards calls when it points to a callable.
- `mutRef<T>` supports `+=`, `-=`, `*=`, `/=` on the pointee and can be rebound with `m = &other;`.
- Both use a `shared` counter. A `share counter if (this.ptr == other.ptr)` clause keeps owner counts in sync when values are copied.
- `ref` and `mutRef` are structs with handle methods; call handle functions with `-.` (for example `p-.display()`).

### `unique<T>`

`unique<T>` is a sole-owner wrapper with copy-steal semantics:

```rust
import std::types::collections::pointers::*;

struct Tracked -> {
    public -> {
        int32 id = 0;
    }
    handle -> {
        fn drop() -> void {
            println("dropped ", this.id);
        }
    }
}

unique<Tracked> t = new Tracked();
t.claim();                 // mark ownership (ordinary method call)
unique<Tracked> moved = t; // ownership moves to moved
if (t.ptr) {
    println("source still alive");
} else {
    println("source cleared");
}
```

- `claim()` is an ordinary method on the wrapper. It marks that the wrapper owns the pointee and must drop it.
- Copying a claimed `unique<T>` transfers ownership and clears the source's `.ptr`/`.counter`; passing it by value or returning it transfers ownership in the same way.
- Self-assignment (`v = v`) is safe.
- `drop()` runs once for the live owner.
- `pointer<T>` is a related shared wrapper with `.ptr` and `.counter`, plus `claim()` and `drop()`.

## `share` clauses

Structs and blueprints can declare shared ownership with a `share` clause:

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
```

When a value with a `share` clause is copied, the clause's condition is checked and its `share` handle runs. `unique<T>` uses this mechanism for copy-stealing.

## Automatic drop and explicit `del`

A local value with a `drop()` handle is dropped when its scope exits:

```rust
fn test_auto_scope() -> void {
    StackResource s_auto; // dropped at the end of this function
}
```

Explicit `del res;` drops immediately. Heap allocations made with `new` must be released with `del` (or owned by a wrapper that drops them). The compiler rejects some invalid uses, but full borrow checking and lifetime analysis are not complete; see [Backends & Known Limitations](../backends.md).

## Copying

- `orig-.copy()` calls a type's `copy()` handle.
- `deepCopy(value)` copies primitive and struct/blueprint values independently.
- `unique<T>` moves ownership instead of copying.

## Related pages

- [Handles](handles.md) — `drop`, `copy`, `share`, and `deref` hooks.
- [Objects and Blueprints](objects.md) — struct fields, `new`, and `init`.
- [Backends & Known Limitations](../backends.md) — ownership and interpreter limits.
