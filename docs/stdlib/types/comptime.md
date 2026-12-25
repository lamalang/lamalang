# std::types::comptime

Compile-time token utilities. `TokenKind`, `Token`, `TokenStream`, and `MemberType` are declared inside `public @compile ::`, so they exist only during compile-time evaluation. `Token` and `TokenStream` values come from token-stream fences and are hydrated from the lexer's token trees.

```rust
import std::fmt::*;
import std::types::comptime::*;

macro check_tokens = () -> {
    auto ts = #{ 123 + "hi" };
    auto toks = ts.tokens();
    if (toks.len == 3) {
        @compile::print_line("COUNT_OK");
    }
    if (toks[0].kind == TokenKind::LiteralInt && toks[0].kind.value == 123) {
        @compile::print_line("INT_OK");
    }
    return in { println("DONE"); }
}

fn main() -> int32 {
    check_tokens();
    return 0;
}
```

## `TokenKind`

Enum variants: `Ident(str)`, `Keyword(str)`, `LiteralInt(int64)`, `LiteralFloat(float64)`, `LiteralStr(str)`, `LiteralChar(char)`, `LiteralBool(bool)`, `Operator(str)`, `Delimiter(str)`, `Group(Token[])`, `Comment(str)`, `Unknown(str)`, `Eof`.

## `Token`

Blueprint fields: `kind: TokenKind`, `text: str`, `line: usize`, `col: usize`.

| Method | Signature |
| --- | --- |
| `kind_name` | `kind_name() -> str` |
| `is_ident` | `is_ident() -> bool` |
| `is_keyword` | `is_keyword() -> bool` |
| `is_literal` | `is_literal() -> bool` — true for int, float, string, char, and bool literals |
| `is_operator` | `is_operator() -> bool` |
| `is_delimiter` | `is_delimiter() -> bool` |
| `is_group` | `is_group() -> bool` |
| `is_unknown` | `is_unknown() -> bool` |
| `is_eof` | `is_eof() -> bool` |
| `payload` | `payload() -> unknown` |
| `as_str` | `as_str() -> str` — returns `text` |

## `TokenStream`

Blueprint fields: `tokens: Token[]`, `source: str`.

| Method | Signature |
| --- | --- |
| `len` | `len() -> usize` |
| `is_empty` | `is_empty() -> bool` |
| `nth` | `nth(idx: usize) -> Option<Token>` |
| `tokens` | `tokens() -> Token[]` |
| `as_str` | `as_str() -> str` — returns `source` |
| `concat` | `concat(other: TokenStream) -> TokenStream` |

## `MemberType`

Blueprint fields: `name: char[]`, `ty: type`.

## Compile-time intrinsics

Declared inside `@compile` and available to compile-time code that imports this module:

| Intrinsic | Signature |
| --- | --- |
| `@compile::access` | `access<T>(obj: T, member: MemberType) -> unknown*`, `access<T>(obj: T, member: str) -> unknown*` |
| `@compile::token_kind` | `token_kind(t: unknown) -> str` |
| `@compile::token_payload` | `token_payload(t: unknown) -> unknown` |
| `@compile::tokenstream_concat` | `tokenstream_concat(a: TokenStream, b: TokenStream) -> TokenStream` |

## Related

- [Compile-Time Execution](../../language/compile-time.md)
- [Macros](../../language/macros.md) — token-stream captures.
