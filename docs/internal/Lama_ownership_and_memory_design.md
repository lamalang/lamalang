# Lama ownership and memory design

Revised proposal, 30 December 2026. Nothing here is implemented.

## The model in five rules

1. Every value with a resource has exactly one owner.
2. Borrowing is free but temporary. A borrow can’t be stored or returned.
3. A stored link is a `ref<T>`, checked at runtime.
4. Values that die together go in an arena.
5. Raw pointers are dereferenced only inside `unsafe`.

The model draws on [Blood](https://github.com/jkindrix/blood) for generational references and regions, and on [Goose](https://github.com/aardappel/goose) for freeing at scope exit without lifetime annotations.

## Lang items

`std` defines the types, and `#[lang("...")]` binds them to the compiler. The compiler looks up the key, never the type name.

```rust
#[lang("str")]
public struct Text -> {
    public -> {
        uint8* data;
        usize len;
    }
}
```

This is the whole list:

| Key | Needed by | Required shape | Required handles |
| --- | --- | --- | --- |
| `str` | String literals | `data: uint8*`, `len: usize` | None; no `drop` |
| `slice` | `T[]&` views | `data: T*`, `len: usize` | `index_access`; no `drop` |
| `ref` | `ref<T>`, `&x` | `index: uint32`, `generation: uint32` | None; no `copy` or `drop` |
| `rc` | Refcounted owner in `with` | `cell: RcBox<T>*`, holding `strong`, `pins`, `value` | `copy`, `drop`; no `deref` |
| `arena` | `arena a { }`, `new(a)` | Opaque block list and drop list | `drop` |
| `option` | Compiler-generated absence | Variants `Some(T)`, `None` | None |
| `result` | The `?` operator | Variants `Ok(T)`, `Err(E)` | None |

- **Duplicate:** two items with one key is an error that shows both locations. Import order never picks a winner.
- **Missing:** the first construct that needs an absent item is an error naming the key. There is no built-in fallback.
- **Wrong shape:** field names, order, types, variants and handles are checked at the annotation.
- **Unknown key:** an error.

A program that never uses a feature doesn’t need its item, so a small or custom `std` stays possible. `String`, `List<T>` and `unique`-style wrappers need no lang item.

## move and copy

| Kind of value | `b = a` | `b = copy a` | `b = move a` |
| --- | --- | --- | --- |
| Plain data (no `drop` anywhere inside) | Copies, running any `copy` handle | Same | Transfers, `a` is moved |
| Owning with a `copy` handle | Compile error | Runs the handle | Transfers |
| Owning without one | Compile error | Compile error | Transfers |

```rust
int32 y = copy x;
int32 z = move x;   // reading x after this is a compile error

fn show(f: File) -> void { }        // owning type: read-only borrow
fn rename(f: mut File) -> void { }  // exclusive borrow
fn close(f: move File) -> void { }  // takes ownership
```

- Reading a value that was moved on any earlier path is a compile error. The compiler keeps a drop flag when only one branch moves it.
- `return x;` moves a local and runs no `copy` handle.
- While a value is borrowed, it can’t be moved, deleted or changed by another path.
- Passing plain data to an `x: T` parameter is a copy, so it runs the handle. Use `T&` to avoid that.

### Rules for the copy handle

- Its form is `fn copy() -> Self`, and `this` is read-only.
- It runs exactly once per copy, in source order, so side effects such as logging are allowed.
- It can’t return an error. A panic ends the program without unwinding.
- Inside a type’s own handle, `return this;` copies field by field and doesn’t call the handle again.
- Temporaries and moves never call it.

### Lowering automatic copies

Every copy of a struct goes through a `copy` handle. Lama does not rely on `memcpy`.

| Case | What the compiler does |
| --- | --- |
| The type declares `copy` | Calls it |
| No handle, no `drop`, and every field can be copied | Generates a default `copy` that copies field by field |
| Otherwise | Compile error |

The default handle calls each field’s own `copy`, so no custom behavior is skipped. Declaring `copy` yourself overrides it. Primitives copy by plain assignment, raw pointers copy the address only, and arrays copy element by element.

C99 and C++ call the resulting `Type__clone(&a)` explicitly, and the Interpreter runs the same handle. C++ must not rely on copy constructors, which the C++ compiler may elide.

If the type has an `equal` handle, reassignment first produces the copy or moved value, then passes it to `equal`. Declarations use `equal_assign` the same way.

## once

`move` means at most one consumption. `once` means **exactly** one.

```rust
once Transaction tx = begin();
if (ok) { commit(move tx); }
else    { rollback(move tx); }
```

Removing either call is a compile error. A `once` value can’t be copied, put in an `Rc`, or silently dropped. Early returns and `?` must consume it. The first version keeps it out of containers.

## Addresses: address, deref and addr\_of

| Operation | Runs user code | Result |
| --- | --- | --- |
| `&x` | `address` handle | The real address |
| `addr_of(x)` | No | The real address, as `T*` |
| Borrow at a call or in `with` | No | `T&` or `mut T&` |
| `*x` on a wrapper | `deref` handle | A borrow valid for that statement |
| `*p` on a `T*` | No | Needs `unsafe` |

```rust
struct Probe -> {
    handle -> {
        fn address() -> void { println("address taken"); }
    }
}

Probe p;
Probe* a = &p;           // prints, then returns the address
Probe* b = addr_of(p);   // silent
```

The `address` handle is a step that runs **before** the address is returned. It can’t substitute another address, so `&x` stays safe to use as a borrow.

`deref` returns `T&` taken from `this`. `ref<T>` and `Rc<T>` have no `deref`, because it would skip the pin.

**Address types are for stack items only.** `T&` can’t be stored as a link to the heap. To keep a heap or arena address, store it in a `ref<T>`, as in `ref<Node> link = &owner;`. The compiler already tells stack from heap, and the `#[lang("ref")]` type supplies the checked link. `ref<T>` to a stack value is a compile error.

A call or a `with` block may still lend a heap object as a temporary `T&`. That borrow can’t be stored, so a function that needs to keep a link takes a `ref<T>` parameter.

## ref, Rc and with

A `ref<T>` holds a slot index and a generation. Freeing the object raises the generation, so old links stop matching.

```rust
Node owner = new Node(5);
ref<Node> link = &owner;

with link as n {
    println(n.value);
} else {
    println("gone");
}

Rc<Node> first = new Rc<Node>(new Node(7));
Rc<Node> second = copy first;   // count is now 2
with second as mut n { n.value = 8; }
```

- `with` checks validity, pins the object and gives a scoped borrow. A `mut` borrow is exclusive.
- `else` handles a stale `ref<T>`. An `Rc<T>` is always alive, so it can be omitted.
- Destroying a pinned object or arena is a runtime panic with a clear message.
- `Rc<T>` replaces `mutRef<T>`. Cycles leak, so use `ref<T>` for back links.
- `drop()` runs once, when the owner or the last `Rc` goes, in reverse declaration order.

## Arenas

```rust
arena a {
    ref<Node> root = new(a) Node(1);
    ref<Node> leaf = new(a) Node(2);
    with root as mut r { r.next = leaf; }
}
```

- The arena owns its items. `del` and `move` on them are errors.
- At scope exit, `drop()` runs in reverse allocation order, then memory is freed in one step.
- A link that escapes becomes stale and takes the `else` path.
- To keep a value, `copy` it out, or take the caller’s arena: `fn build(a: mut Arena&) -> ref<Node>`.

## Strings and slices

`str` is a static, immutable `{data, len}` pair. `str&` and `T[]&` are borrowed views with bounds checks. `String` and `List<T>` own their memory.

```c
typedef struct { const uint8_t *data; size_t len; } lama_str;
```

Literals carry their real length, so `"a\x00b".len` is 3. Passing to C needs an explicit conversion that adds a final NUL and rejects embedded ones.

## null, unsafe and undefined

`null` can be assigned only to:

1. A raw pointer `T*` or an address.
2. A type with a constructor or reassignment handle that accepts a pointer. Lama’s reassignment handles are `equal_assign` (in a declaration) and `equal` (later).

```rust
int32* p = null;    // raw pointer
Buffer b = null;    // Buffer's equal_assign takes uint8*
b = null;           // Buffer's equal takes uint8*
int32 n = null;     // compile error
```

- Assigning `null` is safe. Dereferencing, pointer arithmetic, raw `del` and `extern` calls need `unsafe { }`.
- If two overloads could take `null`, it’s a compile error. Pass a typed pointer variable instead.
- The `equal` handle must release what the value held before.
- Safe code uses `Option<T>` for absence.
- Every read must be definitely assigned. `Value::Undefined` then becomes an internal interpreter error.

| Backend | Lowering of `null` |
| --- | --- |
| C99 | `NULL`, passed to the chosen Lama function when there is a handle |
| C++ | `nullptr`, with the same explicit call, not a C++ constructor or `operator=` |
| Interpreter | A typed null pointer value; dereferencing it is a runtime error |

## Lowering the rest

One middle-end pass does all checks and inserts every copy and drop. Backends only emit them.

| Operation | C99 and C++ | Interpreter |
| --- | --- | --- |
| Read borrow | `const T *` | Alias |
| `mut` borrow | `T *` | Alias |
| `move` | Bit copy, source no longer dropped | Transfer, mark moved |
| Drop | Explicit call | Explicit call |
| `ref<T>` | Slot table | Same table |
| `Rc<T>` | Counted box, explicit clone and drop | Same counts and pins |
| `&x` with a handle | Call the handle, then take the address | Run the handle, then make the reference |
| Arena | Bump blocks and a drop list | Value list and a drop list |

C99 never clones a read-only owning parameter. It passes `const T *`.

## Build order

Each step ships with accept and reject tests on all three backends.

1. Definite assignment, and no safe reads of `undefined`.
2. Parameter modes, `copy`, automatic copy handles, `address` and `addr_of`, and no automatic C99 cloning.
3. `move`, drop flags and local borrow checks.
4. The `#[lang]` mechanism, `ref<T>`, `Rc<T>` and `with`.
5. `once`.
6. Arenas.
7. `str` and slices as lang items.
8. `unsafe` and `null`.

Until step 4 is finished, don’t claim that dangling pointers are eliminated.

## Still to decide

- **The share hook.** `Rc<T>` uses `copy`, so `share` may be retired after migration.
- **Globals.** The simplest first rule is that owning globals can’t be moved or replaced.
- **Threads.** The slot table, pins and counts here are single-threaded.
