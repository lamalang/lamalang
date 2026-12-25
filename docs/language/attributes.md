# Attributes

Attributes attach compile-time metadata to a declaration. Write them as `#[name]` or `#[name(args)]` directly before a declaration.

```rust
#[repr(C)]
#[packed]
struct Packet -> {
    public -> {
        int32 id = 0;
    }
}
```

An attribute can be given an alias and reused. An alias can bundle several attributes:

```rust
define InlineAlias = #[inline];
define LoggedApi = #[deprecated("use v2"), must_use];

#[InlineAlias]
fn helper() -> int32 {
    return 17;
}
```

An empty `#[]` is a syntax error. A cyclic attribute alias is rejected. Using an unknown attribute name is a compile error unless the name is a user-defined attribute (see below).

## Built-in attributes

These are the complete built-in attribute names.

| Attribute | Valid on | Arguments | Effect |
| --- | --- | --- | --- |
| `#[extend(Parent)]` | struct | 1 type | Flattens `Parent` fields and methods into the struct at compile time. Inherited methods can be overridden; abstract methods must be implemented. |
| `#[instance]` | `impl` method | none | Marks an instance-scoped helper method. |
| `#[abstract]` | `impl` method | none | Requires every extending struct to implement this method. |
| `#[sealed]` | `impl` method, macro | none | Prevents overriding the method (and overloading the macro). |
| `#[override]` | `impl` method, macro | none | Marks a method that replaces an inherited method; error if no inherited method exists. |
| `#[auto_key(lower\|upper)]` | enum | 0..1 (`lower` or `upper`) | Requires `: str` backing type. Fills each variant's string key from its name (lowercased or uppercased) unless an explicit key is present. |
| `#[default_type(T)]` | enum | 1 type | Gives payload-less, non-default variants a tuple payload of type `T`. |
| `#[inline]` | function, `impl` method | none | Marks the function inline. |
| `#[run(target)]` | function, `impl` method | 1 name | Selects this zero-argument function when running `lama run <target>`. Only one function per target. |
| `#[repr(C)]` | struct | 1 (`C`) | Uses C-compatible field layout. Only `C` is accepted. |
| `#[packed]` | struct | none | Uses packed field layout. |
| `#[extern_name("symbol")]` | function, `impl` method | 1 non-empty string | Sets the external symbol name. |
| `#[deprecated("reason")]` | struct, function, `impl` method, enum | 0..1 string | Prints a deprecation warning on use. |
| `#[must_use]` | function, `impl` method, struct | none | Warns when the result is discarded. |
| `#[test]` | function, `impl` method | none | Shorthand for `#[run(test)]`. |

`#[abstract]`, `#[override]`, `#[instance]`, `#[run(...)]`, and `#[test]` are forbidden on `fn main`. An attribute on the wrong target is a compile error (for example, `#[extend]` on a function reports that the attribute is not valid on `Fn`).

### Extension example

```rust
struct AttributeBase -> {
    public int32 base_value = 0;
    public int32 second_value = 0;
}

impl AttributeBase -> {
    fn get_value() -> int32 {
        return this.base_value;
    }
    fn base_total() -> int32 {
        return this.base_value + this.second_value;
    }
}

#[extend(AttributeBase)]
struct AttributeChild -> {
    public int32 child_value = 0;
}

impl AttributeChild -> {
    #[override]
    fn get_value() -> int32 {
        return AttributeBase::get_value(this) + 1;
    }
    #[instance]
    fn instance_value() -> int32 {
        return 7;
    }
}

AttributeChild child;
child.base_value = 20;
child.child_value = 5;
println(child.get_value()); // -> 21 (base 20 + 1)
```

### Enum key example

```rust
#[auto_key(lower)]
enum Verb : str {
    GET;
    POST;
}

// Verb keys: "get", "post"
```

### Run target example

```rust
#[test]
fn smoke_test() -> int32 {
    println("RUN_ATTRIBUTE_SELECTED");
    return 0;
}

fn main() -> int32 {
    println("MAIN_SHOULD_NOT_RUN");
    return 0;
}
```

`lama run test` runs `smoke_test` instead of `main`. `#[run(name)]` selects other named targets, for example `lama run module_entry` with `#[run(module_entry)]`.

## User-defined attributes

A user-defined attribute transforms or injects code around a target declaration. There are three definition forms. User-defined attribute names cannot collide with built-in attribute names.

### Form A: standalone `attribute` declaration

```rust
attribute replace_and_log for item : [fn] -> {
    in {
        fn log_helper() -> void {
            println("LOG_HELPER");
        }
    }
    return in {
        fn emitted_fn() -> void {
            println("EMITTED_FN");
        }
    }
    in {
        fn trailing_fn() -> void {
            println("TRAILING");
        }
    }
}

#[replace_and_log]
fn old_target() -> void {
    println("OLD");
}
```

The general signature is:

```text
attribute name[(param : type, ...)] for item : [target, ...] -> { ... }
```

