# Macros

Lama macros match source syntax and emit source syntax at the call site. Expansion runs before backend code generation, and the emitted code is then type-checked and lowered like the rest of the program.

## First macro

Declare a macro with `macro`, a pattern in brackets, and a body. Emit code with `return in { ... }`:

```rust
import std::fmt::*;

macro custom_log[tag: str, code: int32] -> {
    return in {
        println("[", tag, "] Code: ", code);
    }
}

fn main() -> int32 {
    custom_log "STATUS", 200; // -> [STATUS] Code: 200
    return 0;
}
```

Call a named macro by writing its name and then the arguments that match its pattern. Comma-separated argument lists work for multiple captures.

## Capture syntax

| Pattern item | Matches |
| --- | --- |
| `[name: type]` | One capture of the given type (`ident`, `expr`, `bool`, `int32`, `str`, `block`, `type`, `TokenStream`, or a user type). |
| `&word` or `&[...]` | A literal keyword or punctuation token. Keywords and punctuation need the `&` prefix, for example `&else`, `&[:]`, `&[,]`, `&in`. |
| `[pattern]?` | An optional group. |
| `a \| b` | Alternation. A tagged alternation binds a zero-based `usize` branch index; an optional alternation binds `Option<usize>`. Captures cannot be mixed flat with raw `&[...]` branches in the same alternation. |
| `...[ ... ]` | A repetition group. Repeated captures become parallel arrays; comma and semicolon separators are accepted. |
| `&&[...]` | One or more consecutive tokens that the lexer does not recognize (foreign characters), for example `&&[π]` or `&&[¤§]`. The lexer turns each non-ASCII character outside a template or token-stream fence into an unknown token; a registered macro can consume one or more unknown tokens with this pattern. Outside such a macro the same character is a lexer error. |
| `*[name: type]` | A wildcard pattern head. Allowed only for `_..._` pattern macros; a bare `*[...]` head is rejected. |

Named captures become variables in the macro body. Literal patterns must be anchored so the parser knows where the macro starts.

Unknown-token example:

```rust
import std::fmt::*;

// Named anchor: the call starts with `foreign_pi`.
macro foreign_pi &&[π] -> {
    return in {
        println("foreign expression token matched");
    }
}

// Underscore form: no name anchor, matched by the unknown tokens alone.
macro _foreign_pair_ &&[¤§] -> {
    return in {
        println("consecutive foreign tokens matched");
    }
}

fn main() -> int32 {
    foreign_pi π; // -> foreign expression token matched
    ¤§;           // -> consecutive foreign tokens matched
    return 0;
}
```

The pattern `&&[π]` matches exactly the unknown token `π`; `&&[¤§]` matches two consecutive unknown tokens. The syntax uses square brackets after `&&`.

## Anchoring and macro names

- A named macro not wrapped in leading/trailing underscores requires its own name at the call site.

```rust
macro emit_once[value: int32] -> {
    return in { println("once: ", value); }
}

emit_once 42; // works: name anchor `emit_once` plus the capture
```

- A macro wrapped in underscores (`_name_`) has no implicit name anchor; it matches its pattern head directly. Examples are `_optional_else_`, `_py_if_`, `_py_for_`, `_range_`, and `_map_`.
- A macro with no captures matches its bare name:

```rust
macro t -> {
    return in { println("bare anchor macro matched"); }
}

t; // -> bare anchor macro matched
```

- A bare single-name macro conflicts with a global of the same name in the current or imported public scope. Local variables and parameters may shadow that name.
- A macro cannot be named after core syntax such as `if`. To match a keyword in a pattern, use a literal anchor with `&` and give the macro a normal name.

## Optional and keyword patterns

Optional keyword-led pieces can be matched with `[...]?`:

```rust
macro _optional_else_ &choose [condition: bool] [&else &fallback]? -> {
    return in {
        println("OPTIONAL: ", condition);
    }
}

fn main() -> int32 {
    choose true;                // -> OPTIONAL: true
    choose false else fallback; // -> OPTIONAL: false
    return 0;
}
```

