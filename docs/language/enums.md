# Enums

An enum declares a set of variants. Variants can be plain, tuple-payload, or struct-payload. Matching syntax is covered on [Pattern Matching](pattern-matching.md).

## Basic enums

```rust
enum Status {
    Active,
    Inactive,
    Pending(int32),
}

Status s1 = Status::Active;
Status s3 = Status::Pending(404);
```

Variants can be plain (`Active`), tuple-payload (`Pending(int32)`), or struct-payload.

## Importing variants with `using`

Inside a function, `using EnumName;` brings variants into scope:

```rust
fn check() -> void {
    using Status;

    Status s1 = Active;
    Status s3 = Pending(404);

    match (s1) -> {
        Active => {
            println("s1: Active");
        }
        _ => {
            println("s1: Other");
        }
    }
}
```

## Struct-payload enums

Use `enum Name -> { ... }` when variants have named fields:

```rust
enum AppEvent -> {
    Click {
        int32 x;
        int32 y;
    },
    Quit,
}

AppEvent ev = AppEvent::Click { x = 15, y = 25 };
```

Construct struct-payload variants with `Enum::Variant { field = value }`. See [Pattern Matching](pattern-matching.md#struct-payload-patterns) for matching these variants.

## Underlying integer types and casting

An enum can declare an underlying integer type. Cast a variant with `as`:

```rust
enum SimpleSeq : int32 {
    [+10];
    A,
    B,
    C,
}

int32 a = SimpleSeq::A as int32; // 0
int32 b = SimpleSeq::B as int32; // 10
int32 c = SimpleSeq::C as int32; // 20
```

`int64` works the same way:

```rust
enum MidChangeSeq : int64 {
    [+10];
    A,
    B,
    C,
    D,
    [+5];
    E,
    F,
}

int64 d = MidChangeSeq::D as int64; // 30
int64 e = MidChangeSeq::E as int64; // 35
int64 f = MidChangeSeq::F as int64; // 40
```

## Indexed enums and lookup

Enums with an underlying type can assign explicit sparse keys with `[key] = Variant`:

```rust
enum X : uint8 {
    [0] = A,
    [31] = B {
        int32 x;
        int32 y;
    },
    [99] = C(int32),
}

println(X[0]); // -> A
```

A string-backed enum (`: str`) can be looked up by key. Dynamic lookup constructs the variant and accepts a payload:

```rust
enum Document : str {
    ["html"] = Html(DocumentPayload),
    ["json"] = Json(DocumentPayload),
    ("raw")  = Raw(DocumentPayload),
    ["toml"] = Toml(DocumentPayload),
}

Document d1 = Document["html"](payload);   // Html
Document d2 = Document["json"](payload);   // Json
Document d3 = Document["toml"](payload);   // Toml
Document d4 = Document["xyz"](payload);    // unknown key -> Raw (parenthesized default key)
```

The key may also come from a runtime variable, for example `Document[ext](payload)`. Unknown keys select the variant marked with the parenthesized key, here `Raw`.

`#[auto_key(lower)]` and `#[auto_key(upper)]` fill string keys from variant names; `#[default_type(T)]` gives payload-less variants a tuple payload of type `T`. See [Attributes](attributes.md).

## Step sequences, jumps, and `continue;`

An enum with an integer backing type can auto-number variants with a step `[+N];`. A manual key `[55] = D` assigns one variant. `continue;` resumes numbering from the counter value saved before the manual jump. A new `[+N];` changes the step from that point.

### Case 1: basic step

```rust
enum SimpleSeq : int32 {
    [+10];
    A,
    B,
    C,
}

// A = 0, B = 10, C = 20
```

### Case 2: manual jump and `continue;`

```rust
enum ContinueSeq : int32 {
    [+10];
    A,
    B,
    C,
    [55] = D,
    continue;
    E,
    F,
}

// A = 0, B = 10, C = 20, D = 55, E = 30, F = 40
```

`continue;` restores the pre-jump counter, so `E` and `F` continue from `C` (`20 + 10`, `30 + 10`).

### Case 3: manual jump and new step

```rust
enum ChangeStepSeq : int32 {
    [+10];
    A,
    B,
    C,
    [55] = D,
    [+5];
    E,
    F,
}

// D = 55, E = 60, F = 65
```

The new step counts from the manually assigned key.

### Case 4: mid-sequence step change without a jump

```rust
enum MidChangeSeq : int64 {
    [+10];
    A,
    B,
    C,
    D,
    [+5];
    E,
    F,
}

// A = 0, B = 10, C = 20, D = 30, E = 35, F = 40
```

## Variant `impl` blocks

Attach methods to one variant with `impl Enum::Variant`:

```rust
enum Operation {
    Success(int32),
    Fail {
        int32 code;
    },
}

impl Operation::Fail {
    fn is_critical() -> bool {
        return this.code > 500;
    }
}

Operation op = Operation::Fail { code = 505 };
println(op.is_critical()); // -> true
```

## `enum` vs `struct`

- A plain `enum Name { ... }` uses unit and tuple variants.
- `enum Name -> { ... }` supports struct-style payload variants with named fields.
- Match exhaustively or add a `_` fallback.

## Standard-library enums

Built-in enums include `Option<T>`, `Result<T, E = char[]>`, `Backend`, `System`, `CompilerFlag`, and `Document`. See [Errors](errors.md), [Compile-Time Execution](compile-time.md), and [std::document](../stdlib/document.md).