- `item` binds the target declaration inside the body. `_` discards the binding (`for _ : [fn]`).
- `[target, ...]` declares one or more targets. Accepted target names: `fn` (also `function`; `fn` matches methods too), `struct` (also `class`), `enum`, `impl`, `macro`, `define`, `blueprint`, `object`, `block`, and `item`.
- Parameters are optional. Each parameter takes a name, `:`, and a type. A leading `...` on the last parameter makes it variadic. Invoke the attribute with `#[name]` or `#[name(arg, ...)]`; the argument count is checked, and a wrong count reports both the application site and the definition site.
- Positional emission order in the body:
  - `in { ... }` before `return in { ... }` emits declarations before the target;
  - `return in { ... }` replaces the target;
  - `in { ... }` after `return in { ... }` emits declarations after the target;
  - without a `return in`, every `in { ... }` block emits before the retained target.
- `item` methods such as `prepend_body(...)`, `append_body(...)`, `add_attr("...")`, and `add_field("name", type)` mutate the target; a `return in { ... }` or returned `TokenStream` replaces it.

A parameterized attribute with before/replace/after emission:

```rust
import std::fmt::*;

attribute log_call(tag : str) for item : [fn] -> {
    item.prepend_body(##{ println("BEFORE"); }##);
    in {
        fn attr_extra() -> void {
            println("EXTRA");
        }
    }
    return in {
        fn target_replaced() -> void {
            println("REPLACED");
        }
    }
    in {
        fn attr_after() -> void {
            println("AFTER");
        }
    }
}

#[log_call("TAG")]
fn target() -> void {
    println("ORIGINAL");
}

fn main() -> int32 {
    attr_extra();      // -> EXTRA
    target_replaced(); // -> REPLACED
    attr_after();      // -> AFTER
    return 0;
}
```

### Form B: macro with `#[attribute(...)]`

```rust
#[attribute(item : fn)]
macro mark_inline -> {
    item.add_attr("inline");
}

#[attribute(_ : fn)]
macro inject_local -> {
    in {
        fn injected_fn() -> void {
            println("INJECTED");
        }
    }
}

#[mark_inline]
#[inject_local]
fn hello() -> void {
    println("HELLO");
}
```

`#[attribute(item : fn)]` binds the target declaration to `item`; `#[attribute(_ : fn)]` discards the binding. A bracketed target list is accepted too: `#[attribute(item : [fn, struct])]`. Attributes stack and apply top-to-bottom.

### Form C: compile-time function with `#[attribute(...)]`

```rust
#[attribute(item : fn)]
fn log_body() -> void {
    item.prepend_body(##{ println("PRE_BODY"); }##);
}

#[attribute(_ : fn)]
fn replace_with_log() -> unknown {
    return ##{ fn replaced() -> void { println("REPLACED"); } }##;
}
```

A `void` compile-time attribute mutates `item`. Returning a `TokenStream` (or `unknown` holding one) replaces the target. Field-bearing attributes use `item.add_field("name", type)`:

```rust
attribute add_generated_field for item : [struct] -> {
    item.add_field("generated", int32);
}

#[add_generated_field]
struct Tagged -> {
    public -> {
        int32 original = 0;
    }
}
```

### Cross-module attributes

A user attribute or an `#[attribute(...)]`-marked declaration can be exported with `public` and used in an importing module:

```rust
// support module
public #[attribute(item : fn)]
macro cross_module_attr -> {
    return in {
        fn cross_module_generated() -> void {
            int32 $tmp = 17;
            println("CROSS_ATTR: ", $tmp);
        }
    };
}

public #[attribute(item : fn)]
fn inject_caller_local() -> void {
    item.prepend_body(##{ int32 $tmp = 17; println("INJECTED_TMP: ", $tmp); }##);
}
```

```rust
// caller module
import tests::fixtures::public_attribute_support::*;

#[cross_module_attr]
fn replaced_by_imported_attribute() -> void {
    println("SHOULD NOT RUN");
}

#[inject_caller_local]
fn caller_with_same_tmp() -> void {
    int32 $tmp = 99;
    println("CALLER_TMP: ", $tmp);
}

fn main() -> int32 {
    cross_module_generated(); // -> CROSS_ATTR: 17
    caller_with_same_tmp();   // -> INJECTED_TMP: 17, CALLER_TMP: 99
    return 0;
}
```

### Hygiene and diagnostics

- Template-local names prefixed with `$` are renamed per expansion, so injected code does not collide with caller locals.
- Definition-site template code and `##{ ... }##` streams use `$` names for injected locals.
- Errors report both the application site and the attribute definition site. For example, applying an attribute that expects one argument with no arguments reports that the attribute expects 1 argument and points to both spans.
- Applying an attribute to a target outside its declared targets reports that the attribute does not target that kind (for example `does not target 'struct'`).

## Related pages

- [Structs & Objects](objects.md) — `#[extend]`, `#[override]`, and methods.
- [Blueprints & Impl](blueprints.md) — blueprint fields, handles, and static blocks.
- [Macros](macros.md) — pattern macros, `#[sealed]`/`#[override]`, and emission.
- [Compile-Time Execution](compile-time.md) — compile-time functions and `type<T>` methods.