A macro can match keyword-delimited blocks and emit the captured syntax:

```rust
macro _py_if_ &if [cond : bool]&[:][then : block]&else&[:][otherwise : block]&end -> {
    return in {
        if (cond) {
            then
        } else {
            otherwise
        }
    }
}

fn main() -> int32 {
    if true :
        println("then branch");
    else :
        println("else branch");
    end
    return 0;
}
```

Block captures need explicit delimiters. The captured `then` and `otherwise` identifiers splice their blocks at the template position.

## Emitting code

Inside a macro body:

- `return in { ... }` emits the statements and ends the macro (inside a compile-time loop it accumulates across iterations and the loop continues).
- `in { ... }` is the `in` scope-injection statement. It splices its statements into the output stream at the point where it appears. Statements emitted before `return in { ... }` land before the returned code; an `in { ... }` with no `return in` emits at its own position. Statements written after a top-level `return in { ... }` do not run in a macro body.
- In a user-defined attribute body, the same `in` blocks are positional: `in { ... }` before `return in { ... }` emits before the target, `return in { ... }` replaces the target, and `in { ... }` after emits after the target. See [Attributes](attributes.md#form-a-standalone-attribute-declaration).
- A doubled-brace block (two nested pairs of braces) is an in-place compile-time block. It can select emitted branches and contain nested `in { ... }` or `return in { ... }` blocks.
- `@compile { ... }(args);` evaluates a compile-time validation at expansion without emitting runtime code.
- `##{ ... }##` fences a `TokenStream` value.

### Positional emission with `in { ... }`

The `in` keyword followed by a braced block (`in { ... }`) is a splice. It places the nested statements before or after the surrounding emission according to where it sits:

```rust
import std::fmt::*;

// `in { ... }` before `return in { ... }`: emits before the returned code.
macro emit_before[v : int32] -> {
    in {                                  // spliced before the block below
        int32 $pre = v;                   // $ prefix keeps the local hygienic
        println("PRE: ", $pre);
    };
    return in {                           // replaces the macro call
        println("BODY: ", v);
    };
}

// `in { ... }` without `return in`: emits at its position, before the call site's next line.
macro post_emit[v : int32] -> {
    int32 $local = v + 1;
    in {
        int32 $post = $local;
        println("POST: ", $post);
    };
}

fn main() -> int32 {
    int32 pre = 21;
    emit_before 11; // -> PRE: 11, then BODY: 11
    println("PRE_KEEP: ", pre); // -> PRE_KEEP: 21 (macro-local $pre does not collide)

    post_emit 9;                // -> POST: 10
    return 0;
}
```

In a user-defined attribute, the body is split at `return in { ... }`, so an `in { ... }` block after the replacement emits after the target:

```rust
attribute emit_around for item : [fn] -> {
    in {                         // emitted BEFORE the target
        fn helper_before() -> void { println("BEFORE"); }
    }
    return in {                  // replaces the target
        fn replaced_target() -> void { println("TARGET"); }
    }
    in {                         // emitted AFTER the target
        fn helper_after() -> void { println("AFTER"); }
    }
}
```

A macro body must emit syntax. Returning an ordinary runtime expression is rejected, and function-style macro return types are not supported:

```rust
// Error: function-style macro return types are not supported
macro double_value [value: int32] -> int32 {
    return value * 2;
}
```

Conditional emission uses an in-place block:

```rust
macro emit_condition = (condition: bool) -> {
    if (condition) {
        return in {
            {{
                if (true) {
                    in {
                        println("true branch emitted");
                    }
                }
            }}
        }
    } else {
        return in {
            {{
                if (true) {
                    in {
                        println("false branch emitted");
                    }
                }
            }}
        }
    }
};

emit_condition(true);
```

## Macro declaration forms

```rust
// Bracket pattern
macro emit_metric[service: str, metric: str, val: int32] -> {
    return in {
        println("METRIC: ", service, ".", metric, " = ", val);
    }
}

// Parameterized form with `=`
macro test_micro_in_compile = () -> {
    @compile::print_line("test_micro_in_compile");
};

// Parenthesized form
macro emit_condition(condition: bool) -> {
    if (condition) {
        return in { println("true"); }
    }
    return in { println("false"); }
};

fn main() -> int32 {
    emit_metric "auth", "latency_ms", 45;
    emit_condition(true);
    return 0;
}
```

The bracket form matches syntax without parentheses; the parenthesized form is called with `name(args)`.

## Repetition

Repetition captures match a repeated sequence. A comma- or semicolon-separated argument list becomes parallel arrays:

```rust
import std::collections::*;

fn main() -> int32 {
    HashMap<str, int32> scores = new HashMap<str, int32>();
    scores {
        "alice" : 90,
        "bob" : 85,
        "carol" : 95,
    };
    println(scores.get("alice").get_or(0)); // -> 90
    return 0;
}
```

The `std::collections` `_map_` macro matches `[map: ident]{ [ [key: K]&[:][val: V] ] }` and loops over the captured `key` and `val` arrays. Semicolon separators work the same way, and a trailing comma is accepted both with and without an explicit optional separator pattern.

## `using` range macros

`std::range` defines infix `..` macros:

```rust
import std::range::*;

for r in 0..10 {
    print(r, " "); // -> 0 1 2 3 4 5 6 7 8 9
}
```

`..` expands to `range(start, end)` through `_range_` pattern macros. `range(...)` accepts integers, characters, and floats, with an optional step; the end value is excluded.

## Hygiene and scope

- Template-local names prefixed with `$` are hygienized: each expansion gets a fresh name. Use this for locals such as `$index` or `$tmp` in a template.
- Unprefixed locals emitted by a macro trigger a warning; they are not hygienized and can collide with the caller.
- Captured arguments are substituted at the call site, and the emitted program is checked in the call-site scope.
- Nested and recursive expansion works. Expansion diagnostics keep both call-site and definition-site spans.
- General definition-site resolution of free identifiers across modules is not implemented yet.
- `in { ... }` statements use the same `$` hygiene rules as other emitted template code.

## Attributes, sealing, and imports

- `public macro` exports a macro to importing modules (`public macro` import works today; a broader macro import/export redesign is planned).
- `#[sealed]` prevents a macro from being overloaded.
- `#[override]` applies to macro overriding (see [Attributes](attributes.md)).
- `#[attribute(item : fn)]` exposes a macro or compile-time function as a user attribute.
- `@compile::...` calls and compile-time blocks work inside macro bodies.
- `_ffi_scope_` in `std::document` is a sealed macro backing `@dependency`, `@html`, `@json`, `@toml`, and `@xml`.

## Matching rules and limits

- Keyword-led literal branches commit after their leading literal matches.
- Matching backtracks with a 16-step bound; a 300-level nested macro stress case terminates within the bound.
- Declaration-time registration rejects equal-specificity overlaps between conservative token-class witnesses, including when there are no call sites.
- Macros are selected syntactically, before type inference. If same-shape typed captures are ambiguous, compilation rejects the call.
- Unknown characters remain lexer errors unless consumed by a registered foreign-token macro or contained in a supported token-stream fence.

<a id="same-shape-typed-overloads"></a>

## Same-shape typed overloads (deferred)

Macro selection is syntactic and happens before semantic analysis infers capture types. Same-shape patterns such as `[value: int32]` and `[value: str]` can pass declaration-time checks, but a call can still be ambiguous. A `[cond: bool]` capture supplied an integer is matched syntactically and rejected later when the expanded program is type-checked.

Pass-2 type-directed dispatch for same-shape typed captures is **planned, not implemented**. Identical same-shape, same-type patterns are still rejected as ambiguous. This limitation is tracked in the [Roadmap](../roadmap.md) and [Backends & Known Limitations](../backends.md).

## Related pages

- [Attributes](attributes.md) — built-in and user-defined attributes.
- [Compile-Time Execution](compile-time.md) — `@compile` blocks and namespaces.
- [Modules](modules.md) — module and namespace syntax.
- [Range](../stdlib.md#std-range) — `range(...)` and `..`.
