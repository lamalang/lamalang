# Macros

Lama macros match source syntax and can return syntax for insertion at the call site. Expansion runs before backend code generation; injected code is subsequently checked and lowered like the surrounding program.

## Declaration and expansion

Use `return in { ... }` to emit a statement or expression block. A macro may have an optional return-type hint, and a named macro may use the optional `=` form. These are not function-style value returns: a macro body that returns an ordinary expression instead of injected syntax is rejected.

```fast
macro double_val(value: int32) -> int32 {
    return in {
        value * 2
    }
}
```

This syntax follows the passing value macro in `tests/03_functions_and_overloading.lc`. `{{ ... }}` is an existing in-place compile-time block; it can choose emitted branches and splice nested `in { ... }` or `return in { ... }` blocks at the same template position.

## Foreign-token example

The named macro below follows `tests/29_macro_unknown_and_inplace.lc`. Its name is part of the call; writing only `π` does not invoke this named macro.

```fast
import std::fmt::*;

macro foreign_pi &&[π] -> {
    return in {
        println("foreign expression token matched");
    }
};

fn main() -> int32 {
    foreign_pi π;
    return 0;
}
```

## Implemented matching rules

- **Name anchoring:** A named macro whose name is not wrapped in leading and trailing underscores requires its own name at the call site. For example, `foreign_pi π` invokes `macro foreign_pi &&[π]`; the bare `π` does not. `_..._` pattern-macro names have no implicit name anchor and need a concrete pattern head; an unanchored `*[...]` or bare `^[...]` is rejected.
- **Bare anchors and scope:** A bare single-name macro conflicts with a global of the same name in the current or imported public scope. Local variables and parameters may shadow that name.
- **Literal syntax:** Keywords and punctuation used as literal pattern items require an explicit `&` prefix, such as `&in` or `&[,]`.
- **Foreign tokens:** `&&[...]` matches one or more exact consecutive non-ASCII `TokenKind::Unknown` lexemes. A named form is indexed by the foreign token but still requires its macro name; only an `_..._` form can match the foreign token by itself. Unknown tokens remain errors unless consumed by a registered macro or contained in a supported token-stream fence.
- **Alternations:** Tagged alternations bind a zero-based `usize` branch index; when the alternation is optional, the binding is `Option<usize>`. Captures cannot be mixed flat with raw `&[...]` branches in the same alternation.
- **Hygiene:** Template-local names prefixed with `$` receive fresh names through `hygienize_macro_template`. Emitted unprefixed locals trigger a warning. A 10-case fixture covers macro-local isolation, caller capture, nested and recursive expansion, in-place insertion, loops, imported macros, and user attributes. General definition-site resolution for free identifiers across modules remains future work.
- **Expansion diagnostics:** Expansion provenance retains call-site and definition-site spans; `fail_48` and `fail_79` cover errors that report both locations.
- **`R2` bounded matching:** Backtracking and nested optional/alternation exploration have a 16-step bound. Literal-led branches commit after their leading literal matches, retaining a deepest expected-item diagnostic. A 300-level stress case checks bounded termination.
- **`R4` repetition:** Repetition accepts comma and semicolon separators. A trailing comma is currently accepted both with and without an explicit optional `&[,]?` pattern. Repeated captures are parallel arrays rather than per-iteration records; this describes current behavior, not a guarantee that every future repetition form will be supported.
- **`R8` registration conflicts:** Declaration-time analysis compares conservative token-class witnesses through a horizon of `k = 4` and rejects equal-specificity overlaps, including when there are no call sites. Sealed and overriding macros follow their dedicated rules; distinct concrete typed capture signatures are exempt from this static conflict check.

## Deferred: `R5` type-directed dispatch

Macro selection is syntactic and happens before semantic analysis infers capture types. Same-shape patterns such as `[value: int32]` and `[value: str]` can pass declaration-time checks, but a call may still be ambiguous; `fail_92` covers this limitation. A `[cond: bool]` capture supplied an integer is matched syntactically and rejected later when the expanded program is type-checked. Pass-2 type-directed dispatch is planned, not implemented; `fail_74` continues to reject identical same-shape, same-type patterns as ambiguous.

## Modules and restrictions

`public macro` exports a pattern to importing modules. This import mechanism exists today; a broader macro import/export and controlled core-syntax-overloading redesign is planned. Block and object captures require explicit delimiters, and expanded syntax must be valid in the call-site scope.

