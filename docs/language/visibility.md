# Visibility

Every declaration is private by default. Use `public`, `private`, or `protected` to set who can use a declaration or member.

## Visibility keywords

| Keyword | Scope |
| --- | --- |
| `public` | Any caller, including code in other modules. |
| `private` | The declaring type or module only. |
| `protected` | The declaring type and types that extend it with `#[extend(...)]`. |

## Struct fields

Inline and block forms are both valid:

```rust
struct Vault -> {
    public int32 code = 0;
    private int32 secret = 0;
    protected int32 internal_id = 0;

    public -> {
        int32 shown = 0;
    }
    private -> {
        int32 hidden = 0;
    }
    protected -> {
        int32 sub_code = 0;
    }
}

impl Vault -> {
    fn setup() -> void {
        this.code = 10;
        this.secret = 20;
        this.internal_id = 30;
        this.shown = 40;
        this.hidden = 50;
        this.sub_code = 60;
    }
    fn total() -> int32 {
        return this.code + this.secret + this.internal_id + this.shown + this.hidden + this.sub_code;
    }
}
```

- A method inside `impl Vault` can read and write all three sections of `Vault`.
- Code outside the type can read and write `public` members only.
- A type that extends `Vault` can use `protected` members.
- Spreading a struct with private fields outside its `impl` block is rejected (`Vault{...v}`).

Access from outside the allowed scope fails at compile time:

```rust
// Semantic Error: Cannot access private member 'secret'
println(v.secret);

// Semantic Error: Cannot access protected member 'internal_id'
println(v.internal_id);
```

## Methods and type members

`public` and `private` apply to functions, structs, blueprints, enums, `impl` methods, and module declarations:

```rust
public fn connect() -> void { }
private fn connect_local() -> void { }
public blueprint User -> { }
```

## Modules

Module declarations are private by default. Public module members are visible to importing code; private and protected details stay inside the declaring module or type.

```rust
public api :: {
    public -> {
        fn list_users() -> void { }
    }
    private -> {
        fn hash_password() -> str { return ""; }
    }
}
```

`public import other;` re-exports a module. See [Modules](modules.md#imports) for import forms.

## Related pages

- [Modules](modules.md) — imports, `using`, inline module blocks, and `::`.
- [Structs & Objects](objects.md) — struct declarations and inheritance.
- [Attributes](attributes.md) — `#[extend]`, `#[override]`, `#[sealed]`, and `#[abstract]`.
