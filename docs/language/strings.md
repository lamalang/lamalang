# Strings

`str` is the native string type in Lama. `char` is a single narrow character, `uchar` and `ustr` cover Unicode code units, and `std::string` provides a heap-allocated string object.

## `str` basics

```rust
str greeting = "Hello";
str message = greeting + ", Lama!";
println(message);      // -> Hello, Lama!
println(greeting[0]);  // -> H
println(greeting.len); // -> 5
```

- `+` concatenates strings.
- Indexing a `str` yields a `char`.
- `.len` counts **bytes** (C-style `str` semantics); `.is_empty()` returns `true` for an empty string.
- `str` values compare with `==` and `!=`.
- A string literal can initialize a `char[]` buffer: `char message[] = "text";`.
- `\xNN` accepts two hex digits (`00`–`FF`). `str` is a UTF-8 byte string: `\x00`–`\x7F` are single ASCII bytes, and `\x80`–`\xFF` encode the code point `U+00NN` as a two-byte UTF-8 sequence consistently across interpreter, C++, and C99 (raw single-byte storage for `\x80`–`\xFF` is deferred to the Alpha fat-slice pass).
- Physical newlines are allowed inside `"..."` string literals; CRLF source line endings are normalized to `\n`.

## String interpolation and raw templates

A double-quoted string interpolates expressions inside doubled opening and closing braces. Single braces stay literal without escaping. Prefix doubled braces with a backslash to keep them literal. Nested string/char literals, comments, and balanced brace blocks inside an interpolation are respected. Physical multiline strings may contain interpolations, and syntax errors inside an expression report the real source line and column.

A `#{ ... }` raw template interpolates the same way and keeps the surrounding text as written:

```rust
int32 count = 42;
str name = "Ada";
str s = "Hello {{ name }}, count is {{ count }}!";
println(s); // -> Hello Ada, count is 42!

str t = #{ Value: {{ count + 8 }} };
println(t); // ->  Value: 50

str literal_braces = "\{{ not interpolated }}"; // -> {{ not interpolated }}
str multi = "line 1
{{ count }}
line 3";
```

`u"..."` (`ustr`) literals are **not** interpolated; doubled braces inside them are literal text.

## Character methods

`char` values provide:

```rust
char c = '5';
bool digit = c.is_digit();      // true
bool alpha = c.is_alpha();      // false
char letter = 'a';
char upper = letter.to_upper(); // A
char lower = 'Z'.to_lower();    // z
bool space = ' '.is_whitespace(); // true
```

Available methods: `is_digit()`, `is_alpha()`, `is_alphanumeric()`, `is_whitespace()`, `is_space()`, `to_upper()`, `to_lower()`, `to_int()`, `to_hex()`, and `to_bin()`.

## `char[]` helpers

`char[]` values created from strings add string helpers:

```rust
str line = "a 5";
bool ok = line[0].is_alpha() && line[1].is_whitespace() && line[2].is_digit();

char sliced[] = line.slice(0, 2);
println(sliced.len); // -> 2
```

Available helpers: `to_upper()`, `to_lower()`, `trim()`, `trim_start()`, `trim_end()`, `trim_chars(chars)`, `split(delimiter)`, `to_hex()`, and `to_bin()`.

## Unicode: `uchar` and `ustr`

```rust
uchar u1 = '🔥';
bool same = (u1 == '🔥'); // true

array<uchar> u_msg = u"Hello World 🚀";
ustr original_u = u"Lama 🚀";
println(original_u.len);    // -> 6
println(original_u[0]);     // -> L

str as_utf8 = original_u as str;
ustr as_unicode = "Lama" as ustr;
```

- `u"..."` produces a Unicode string literal; `u'...'` produces an explicit `uchar` literal.
- `u"..."` (`ustr`) is Rust-style UTF-8 text: `ustr.len` counts **Unicode scalar values**, not bytes.
- `\xNN` in `u"..."` accepts ASCII escapes `00`–`7F` only. `\x80`–`\xFF` is rejected with a lexer error because `ustr` is UTF-8 and `\xNN` is ASCII-only.
- `str` and `ustr` convert explicitly with `as`; `ustr` does not interpolate doubled-brace expressions.
- `array<char>` and `array<uchar>` values can be concatenated with `+`.

## Numeric parsing and formatting

`std::string` provides two helpers for numeric text:

```rust
import std::string::*;

int32 bin1 = numberfy("0b1010");       // 10
int32 bin2 = numberfy("-0B1111");      // -15
str s_bin = stringify(10, 2, 8);       // "00001010"
str s_hex = stringify(-1, 16, 4);      // "FFFF"
str s_dec = stringify(-42, 10, 0);     // "-42"
```

`numberfy(text)` parses a numeric literal, including `0b`/`0B` prefixes and a leading sign. `stringify(value, base, width)` formats `value` in `base` with a minimum `width`.

## `std::string` object

`std::string` provides a heap-allocated `string` blueprint for mutable string state:

```rust
import std::string::*;
import std::fmt::*;

string s1 = new string("Hello");
string s2 = new string("World");
println("s1: ", s1.as_str(), ", s2: ", s2.as_str()); // -> s1: Hello, s2: World
```

Methods: `init()`, `init(s: str)`, `get_buffer()`, `size()`, `len()`, `cap()`, `as_str()`, `is_empty()`, and `push(c: char)`. Handles: `display()`, `drop()`, `arrow(arr: char[])`, `arrow_assign(arr: char[])`, `add<T>(s: T[])`, and `index_access(index: int32)`.

## Related pages

- [Collections](collections.md) — arrays, `list<T>`, `HashMap<K, V>`, `HashSet<T>`, ranges, and tuples.
- [Types](types.md) — primitive type names and conversions.
- [Standard Library](../stdlib.md) — `std::string` and other modules.
