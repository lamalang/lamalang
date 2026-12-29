use crate::frontend::parser::ast::{
    Attribute, BaseType, Decl, EitherBlock, EnumVariantPayload, Expr, ForeignChunk, Stmt,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttributeKind {
    Extend,
    Instance,
    Scoped,
    Dot,
    Abstract,
    Sealed,
    Override,
    AutoKey,
    DefaultType,
    Inline,
    Run,
    ReprC,
    Packed,
    ExternName,
    Deprecated,
    MustUse,
    Test,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeTarget {
    Struct,
    Impl,
    ImplFn,
    ImplConst,
    Fn,
    Enum,
    Macro,
    Define,
}

#[derive(Debug, Clone, Copy)]
struct Spec {
    kind: AttributeKind,
    name: &'static str,
    targets: &'static [AttributeTarget],
    min_args: usize,
    max_args: usize,
}

const STRUCT: &[AttributeTarget] = &[AttributeTarget::Struct];
const METHOD: &[AttributeTarget] = &[AttributeTarget::ImplFn];
const FN: &[AttributeTarget] = &[AttributeTarget::Fn, AttributeTarget::ImplFn];
const ENUM: &[AttributeTarget] = &[AttributeTarget::Enum];

const SPECS: &[Spec] = &[
    Spec {
        kind: AttributeKind::Extend,
        name: "extend",
        targets: STRUCT,
        min_args: 1,
        max_args: 1,
    },
    Spec {
        kind: AttributeKind::Instance,
        name: "instance",
        targets: METHOD,
        min_args: 0,
        max_args: 0,
    },
    Spec {
        kind: AttributeKind::Scoped,
        name: "scoped",
        targets: METHOD,
        min_args: 0,
        max_args: 0,
    },
    Spec {
        kind: AttributeKind::Dot,
        name: "dot",
        targets: &[AttributeTarget::ImplFn, AttributeTarget::ImplConst],
        min_args: 0,
        max_args: 0,
    },
    Spec {
        kind: AttributeKind::Abstract,
        name: "abstract",
        targets: METHOD,
        min_args: 0,
        max_args: 0,
    },
    Spec {
        kind: AttributeKind::Sealed,
        name: "sealed",
        targets: &[AttributeTarget::ImplFn, AttributeTarget::Macro],
        min_args: 0,
        max_args: 0,
    },
    Spec {
        kind: AttributeKind::Override,
        name: "override",
        targets: &[AttributeTarget::ImplFn, AttributeTarget::Macro],
        min_args: 0,
        max_args: 0,
    },
    Spec {
        kind: AttributeKind::AutoKey,
        name: "auto_key",
        targets: ENUM,
        min_args: 0,
        max_args: 1,
    },
    Spec {
        kind: AttributeKind::DefaultType,
        name: "default_type",
        targets: ENUM,
        min_args: 1,
        max_args: 1,
    },
    Spec {
        kind: AttributeKind::Inline,
        name: "inline",
        targets: FN,
        min_args: 0,
        max_args: 0,
    },
    Spec {
        kind: AttributeKind::Run,
        name: "run",
        targets: FN,
        min_args: 1,
        max_args: 1,
    },
    Spec {
        kind: AttributeKind::ReprC,
        name: "repr",
        targets: STRUCT,
        min_args: 1,
        max_args: 1,
    },
    Spec {
        kind: AttributeKind::Packed,
        name: "packed",
        targets: STRUCT,
        min_args: 0,
        max_args: 0,
    },
    Spec {
        kind: AttributeKind::ExternName,
        name: "extern_name",
        targets: FN,
        min_args: 1,
        max_args: 1,
    },
    Spec {
        kind: AttributeKind::Deprecated,
        name: "deprecated",
        targets: &[
            AttributeTarget::Struct,
            AttributeTarget::Fn,
            AttributeTarget::ImplFn,
            AttributeTarget::Enum,
        ],
        min_args: 0,
        max_args: 1,
    },
    Spec {
        kind: AttributeKind::MustUse,
        name: "must_use",
        targets: &[
            AttributeTarget::Fn,
            AttributeTarget::ImplFn,
            AttributeTarget::Struct,
        ],
        min_args: 0,
        max_args: 0,
    },
    Spec {
        kind: AttributeKind::Test,
        name: "test",
        targets: FN,
        min_args: 0,
        max_args: 0,
    },
];

pub struct AttributeRegistry;

impl AttributeRegistry {
    pub fn resolve(name: &str) -> Option<AttributeKind> {
        SPECS.iter().find(|s| s.name == name).map(|s| s.kind)
    }
    pub fn name(kind: AttributeKind) -> &'static str {
        SPECS
            .iter()
            .find(|s| s.kind == kind)
            .map_or("unknown", |s| s.name)
    }
    pub fn has(attributes: &[Attribute], kind: AttributeKind) -> bool {
        attributes
            .iter()
            .any(|a| Self::resolve(&a.name) == Some(kind))
    }

    pub fn validate(attributes: &[Attribute], target: AttributeTarget) -> Result<(), String> {
        for a in attributes {
            let Some(spec) = SPECS.iter().find(|s| s.name == a.name) else {
                return Err(Self::diagnostic(
                    a,
                    format!("unknown attribute '#[{}]'", a.name),
                ));
            };
            if !spec.targets.contains(&target) {
                return Err(Self::diagnostic(
                    a,
                    format!("attribute '#[{}]' is not valid on {:?}", spec.name, target),
                ));
            }
            if a.args.len() < spec.min_args || a.args.len() > spec.max_args {
                return Err(Self::diagnostic(
                    a,
                    format!(
                        "attribute '#[{}]' expects {}..={} argument(s), got {}",
                        spec.name,
                        spec.min_args,
                        spec.max_args,
                        a.args.len()
                    ),
                ));
            }
            if spec.kind == AttributeKind::ReprC
                && !matches!(a.args.first(), Some(Expr::Identifier(v)) if v == "C")
            {
                return Err(Self::diagnostic(
                    a,
                    "#[repr] currently accepts only repr(C)".into(),
                ));
            }
            if spec.kind == AttributeKind::AutoKey
                && a.args.first().is_some_and(
                    |arg| !matches!(arg, Expr::Identifier(v) if v == "lower" || v == "upper"),
                )
            {
                return Err(Self::diagnostic(
                    a,
                    "#[auto_key] accepts only lower or upper".into(),
                ));
            }
            if spec.kind == AttributeKind::ExternName
                && !matches!(a.args.first(), Some(Expr::LiteralString(v)) if !v.is_empty())
            {
                return Err(Self::diagnostic(
                    a,
                    "#[extern_name] requires a non-empty string literal".into(),
                ));
            }
            if spec.kind == AttributeKind::Deprecated
                && a.args
                    .first()
                    .is_some_and(|arg| !matches!(arg, Expr::LiteralString(_)))
            {
                return Err(Self::diagnostic(
                    a,
                    "#[deprecated] requires an optional string literal".into(),
                ));
            }
        }
        Ok(())
    }
    pub fn run_target(a: &Attribute) -> Option<&str> {
        match Self::resolve(&a.name) {
            Some(AttributeKind::Run) => match a.args.first() {
                Some(Expr::Identifier(s) | Expr::LiteralString(s)) => Some(s),
                _ => None,
            },
            Some(AttributeKind::Test) => Some("test"),
            _ => None,
        }
    }
    pub fn validate_main(name: &str, attributes: &[Attribute]) -> Result<(), String> {
        if name == "main" {
            for a in attributes {
                if matches!(
                    Self::resolve(&a.name),
                    Some(
                        AttributeKind::Abstract
                            | AttributeKind::Override
                            | AttributeKind::Instance
                            | AttributeKind::Scoped
                            | AttributeKind::Dot
                            | AttributeKind::Run
                            | AttributeKind::Test
                    )
                ) {
                    return Err(Self::diagnostic(
                        a,
                        format!("attribute '#[{}]' is forbidden on fn main", a.name),
                    ));
                }
            }
        }
        Ok(())
    }
    fn diagnostic(a: &Attribute, message: String) -> String {
        format!(
            "Semantic Error: {} (span {}..{})",
            message, a.span.lo, a.span.hi
        )
    }
}

/// Resolve all declarations' built-in attributes before semantic analysis or code generation.
pub fn evaluate_program_attributes(asts: &mut [&mut Vec<Stmt>]) -> Result<(), String> {
    for ast in asts.iter_mut() {
        evaluate_attributes_local(ast.as_mut_slice())?;
    }
    let mut structs = std::collections::HashMap::new();
    for ast in asts.iter() {
        collect_struct_decls(ast.as_slice(), &mut structs);
    }
    let mut cache = std::collections::HashMap::new();
    for ast in asts.iter_mut() {
        flatten_structs(ast.as_mut_slice(), &structs, &mut cache)?;
    }
    lower_inherited_impls(asts, &structs)?;
    lower_impl_member_attributes(asts)?;
    check_field_method_collisions(asts)?;
    emit_attribute_usage_warnings(asts);
    for ast in asts.iter_mut() {
        clear_builtin_attributes(ast.as_mut_slice());
    }
    Ok(())
}

fn evaluate_attributes_local(ast: &mut [Stmt]) -> Result<(), String> {
    let mut aliases = std::collections::HashMap::new();
    for stmt in ast.iter() {
        if let Stmt::Declaration(decl) = stmt {
            collect_attribute_aliases(decl, &mut aliases);
        }
    }
    if !aliases.is_empty() {
        for stmt in ast.iter_mut() {
            if let Stmt::Declaration(decl) = stmt {
                expand_decl_aliases(decl, &aliases)?;
            }
        }
    }

    let mut sealed_macros = std::collections::HashMap::new();
    for stmt in ast.iter() {
        if let Stmt::Declaration(Decl::MacroDecl {
            name, attributes, ..
        }) = stmt
        {
            if let Some((_, sealed_span)) = sealed_macros.get(name) {
                let span = attributes
                    .iter()
                    .find(|a| AttributeRegistry::resolve(&a.name) == Some(AttributeKind::Sealed))
                    .map(|a| a.span)
                    .unwrap_or(*sealed_span);
                return Err(format!(
                    "Semantic Error: macro '{}' cannot overload a #[sealed] macro (span {}..{})",
                    name, span.lo, span.hi
                ));
            }
            if let Some(sealed) = attributes
                .iter()
                .find(|a| AttributeRegistry::resolve(&a.name) == Some(AttributeKind::Sealed))
            {
                sealed_macros.insert(name.clone(), ((), sealed.span));
            }
        }
    }
    for stmt in ast {
        if let Stmt::Declaration(decl) = stmt {
            evaluate_decl(decl, false, false)?;
        }
    }
    Ok(())
}

fn collect_attribute_aliases(
    decl: &Decl,
    aliases: &mut std::collections::HashMap<String, Vec<Attribute>>,
) {
    match decl {
        Decl::DefineDecl {
            name,
            attribute_alias,
            ..
        } if !attribute_alias.is_empty() => {
            aliases.insert(name.clone(), attribute_alias.clone());
        }
        Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
            for item in decls {
                collect_attribute_aliases(item, aliases);
            }
        }
        _ => {}
    }
}

fn expand_attribute_list(
    attributes: &mut Vec<Attribute>,
    aliases: &std::collections::HashMap<String, Vec<Attribute>>,
    visiting: &mut std::collections::HashSet<String>,
) -> Result<(), String> {
    let original = std::mem::take(attributes);
    for attr in original {
        if attr.args.is_empty()
            && let Some(expanded) = aliases.get(&attr.name)
        {
            if !visiting.insert(attr.name.clone()) {
                return Err(format!(
                    "Semantic Error: cyclic attribute alias '{}' (span {}..{})",
                    attr.name, attr.span.lo, attr.span.hi
                ));
            }
            let mut nested = expanded.clone();
            expand_attribute_list(&mut nested, aliases, visiting)?;
            visiting.remove(&attr.name);
            attributes.extend(nested);
            continue;
        }
        attributes.push(attr);
    }
    Ok(())
}

fn expand_decl_aliases(
    decl: &mut Decl,
    aliases: &std::collections::HashMap<String, Vec<Attribute>>,
) -> Result<(), String> {
    let mut visiting = std::collections::HashSet::new();
    match decl {
        Decl::StructDecl {
            attributes,
            public_block,
            private_block,
            protected_block,
            handle_block,
            static_block,
            ..
        } => {
            expand_attribute_list(attributes, aliases, &mut visiting)?;
            for member in public_block
                .iter_mut()
                .chain(private_block)
                .chain(protected_block)
                .chain(handle_block)
                .chain(static_block)
            {
                expand_decl_aliases(member, aliases)?;
            }
        }
        Decl::ImplDecl {
            attributes,
            methods,
            handle_block,
            static_block,
            ..
        } => {
            expand_attribute_list(attributes, aliases, &mut visiting)?;
            for member in methods.iter_mut().chain(handle_block).chain(static_block) {
                expand_decl_aliases(member, aliases)?;
            }
        }
        Decl::FnDecl { attributes, .. }
        | Decl::EnumDecl { attributes, .. }
        | Decl::MacroDecl { attributes, .. }
        | Decl::DefineDecl { attributes, .. } => {
            expand_attribute_list(attributes, aliases, &mut visiting)?;
        }
        Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
            for item in decls {
                expand_decl_aliases(item, aliases)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn evaluate_decl(decl: &mut Decl, in_impl: bool, in_static: bool) -> Result<(), String> {
    match decl {
        Decl::StructDecl {
            attributes,
            parent,
            repr_c,
            is_packed,
            deprecated,
            must_use,
            public_block,
            private_block,
            protected_block,
            handle_block,
            static_block,
            ..
        } => {
            AttributeRegistry::validate(attributes, AttributeTarget::Struct)?;
            *parent = attributes
                .iter()
                .find(|attribute| {
                    AttributeRegistry::resolve(&attribute.name) == Some(AttributeKind::Extend)
                })
                .and_then(|attribute| attribute.args.first())
                .and_then(attribute_type_name);
            *repr_c = AttributeRegistry::has(attributes, AttributeKind::ReprC);
            *is_packed = AttributeRegistry::has(attributes, AttributeKind::Packed);
            *deprecated = deprecated_value(attributes);
            *must_use = AttributeRegistry::has(attributes, AttributeKind::MustUse);
            for member in public_block
                .iter_mut()
                .chain(private_block)
                .chain(protected_block)
                .chain(handle_block)
            {
                evaluate_decl(member, false, false)?;
            }
            for member in static_block.iter_mut() {
                evaluate_decl(member, false, true)?;
            }
        }
        Decl::ImplDecl {
            attributes,
            methods,
            handle_block,
            static_block,
            ..
        } => {
            AttributeRegistry::validate(attributes, AttributeTarget::Impl)?;
            for member in methods.iter_mut().chain(handle_block) {
                evaluate_decl(member, true, false)?;
            }
            for member in static_block.iter_mut() {
                evaluate_decl(member, true, true)?;
            }
        }
        Decl::FnDecl {
            name,
            attributes,
            is_inline,
            is_instance,
            extern_name,
            deprecated,
            must_use,
            is_abstract,
            body,
            ..
        } => {
            let target = if in_impl {
                AttributeTarget::ImplFn
            } else {
                AttributeTarget::Fn
            };
            AttributeRegistry::validate(attributes, target)?;
            AttributeRegistry::validate_main(name, attributes)?;
            *is_inline = AttributeRegistry::has(attributes, AttributeKind::Inline);
            let has_instance = AttributeRegistry::has(attributes, AttributeKind::Instance);
            let has_scoped = AttributeRegistry::has(attributes, AttributeKind::Scoped);
            let has_dot = AttributeRegistry::has(attributes, AttributeKind::Dot);
            if has_instance {
                *is_instance = true;
            }
            if has_instance && has_scoped {
                return Err(AttributeRegistry::diagnostic(
                    attributes
                        .iter()
                        .find(|a| AttributeRegistry::resolve(&a.name) == Some(AttributeKind::Scoped))
                        .unwrap(),
                    "attributes '#[instance]' and '#[scoped]' cannot be combined".to_string(),
                ));
            }
            if has_dot && has_scoped {
                return Err(AttributeRegistry::diagnostic(
                    attributes
                        .iter()
                        .find(|a| AttributeRegistry::resolve(&a.name) == Some(AttributeKind::Dot))
                        .unwrap(),
                    "attributes '#[dot]' and '#[scoped]' cannot be combined".to_string(),
                ));
            }
            if has_scoped && in_static {
                return Err(AttributeRegistry::diagnostic(
                    attributes
                        .iter()
                        .find(|a| AttributeRegistry::resolve(&a.name) == Some(AttributeKind::Scoped))
                        .unwrap(),
                    "attribute '#[scoped]' is not valid on a static item".to_string(),
                ));
            }
            let uses_this = *is_instance || body.iter().any(Stmt::uses_this);
            if has_dot && uses_this {
                return Err(AttributeRegistry::diagnostic(
                    attributes
                        .iter()
                        .find(|a| AttributeRegistry::resolve(&a.name) == Some(AttributeKind::Dot))
                        .unwrap(),
                    "attribute '#[dot]' is only valid on static methods, not instance methods"
                        .to_string(),
                ));
            }
            *extern_name = attributes
                .iter()
                .find(|a| AttributeRegistry::resolve(&a.name) == Some(AttributeKind::ExternName))
                .and_then(|a| match a.args.first() {
                    Some(Expr::LiteralString(s)) => Some(s.clone()),
                    _ => None,
                });
            *deprecated = deprecated_value(attributes);
            *must_use = AttributeRegistry::has(attributes, AttributeKind::MustUse);
            *is_abstract = AttributeRegistry::has(attributes, AttributeKind::Abstract);
        }
        Decl::EnumDecl {
            attributes,
            deprecated,
            variants,
            underlying_type,
            ..
        } => {
            AttributeRegistry::validate(attributes, AttributeTarget::Enum)?;
            *deprecated = deprecated_value(attributes);
            if let Some(a) = attributes
                .iter()
                .find(|a| AttributeRegistry::resolve(&a.name) == Some(AttributeKind::AutoKey))
            {
                if !matches!(underlying_type, Some(BaseType::Str)) {
                    return Err(diagnostic_placeholder(
                        a,
                        "#[auto_key] requires an enum with ': str' backing type",
                    ));
                }
                let mode = a.args.first().and_then(|arg| match arg {
                    Expr::Identifier(s) | Expr::LiteralString(s) => Some(s.as_str()),
                    _ => None,
                });
                for variant in variants.iter_mut() {
                    if !matches!(variant.discriminant, Some(Expr::LiteralString(_))) {
                        let key = match mode {
                            Some("lower") => variant.name.to_lowercase(),
                            Some("upper") => variant.name.to_uppercase(),
                            _ => variant.name.clone(),
                        };
                        variant.discriminant = Some(Expr::LiteralString(key));
                    }
                }
            }
            if let Some(a) = attributes
                .iter()
                .find(|a| AttributeRegistry::resolve(&a.name) == Some(AttributeKind::DefaultType))
            {
                let Some(arg) = a.args.first() else {
                    return Err(diagnostic_placeholder(a, "#[default_type] requires a type"));
                };
                let type_name = match arg {
                    Expr::Identifier(s) | Expr::LiteralString(s) => s,
                    _ => {
                        return Err(diagnostic_placeholder(
                            a,
                            "#[default_type] argument must be a type name",
                        ));
                    }
                };
                let ty = BaseType::from_str(type_name);
                for variant in variants.iter_mut() {
                    if matches!(variant.payload, EnumVariantPayload::None) && !variant.is_default {
                        variant.payload = EnumVariantPayload::Tuple(vec![ty.clone()]);
                        variant.data_type = Some(ty.clone());
                    }
                }
            }
        }
        Decl::MacroDecl {
            attributes, sealed, ..
        } => {
            AttributeRegistry::validate(attributes, AttributeTarget::Macro)?;
            *sealed |= AttributeRegistry::has(attributes, AttributeKind::Sealed);
        }
        Decl::ConstDecl { attributes, .. } => {
            AttributeRegistry::validate(attributes, AttributeTarget::ImplConst)?;
        }
        Decl::DefineDecl { attributes, .. } => {
            AttributeRegistry::validate(attributes, AttributeTarget::Define)?
        }
        Decl::NamespaceDecl { decls, .. } => {
            for item in decls {
                evaluate_decl(item, false, false)?;
            }
        }
        Decl::CompileDecl { decls, .. } => {
            for item in decls {
                evaluate_decl(item, false, false)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn attribute_type_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Identifier(name) => Some(name.clone()),
        Expr::LiteralString(name) => Some(name.clone()),
        Expr::NamespaceAccess {
            namespace,
            property,
        } => match &**property {
            Expr::Identifier(name) => Some(format!("{}::{}", namespace, name)),
            _ => None,
        },
        _ => None,
    }
}

#[derive(Clone, Default)]
struct FlatMembers {
    public: Vec<Decl>,
    private: Vec<Decl>,
    protected: Vec<Decl>,
    layout_fields: Vec<Decl>,
}

fn collect_struct_decls(stmts: &[Stmt], out: &mut std::collections::HashMap<String, Decl>) {
    for stmt in stmts {
        let Stmt::Declaration(decl) = stmt else {
            continue;
        };
        match decl {
            Decl::StructDecl { name, .. } => {
                out.insert(name.clone(), decl.clone());
            }
            Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
                for nested in decls {
                    if let Decl::StructDecl { name, .. } = nested {
                        out.insert(name.clone(), nested.clone());
                    }
                }
            }
            _ => {}
        }
    }
}

fn field_names(members: &[Decl]) -> std::collections::HashSet<String> {
    members
        .iter()
        .filter_map(|member| match member {
            Decl::VarDecl { name, .. } | Decl::ArrayDecl { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

fn normalized_type_text(ty: &BaseType, generics: &[(String, String)]) -> String {
    let mut s = ty.as_str();
    for (from, to) in generics {
        s = replace_ident(&s, from, to);
    }
    s.replace(' ', "")
        .replace("blueprint::", "")
        .replace("struct::", "")
        .replace("enum::", "")
}

fn replace_ident(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let from_chars: Vec<char> = from.chars().collect();
    while i < chars.len() {
        let boundary_before = i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
        let matches = boundary_before
            && i + from_chars.len() <= chars.len()
            && chars[i..i + from_chars.len()] == from_chars[..];
        let boundary_after = matches
            && (i + from_chars.len() == chars.len()
                || !(chars[i + from_chars.len()].is_alphanumeric()
                    || chars[i + from_chars.len()] == '_'));
        if boundary_after {
            out.push_str(to);
            i += from_chars.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn method_sig_info(decl: &Decl) -> Option<(String, Vec<String>, Vec<String>, String)> {
    let Decl::FnDecl {
        name,
        generics,
        params,
        return_type,
        ..
    } = decl
    else {
        return None;
    };
    let mut generic_map: Vec<(String, String)> = Vec::new();
    let mut generic_norm: Vec<String> = Vec::new();
    for (index, g) in generics.iter().enumerate() {
        let g_name = match g {
            BaseType::GenericParam(n) => n.clone(),
            BaseType::Blueprint { name, .. } => name.clone(),
            other => other.as_str(),
        };
        let token = format!("$G{}", index);
        generic_map.push((g_name, token.clone()));
        generic_norm.push(token);
    }
    let params_norm: Vec<String> = params
        .iter()
        .map(|p| normalized_type_text(&p.type_node, &generic_map))
        .collect();
    let ret_norm = normalized_type_text(return_type, &generic_map);
    Some((name.clone(), generic_norm, params_norm, ret_norm))
}

fn method_sig_key(decl: &Decl) -> Option<String> {
    let (name, generics, params, _) = method_sig_info(decl)?;
    Some(format!("{}<{}>({})", name, generics.join(","), params.join(",")))
}

fn method_return_sig(decl: &Decl) -> Option<String> {
    let (_, _, _, ret) = method_sig_info(decl)?;
    Some(ret)
}

fn signature_hash(key: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn inherited_members(parent: &[Decl], own: &[Decl]) -> Vec<Decl> {
    let own_sigs: std::collections::HashSet<String> = own
        .iter()
        .filter_map(method_sig_key)
        .collect();
    parent
        .iter()
        .filter(|member| match member {
            Decl::FnDecl { .. } => method_sig_key(member)
                .map(|sig| !own_sigs.contains(&sig))
                .unwrap_or(true),
            _ => true,
        })
        .cloned()
        .collect()
}

fn resolve_flat_members(
    name: &str,
    structs: &std::collections::HashMap<String, Decl>,
    cache: &mut std::collections::HashMap<String, FlatMembers>,
    visiting: &mut std::collections::HashSet<String>,
) -> Result<FlatMembers, String> {
    if let Some(flat) = cache.get(name) {
        return Ok(flat.clone());
    }
    if !visiting.insert(name.to_string()) {
        return Err(format!(
            "Compile-time Error: cyclic #[extend] chain involving '{}'",
            name
        ));
    }
    let Some(Decl::StructDecl {
        parent,
        public_block,
        private_block,
        protected_block,
        layout_fields,
        ..
    }) = structs.get(name)
    else {
        return Err(format!(
            "Compile-time Error: #[extend] target '{}' is not a struct",
            name
        ));
    };
    let parent = if let Some(parent_name) = parent {
        Some(resolve_flat_members(parent_name, structs, cache, visiting)?)
    } else {
        None
    };
    let inherited = parent.unwrap_or_default();
    let inherited_fields = field_names(&inherited.public)
        .into_iter()
        .chain(field_names(&inherited.private))
        .chain(field_names(&inherited.protected))
        .collect::<std::collections::HashSet<_>>();
    let mut child_fields = field_names(public_block)
        .into_iter()
        .chain(field_names(private_block))
        .chain(field_names(protected_block));
    if let Some(collision) = child_fields.find(|field| inherited_fields.contains(field)) {
        return Err(format!(
            "Compile-time Error: field '{}' collides with an inherited field in '{}'",
            collision, name
        ));
    }
    let flat = FlatMembers {
        public: inherited_members(&inherited.public, public_block)
            .into_iter()
            .chain(public_block.iter().cloned())
            .collect(),
        private: inherited_members(&inherited.private, private_block)
            .into_iter()
            .chain(private_block.iter().cloned())
            .collect(),
        protected: inherited_members(&inherited.protected, protected_block)
            .into_iter()
            .chain(protected_block.iter().cloned())
            .collect(),
        layout_fields: inherited
            .layout_fields
            .iter()
            .cloned()
            .chain(layout_fields.iter().cloned())
            .collect(),
    };
    visiting.remove(name);
    cache.insert(name.to_string(), flat.clone());
    Ok(flat)
}

fn flatten_structs(
    stmts: &mut [Stmt],
    structs: &std::collections::HashMap<String, Decl>,
    cache: &mut std::collections::HashMap<String, FlatMembers>,
) -> Result<(), String> {
    for stmt in stmts {
        let Stmt::Declaration(decl) = stmt else {
            continue;
        };
        if let Decl::StructDecl {
            name,
            parent: Some(parent_name),
            public_block,
            private_block,
            protected_block,
            layout_fields,
            ..
        } = decl
        {
            resolve_flat_members(name, structs, cache, &mut std::collections::HashSet::new())?;
            let parent = resolve_flat_members(
                parent_name,
                structs,
                cache,
                &mut std::collections::HashSet::new(),
            )?;
            let own_public = public_block.clone();
            let own_private = private_block.clone();
            let own_protected = protected_block.clone();
            let own_layout = layout_fields.clone();
            *layout_fields = parent.layout_fields.into_iter().chain(own_layout).collect();
            *public_block = inherited_members(&parent.public, &own_public)
                .into_iter()
                .chain(own_public)
                .collect();
            *private_block = inherited_members(&parent.private, &own_private)
                .into_iter()
                .chain(own_private)
                .collect();
            *protected_block = inherited_members(&parent.protected, &own_protected)
                .into_iter()
                .chain(own_protected)
                .collect();
        }
    }
    Ok(())
}

fn collect_impl_methods(stmts: &[Stmt], out: &mut std::collections::HashMap<String, Vec<Decl>>) {
    for stmt in stmts {
        let Stmt::Declaration(decl) = stmt else {
            continue;
        };
        match decl {
            Decl::ImplDecl {
                target, methods, ..
            } => {
                out.entry(target.clone())
                    .or_default()
                    .extend(methods.iter().cloned());
            }
            Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
                let nested_stmts = decls
                    .iter()
                    .cloned()
                    .map(Stmt::Declaration)
                    .collect::<Vec<_>>();
                collect_impl_methods(&nested_stmts, out);
            }
            _ => {}
        }
    }
}

fn method_name(decl: &Decl) -> Option<&str> {
    match decl {
        Decl::FnDecl { name, .. } => Some(name),
        _ => None,
    }
}

fn method_attribute(decl: &Decl, kind: AttributeKind) -> bool {
    matches!(decl, Decl::FnDecl { attributes, .. } if AttributeRegistry::has(attributes, kind))
}

fn resolve_impl_methods(
    target: &str,
    structs: &std::collections::HashMap<String, Decl>,
    own_methods: &std::collections::HashMap<String, Vec<Decl>>,
    cache: &mut std::collections::HashMap<String, Vec<Decl>>,
    visiting: &mut std::collections::HashSet<String>,
) -> Result<Vec<Decl>, String> {
    if let Some(methods) = cache.get(target) {
        return Ok(methods.clone());
    }
    if !visiting.insert(target.to_string()) {
        return Err(format!(
            "Compile-time Error: cyclic #[extend] chain involving '{}'",
            target
        ));
    }
    let Some(Decl::StructDecl { parent, .. }) = structs.get(target) else {
        return Err(format!(
            "Compile-time Error: #[extend] target '{}' is not a struct",
            target
        ));
    };
    let mut inherited = if let Some(parent) = parent {
        resolve_impl_methods(parent, structs, own_methods, cache, visiting)?
    } else {
        Vec::new()
    }
    .into_iter()
    .filter(|method| method_name(method) != Some("init"))
    .collect::<Vec<_>>();
    let own = own_methods.get(target).cloned().unwrap_or_default();
    for method in &own {
        let Some(name) = method_name(method) else {
            continue;
        };
        if name == "init" {
            continue;
        }
        let own_sig = method_sig_key(method);
        let inherited_index = own_sig.as_ref().and_then(|sig| {
            inherited
                .iter()
                .position(|candidate| method_sig_key(candidate).as_ref() == Some(sig))
        });
        let has_override = method_attribute(method, AttributeKind::Override);
        if let Some(index) = inherited_index {
            if !has_override {
                return Err(format!(
                    "Compile-time Error: method '{}' overrides an inherited method and requires #[override]",
                    name
                ));
            }
            if method_attribute(&inherited[index], AttributeKind::Sealed) {
                return Err(format!(
                    "Compile-time Error: method '{}' is sealed and cannot be overridden",
                    name
                ));
            }
            let parent_ret = method_return_sig(&inherited[index]).unwrap_or_default();
            let child_ret = method_return_sig(method).unwrap_or_default();
            if !parent_ret.is_empty()
                && !child_ret.is_empty()
                && parent_ret != "unknown"
                && child_ret != "unknown"
                && parent_ret != child_ret
            {
                return Err(format!(
                    "Compile-time Error: overriding method '{}' has return type '{}' which is incompatible with inherited return type '{}'",
                    name, child_ret, parent_ret
                ));
            }
            inherited.remove(index);
        } else if has_override {
            return Err(format!(
                "Compile-time Error: method '{}' has #[override] but no inherited method with a matching signature exists",
                name
            ));
        }
    }
    if let Some(abstract_method) = inherited.iter().find(|method| {
        matches!(
            method,
            Decl::FnDecl {
                is_abstract: true,
                ..
            }
        )
    }) {
        let name = method_name(abstract_method).unwrap_or("<unknown>");
        return Err(format!(
            "Compile-time Error: struct '{}' must implement abstract method '{}'",
            target, name
        ));
    }
    inherited.extend(own);
    visiting.remove(target);
    cache.insert(target.to_string(), inherited.clone());
    Ok(inherited)
}

fn append_inherited_methods(stmts: &mut Vec<Stmt>, target: &str, methods: Vec<Decl>) {
    if methods.is_empty() {
        return;
    }
    for stmt in stmts.iter_mut() {
        if let Stmt::Declaration(Decl::ImplDecl {
            target: impl_target,
            methods: impl_methods,
            ..
        }) = stmt
            && impl_target == target
        {
            impl_methods.extend(methods);
            return;
        }
    }
    stmts.push(Stmt::Declaration(Decl::ImplDecl {
        attributes: Vec::new(),
        target: target.to_string(),
        target_generics: Vec::new(),
        is_handle_impl: false,
        methods,
        handle_block: Vec::new(),
        static_block: Vec::new(),
    }));
}

fn rewrite_super_calls(
    expr: &mut Expr,
    parent: &str,
    helper_names: &std::collections::HashMap<String, String>,
) {
    match expr {
        Expr::Call { callee, args, .. } => {
            let replacement = match &**callee {
                Expr::PropertyAccess { object, property }
                    if matches!(&**object, Expr::Super) => helper_names.get(property).cloned(),
                _ => None,
            };
            if let Some(helper) = replacement {
                **callee = Expr::PropertyAccess {
                    object: Box::new(Expr::This),
                    property: helper,
                };
            } else {
                rewrite_super_calls(callee, parent, helper_names);
            }
            for arg in args {
                rewrite_super_calls(arg, parent, helper_names);
            }
        }
        Expr::ArrayLiteral(items) => {
            for item in items {
                rewrite_super_calls(item, parent, helper_names);
            }
        }
        Expr::Spread { operand, .. } => rewrite_super_calls(operand, parent, helper_names),
        Expr::ObjectLiteral(stmts) => {
            for stmt in stmts {
                rewrite_super_stmt(stmt, parent, helper_names);
            }
        }
        Expr::Instantiate { target, args } => {
            rewrite_super_calls(target, parent, helper_names);
            for arg in args {
                rewrite_super_calls(arg, parent, helper_names);
            }
        }
        Expr::ArrayAllocate { size, length, .. } => {
            rewrite_super_calls(size, parent, helper_names);
            if let Some(length) = length {
                rewrite_super_calls(length, parent, helper_names);
            }
        }
        Expr::New { target, .. } => rewrite_super_calls(target, parent, helper_names),
        Expr::UnaryOp { operand, .. }
        | Expr::QuestionMark(operand)
        | Expr::Cast { expr: operand, .. } => rewrite_super_calls(operand, parent, helper_names),
        Expr::IndexAccess { object, indices } => {
            rewrite_super_calls(object, parent, helper_names);
            for index in indices {
                rewrite_super_calls(index, parent, helper_names);
            }
        }
        Expr::MacroCall { callee, args, .. } => {
            rewrite_super_calls(callee, parent, helper_names);
            for arg in args {
                rewrite_super_calls(arg, parent, helper_names);
            }
        }
        Expr::PropertyAccess { object, .. } => rewrite_super_calls(object, parent, helper_names),
        Expr::HandleCall { object, args, .. } => {
            rewrite_super_calls(object, parent, helper_names);
            for arg in args {
                rewrite_super_calls(arg, parent, helper_names);
            }
        }
        Expr::NamespaceAccess { property, .. } => {
            rewrite_super_calls(property, parent, helper_names)
        }
        Expr::BinaryOp { left, right, .. } => {
            rewrite_super_calls(left, parent, helper_names);
            rewrite_super_calls(right, parent, helper_names);
        }
        Expr::PrefixUpdate { right, .. } => rewrite_super_calls(right, parent, helper_names),
        Expr::PostfixUpdate { left, .. } => rewrite_super_calls(left, parent, helper_names),
        Expr::Lambda { body, .. } => {
            for stmt in body {
                rewrite_super_stmt(stmt, parent, helper_names);
            }
        }
        Expr::IfExpr {
            condition,
            then_branch,
            else_branch,
        } => {
            rewrite_super_calls(condition, parent, helper_names);
            rewrite_super_calls(then_branch, parent, helper_names);
            rewrite_super_calls(else_branch, parent, helper_names);
        }
        Expr::BlockExpr {
            statements,
            final_expr,
        } => {
            for stmt in statements {
                rewrite_super_stmt(stmt, parent, helper_names);
            }
            if let Some(final_expr) = final_expr {
                rewrite_super_calls(final_expr, parent, helper_names);
            }
        }
        Expr::InPlaceBlock { body } => {
            for stmt in body {
                rewrite_super_stmt(stmt, parent, helper_names);
            }
        }
        Expr::ForeignBlock { chunks, .. } => {
            for chunk in chunks {
                match chunk {
                    ForeignChunk::Interpolation(expr) => {
                        rewrite_super_calls(expr, parent, helper_names)
                    }
                    ForeignChunk::Statements(stmts) => {
                        for stmt in stmts {
                            rewrite_super_stmt(stmt, parent, helper_names);
                        }
                    }
                    ForeignChunk::Static(_) => {}
                }
            }
        }
        Expr::LiteralInt(_)
        | Expr::LiteralUInt(_)
        | Expr::LiteralFloat(_)
        | Expr::LiteralString(_)
        | Expr::LiteralUString(_)
        | Expr::LiteralBool(_)
        | Expr::LiteralChar(_)
        | Expr::LiteralUChar(_)
        | Expr::LiteralVoid
        | Expr::LiteralUndefined
        | Expr::Identifier(_)
        | Expr::Label(_)
        | Expr::Super
        | Expr::This
        | Expr::Global
        | Expr::Default(_)
        | Expr::TokenStream(_) => {}
    }
}

fn rewrite_super_block(
    block: &mut EitherBlock,
    parent: &str,
    helpers: &std::collections::HashMap<String, String>,
) {
    if let EitherBlock::Inline(stmts) = block {
        for stmt in stmts {
            rewrite_super_stmt(stmt, parent, helpers);
        }
    }
}

fn rewrite_super_decl(
    decl: &mut Decl,
    parent: &str,
    helpers: &std::collections::HashMap<String, String>,
) {
    match decl {
        Decl::VarDecl { value, .. } | Decl::ConstDecl { value, .. } => {
            rewrite_super_calls(value, parent, helpers)
        }
        Decl::DestructureDecl { assignments, .. } => {
            for (_, _, value) in assignments {
                rewrite_super_calls(value, parent, helpers);
            }
        }
        Decl::ObjectDestructureDecl { rhs, .. } => rewrite_super_calls(rhs, parent, helpers),
        Decl::ArrayDecl { length, value, .. } => {
            rewrite_super_calls(length, parent, helpers);
            rewrite_super_calls(value, parent, helpers);
        }
        Decl::BlockDecl { statements, .. } => {
            for stmt in statements {
                rewrite_super_stmt(stmt, parent, helpers);
            }
        }
        Decl::FnDecl {
            body,
            handle_block,
            labels,
            ..
        } => {
            for stmt in body {
                rewrite_super_stmt(stmt, parent, helpers);
            }
            for decl in handle_block {
                rewrite_super_decl(decl, parent, helpers);
            }
            for decl in labels {
                rewrite_super_decl(decl, parent, helpers);
            }
        }
        Decl::ImplDecl {
            methods,
            handle_block,
            static_block,
            ..
        } => {
            for member in methods.iter_mut().chain(handle_block).chain(static_block) {
                rewrite_super_decl(member, parent, helpers);
            }
        }
        Decl::LabelDecl { max_runs, body, .. } => {
            if let Some(max_runs) = max_runs {
                rewrite_super_calls(max_runs, parent, helpers);
            }
            for stmt in body {
                rewrite_super_stmt(stmt, parent, helpers);
            }
        }
        Decl::DefineDecl { value, .. } => {
            if let Some(value) = value {
                rewrite_super_calls(value, parent, helpers);
            }
        }
        Decl::MacroDecl { body, .. } => {
            for stmt in body {
                rewrite_super_stmt(stmt, parent, helpers);
            }
        }
        Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
            for decl in decls {
                rewrite_super_decl(decl, parent, helpers);
            }
        }
        Decl::ExternBlockDecl { decls, .. } => {
            for decl in decls {
                rewrite_super_decl(decl, parent, helpers);
            }
        }
        Decl::StructDecl {
            public_block,
            private_block,
            protected_block,
            handle_block,
            static_block,
            ..
        } => {
            for member in public_block
                .iter_mut()
                .chain(private_block)
                .chain(protected_block)
                .chain(handle_block)
                .chain(static_block)
            {
                rewrite_super_decl(member, parent, helpers);
            }
        }
        Decl::EnumDecl { handle_block, .. } => {
            for decl in handle_block {
                rewrite_super_decl(decl, parent, helpers);
            }
        }
        Decl::ObjectDecl { .. }
        | Decl::BlueprintDecl { .. }
        | Decl::FnAliasDecl { .. }
        | Decl::ExternFnDecl { .. }
        | Decl::Import { .. } => {}
    }
}

fn rewrite_super_stmt(
    stmt: &mut Stmt,
    parent: &str,
    helpers: &std::collections::HashMap<String, String>,
) {
    match stmt {
        Stmt::Splice(items) | Stmt::Block(items) | Stmt::ThisBlock(items) => {
            for item in items {
                rewrite_super_stmt(item, parent, helpers);
            }
        }
        Stmt::Declaration(decl) => rewrite_super_decl(decl, parent, helpers),
        Stmt::CompileValidation { body, args } => {
            for item in body {
                rewrite_super_stmt(item, parent, helpers);
            }
            for arg in args {
                rewrite_super_calls(arg, parent, helpers);
            }
        }
        Stmt::CaseStmt {
            option,
            set,
            body,
        } => {
            rewrite_super_calls(option, parent, helpers);
            rewrite_super_calls(set, parent, helpers);
            for item in body {
                rewrite_super_stmt(item, parent, helpers);
            }
        }
        Stmt::SwitchStmt {
            condition, cases, ..
        } => {
            rewrite_super_calls(condition, parent, helpers);
            for case in cases {
                rewrite_super_stmt(case, parent, helpers);
            }
        }
        Stmt::ReturnStmt(Some(expr))
        | Stmt::YieldStmt(Some(expr))
        | Stmt::CallStmt(expr)
        | Stmt::ExpressionStmt(expr)
        | Stmt::PanicStmt { value: expr, .. }
        | Stmt::AddPropertyStmt { value: expr, .. }
        | Stmt::GotoStmt(expr)
        | Stmt::DelStmt { target: expr, .. } => rewrite_super_calls(expr, parent, helpers),
        Stmt::ForIn {
            item_decl,
            iterable,
            body,
        } => {
            rewrite_super_stmt(item_decl, parent, helpers);
            rewrite_super_calls(iterable, parent, helpers);
            for item in body {
                rewrite_super_stmt(item, parent, helpers);
            }
        }
        Stmt::ReassignStmt { target, value, .. } => {
            rewrite_super_calls(target, parent, helpers);
            rewrite_super_calls(value, parent, helpers);
        }
        Stmt::IfStmt {
            condition,
            then_block,
            else_block,
        } => {
            rewrite_super_calls(condition, parent, helpers);
            for item in then_block {
                rewrite_super_stmt(item, parent, helpers);
            }
            if let Some(items) = else_block {
                for item in items {
                    rewrite_super_stmt(item, parent, helpers);
                }
            }
        }
        Stmt::LoopStmt { count, body } => {
            if let Some(count) = count {
                rewrite_super_calls(count, parent, helpers);
            }
            rewrite_super_block(body, parent, helpers);
        }
        Stmt::WhileStmt { condition, body } => {
            rewrite_super_calls(condition, parent, helpers);
            rewrite_super_block(body, parent, helpers);
        }
        Stmt::DoWhileStmt { body, condition } => {
            rewrite_super_block(body, parent, helpers);
            rewrite_super_calls(condition, parent, helpers);
        }
        Stmt::ForStmt {
            init,
            condition,
            increment,
            body,
        } => {
            if let Some(init) = init {
                rewrite_super_stmt(init, parent, helpers);
            }
            if let Some(condition) = condition {
                rewrite_super_calls(condition, parent, helpers);
            }
            if let Some(increment) = increment {
                rewrite_super_stmt(increment, parent, helpers);
            }
            rewrite_super_block(body, parent, helpers);
        }
        Stmt::ForInStmt {
            item,
            iterable,
            body,
        } => {
            rewrite_super_stmt(item, parent, helpers);
            rewrite_super_calls(iterable, parent, helpers);
            rewrite_super_block(body, parent, helpers);
        }
        Stmt::ReturnStmt(None)
        | Stmt::YieldStmt(None)
        | Stmt::BreakStmt
        | Stmt::ContinueStmt
        | Stmt::LeaveStmt
        | Stmt::UsingStmt(_) => {}
    }
}

fn lower_inherited_impls(
    asts: &mut [&mut Vec<Stmt>],
    structs: &std::collections::HashMap<String, Decl>,
) -> Result<(), String> {
    let mut own_methods = std::collections::HashMap::new();
    for ast in asts.iter() {
        collect_impl_methods(ast.as_slice(), &mut own_methods);
    }
    let mut cache = std::collections::HashMap::new();
    let targets = structs.keys().cloned().collect::<Vec<_>>();
    let mut inherited_by_target = std::collections::HashMap::new();
    let mut super_helpers_by_target = std::collections::HashMap::new();
    for target in targets {
        let Some(Decl::StructDecl {
            parent: Some(parent),
            ..
        }) = structs.get(&target)
        else {
            continue;
        };
        let parent_methods = resolve_impl_methods(
            parent,
            structs,
            &own_methods,
            &mut cache,
            &mut std::collections::HashSet::new(),
        )?;
        resolve_impl_methods(
            &target,
            structs,
            &own_methods,
            &mut cache,
            &mut std::collections::HashSet::new(),
        )?;
        let own_sigs = own_methods
            .get(&target)
            .into_iter()
            .flatten()
            .filter_map(method_sig_key)
            .collect::<std::collections::HashSet<_>>();
        let mut inherited = parent_methods
            .iter()
            .filter(|method| {
                method_name(method).is_some_and(|name| name != "init")
                    && method_sig_key(method)
                        .map(|sig| !own_sigs.contains(&sig))
                        .unwrap_or(true)
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut super_helper_sets: Vec<(String, String, std::collections::HashMap<String, String>)> =
            Vec::new();
        for own in own_methods.get(&target).into_iter().flatten() {
            let Some(method_ident) = method_name(own) else {
                continue;
            };
            if method_ident == "init" {
                continue;
            }
            if !method_attribute(own, AttributeKind::Override) {
                continue;
            }
            let own_sig = method_sig_key(own).unwrap_or_default();
            let Some(base_method) = parent_methods
                .iter()
                .find(|candidate| method_sig_key(candidate).as_deref() == Some(own_sig.as_str()))
            else {
                continue;
            };
            let hash = signature_hash(&own_sig);
            let helper_name = format!(
                "fastlang_base_{}_{}_{:016x}",
                parent.replace("::", "_"),
                method_ident,
                hash
            );
            let mut helper = base_method.clone();
            if let Decl::FnDecl { name, attributes, .. } = &mut helper {
                *name = helper_name.clone();
                attributes.clear();
            }
            let mut helper_map = std::collections::HashMap::new();
            helper_map.insert(method_ident.to_string(), helper_name);
            super_helper_sets.push((own_sig, parent.clone(), helper_map));
            inherited.push(helper);
        }
        if !inherited.is_empty() {
            inherited_by_target.insert(target.clone(), inherited);
        }
        if !super_helper_sets.is_empty() {
            super_helpers_by_target.insert(target, super_helper_sets);
        }
    }
    for ast in asts.iter_mut() {
        for (target, methods) in &inherited_by_target {
            if ast.iter().any(|stmt| matches!(stmt, Stmt::Declaration(Decl::StructDecl { name, .. }) if name == target)) {
                append_inherited_methods(ast, target, methods.clone());
            }
        }
        for (target, helper_sets) in &super_helpers_by_target {
            for stmt in ast.iter_mut() {
                if let Stmt::Declaration(Decl::ImplDecl {
                    target: impl_target,
                    methods,
                    ..
                }) = stmt
                    && impl_target == target
                {
                    for method in methods {
                        let Some(method_sig) = method_sig_key(method) else {
                            continue;
                        };
                        let Some((_, parent, helpers)) = helper_sets
                            .iter()
                            .find(|(sig, _, _)| sig == &method_sig)
                        else {
                            continue;
                        };
                        if let Decl::FnDecl { body, .. } = method {
                            for statement in body {
                                rewrite_super_stmt(statement, parent, helpers);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn collect_attribute_symbols(
    stmts: &[Stmt],
    deprecated: &mut std::collections::HashMap<String, Option<String>>,
    must_use: &mut std::collections::HashSet<String>,
) {
    for stmt in stmts {
        let Stmt::Declaration(decl) = stmt else {
            continue;
        };
        match decl {
            Decl::FnDecl {
                name,
                deprecated: reason,
                must_use: needs_use,
                ..
            } => {
                if let Some(reason) = reason {
                    deprecated.insert(name.clone(), reason.clone());
                }
                if *needs_use {
                    must_use.insert(name.clone());
                }
            }
            Decl::StructDecl {
                name,
                deprecated: reason,
                must_use: needs_use,
                ..
            } => {
                if let Some(reason) = reason {
                    deprecated.insert(name.clone(), reason.clone());
                }
                if *needs_use {
                    must_use.insert(name.clone());
                }
            }
            Decl::EnumDecl {
                name,
                deprecated: Some(reason),
                ..
            } => {
                deprecated.insert(name.clone(), reason.clone());
            }
            Decl::ImplDecl {
                target, methods, ..
            } => {
                for method in methods {
                    if let Decl::FnDecl {
                        name,
                        deprecated: reason,
                        must_use: needs_use,
                        ..
                    } = method
                    {
                        let key = format!("{}::{}", target, name);
                        if let Some(reason) = reason {
                            deprecated.insert(key.clone(), reason.clone());
                        }
                        if *needs_use {
                            must_use.insert(key);
                            must_use.insert(name.clone());
                        }
                    }
                }
            }
            Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
                let nested = decls
                    .iter()
                    .cloned()
                    .map(Stmt::Declaration)
                    .collect::<Vec<_>>();
                collect_attribute_symbols(&nested, deprecated, must_use);
            }
            _ => {}
        }
    }
}

fn callee_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Identifier(name) => Some(name.clone()),
        Expr::NamespaceAccess {
            namespace,
            property,
        } => match &**property {
            Expr::Identifier(name) => Some(format!("{}::{}", namespace, name)),
            _ => None,
        },
        Expr::PropertyAccess { property, .. } => Some(property.clone()),
        _ => None,
    }
}

fn matches_attribute_name(symbols: &std::collections::HashSet<String>, name: &str) -> bool {
    symbols
        .iter()
        .any(|symbol| symbol == name || symbol.ends_with(&format!("::{}", name)))
}

fn warn_expr_calls(expr: &Expr, deprecated: &std::collections::HashMap<String, Option<String>>) {
    match expr {
        Expr::Call { callee, args, .. } => {
            if let Some(name) = callee_name(callee)
                && let Some((symbol, reason)) = deprecated.iter().find(|(symbol, _)| {
                    *symbol == &name || symbol.ends_with(&format!("::{}", name))
                })
            {
                let suffix = reason
                    .as_ref()
                    .map(|reason| format!(": {}", reason))
                    .unwrap_or_default();
                eprintln!("warning: use of deprecated '{}{}'", symbol, suffix);
            }
            warn_expr_calls(callee, deprecated);
            for arg in args {
                warn_expr_calls(arg, deprecated);
            }
        }
        Expr::ArrayLiteral(items) | Expr::HandleCall { args: items, .. } => {
            for item in items {
                warn_expr_calls(item, deprecated);
            }
            if let Expr::HandleCall { object, .. } = expr {
                warn_expr_calls(object, deprecated);
            }
        }
        Expr::ObjectLiteral(statements) | Expr::InPlaceBlock { body: statements } => {
            for statement in statements {
                warn_stmt_calls(statement, deprecated, &std::collections::HashSet::new());
            }
        }
        Expr::Instantiate { target, args } => {
            warn_expr_calls(target, deprecated);
            for arg in args {
                warn_expr_calls(arg, deprecated);
            }
        }
        Expr::ArrayAllocate { size, length, .. } => {
            warn_expr_calls(size, deprecated);
            if let Some(length) = length {
                warn_expr_calls(length, deprecated);
            }
        }
        Expr::New { target, .. }
        | Expr::UnaryOp {
            operand: target, ..
        }
        | Expr::QuestionMark(target)
        | Expr::Cast { expr: target, .. } => warn_expr_calls(target, deprecated),
        Expr::Spread { operand, .. } => warn_expr_calls(operand, deprecated),
        Expr::IndexAccess { object, indices } => {
            warn_expr_calls(object, deprecated);
            for index in indices {
                warn_expr_calls(index, deprecated);
            }
        }
        Expr::MacroCall { callee, args, .. } => {
            warn_expr_calls(callee, deprecated);
            for arg in args {
                warn_expr_calls(arg, deprecated);
            }
        }
        Expr::PropertyAccess { object, .. } => warn_expr_calls(object, deprecated),
        Expr::NamespaceAccess { property, .. } => warn_expr_calls(property, deprecated),
        Expr::BinaryOp { left, right, .. } => {
            warn_expr_calls(left, deprecated);
            warn_expr_calls(right, deprecated);
        }
        Expr::PrefixUpdate { right, .. } => warn_expr_calls(right, deprecated),
        Expr::PostfixUpdate { left, .. } => warn_expr_calls(left, deprecated),
        Expr::Lambda { body, .. }
        | Expr::BlockExpr {
            statements: body, ..
        } => {
            for statement in body {
                warn_stmt_calls(statement, deprecated, &std::collections::HashSet::new());
            }
            if let Expr::BlockExpr {
                final_expr: Some(final_expr),
                ..
            } = expr
            {
                warn_expr_calls(final_expr, deprecated);
            }
        }
        Expr::IfExpr {
            condition,
            then_branch,
            else_branch,
        } => {
            warn_expr_calls(condition, deprecated);
            warn_expr_calls(then_branch, deprecated);
            warn_expr_calls(else_branch, deprecated);
        }
        _ => {}
    }
}

fn warn_stmt_calls(
    stmt: &Stmt,
    deprecated: &std::collections::HashMap<String, Option<String>>,
    must_use: &std::collections::HashSet<String>,
) {
    match stmt {
        Stmt::CallStmt(expr) | Stmt::ExpressionStmt(expr) => {
            if let Expr::Call { callee, .. } = expr
                && let Some(name) = callee_name(callee)
                && matches_attribute_name(must_use, &name)
            {
                eprintln!("warning: result of must-use '{}' is ignored", name);
            }
            warn_expr_calls(expr, deprecated);
        }
        Stmt::ReturnStmt(Some(expr))
        | Stmt::PanicStmt { value: expr, .. }
        | Stmt::YieldStmt(Some(expr)) => warn_expr_calls(expr, deprecated),
        Stmt::ReassignStmt { target, value, .. } => {
            warn_expr_calls(target, deprecated);
            warn_expr_calls(value, deprecated);
        }
        Stmt::Declaration(Decl::VarDecl { value, .. }) => warn_expr_calls(value, deprecated),
        Stmt::Declaration(Decl::DestructureDecl { assignments, .. }) => {
            for (_, _, value) in assignments {
                warn_expr_calls(value, deprecated);
            }
        }
        Stmt::Declaration(Decl::ArrayDecl { length, value, .. }) => {
            warn_expr_calls(length, deprecated);
            warn_expr_calls(value, deprecated);
        }
        Stmt::Block(items) | Stmt::ThisBlock(items) | Stmt::Splice(items) => {
            for item in items {
                warn_stmt_calls(item, deprecated, must_use);
            }
        }
        Stmt::CompileValidation { body, args } => {
            for arg in args {
                warn_expr_calls(arg, deprecated);
            }
            for item in body {
                warn_stmt_calls(item, deprecated, must_use);
            }
        }
        Stmt::CaseStmt { option, set, body } => {
            warn_expr_calls(option, deprecated);
            warn_expr_calls(set, deprecated);
            for item in body {
                warn_stmt_calls(item, deprecated, must_use);
            }
        }
        Stmt::SwitchStmt {
            condition, cases, ..
        } => {
            warn_expr_calls(condition, deprecated);
            for item in cases {
                warn_stmt_calls(item, deprecated, must_use);
            }
        }
        Stmt::ForIn {
            item_decl,
            iterable,
            body,
        } => {
            warn_stmt_calls(item_decl, deprecated, must_use);
            warn_expr_calls(iterable, deprecated);
            for item in body {
                warn_stmt_calls(item, deprecated, must_use);
            }
        }
        Stmt::IfStmt {
            condition,
            then_block,
            else_block,
        } => {
            warn_expr_calls(condition, deprecated);
            for item in then_block {
                warn_stmt_calls(item, deprecated, must_use);
            }
            if let Some(items) = else_block {
                for item in items {
                    warn_stmt_calls(item, deprecated, must_use);
                }
            }
        }
        Stmt::LoopStmt { count, body } => {
            if let Some(count) = count {
                warn_expr_calls(count, deprecated);
            }
            warn_either_block(body, deprecated, must_use);
        }
        Stmt::WhileStmt { condition, body } => {
            warn_expr_calls(condition, deprecated);
            warn_either_block(body, deprecated, must_use);
        }
        Stmt::DoWhileStmt { body, condition } => {
            warn_either_block(body, deprecated, must_use);
            warn_expr_calls(condition, deprecated);
        }
        Stmt::ForStmt {
            init,
            condition,
            increment,
            body,
        } => {
            if let Some(init) = init {
                warn_stmt_calls(init, deprecated, must_use);
            }
            if let Some(condition) = condition {
                warn_expr_calls(condition, deprecated);
            }
            if let Some(increment) = increment {
                warn_stmt_calls(increment, deprecated, must_use);
            }
            warn_either_block(body, deprecated, must_use);
        }
        Stmt::ForInStmt {
            item,
            iterable,
            body,
        } => {
            warn_stmt_calls(item, deprecated, must_use);
            warn_expr_calls(iterable, deprecated);
            warn_either_block(body, deprecated, must_use);
        }
        Stmt::DelStmt { target, .. }
        | Stmt::GotoStmt(target)
        | Stmt::AddPropertyStmt { value: target, .. } => {
            warn_expr_calls(target, deprecated);
        }
        Stmt::Declaration(Decl::BlockDecl { statements, .. }) => {
            for item in statements {
                warn_stmt_calls(item, deprecated, must_use);
            }
        }
        _ => {}
    }
}

fn warn_either_block(
    block: &EitherBlock,
    deprecated: &std::collections::HashMap<String, Option<String>>,
    must_use: &std::collections::HashSet<String>,
) {
    if let EitherBlock::Inline(statements) = block {
        for statement in statements {
            warn_stmt_calls(statement, deprecated, must_use);
        }
    }
}

fn warn_decl_calls(
    decl: &Decl,
    deprecated: &std::collections::HashMap<String, Option<String>>,
    must_use: &std::collections::HashSet<String>,
) {
    match decl {
        Decl::FnDecl {
            body,
            labels,
            handle_block,
            ..
        } => {
            for statement in body {
                warn_stmt_calls(statement, deprecated, must_use);
            }
            for label in labels {
                if let Decl::LabelDecl { body, .. } = label {
                    for statement in body {
                        warn_stmt_calls(statement, deprecated, must_use);
                    }
                }
            }
            for handler in handle_block {
                warn_decl_calls(handler, deprecated, must_use);
            }
        }
        Decl::ImplDecl {
            methods,
            handle_block,
            static_block,
            ..
        } => {
            for member in methods.iter().chain(handle_block).chain(static_block) {
                warn_decl_calls(member, deprecated, must_use);
            }
        }
        Decl::StructDecl {
            public_block,
            private_block,
            protected_block,
            handle_block,
            static_block,
            ..
        } => {
            for member in public_block
                .iter()
                .chain(private_block)
                .chain(protected_block)
                .chain(handle_block)
                .chain(static_block)
            {
                warn_decl_calls(member, deprecated, must_use);
            }
        }
        Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
            for member in decls {
                warn_decl_calls(member, deprecated, must_use);
            }
        }
        _ => {}
    }
}

fn emit_attribute_usage_warnings(asts: &[&mut Vec<Stmt>]) {
    let mut deprecated = std::collections::HashMap::new();
    let mut must_use = std::collections::HashSet::new();
    for ast in asts {
        collect_attribute_symbols(ast, &mut deprecated, &mut must_use);
    }
    for ast in asts {
        for stmt in ast.iter() {
            if let Stmt::Declaration(decl) = stmt {
                warn_decl_calls(decl, &deprecated, &must_use);
            }
        }
    }
}

#[derive(Clone)]
struct ConstInfo {
    dot: bool,
    expr: Expr,
    ty: BaseType,
}

struct MemberLowerCtx {
    known_types: std::collections::HashSet<String>,
    known_namespaces: std::collections::HashSet<String>,
    scoped_names: std::collections::HashSet<String>,
    plain_methods: std::collections::HashMap<String, std::collections::HashSet<String>>,
    dot_methods: std::collections::HashMap<String, std::collections::HashSet<String>>,
    consts: std::collections::HashMap<(String, String), ConstInfo>,
}

fn scoped_hidden_name(name: &str) -> String {
    format!("__fl_scoped_{}", name)
}

fn collect_member_context_decl(decl: &Decl, ctx: &mut MemberLowerCtx) {
    match decl {
        Decl::StructDecl {
            name,
            public_block,
            private_block,
            protected_block,
            handle_block,
            static_block,
            ..
        } => {
            ctx.known_types.insert(name.clone());
            for member in public_block
                .iter()
                .chain(private_block)
                .chain(protected_block)
            {
                if let Decl::FnDecl {
                    name,
                    attributes,
                    ..
                } = member
                    && AttributeRegistry::has(attributes, AttributeKind::Scoped)
                {
                    ctx.scoped_names.insert(name.clone());
                }
            }
            for member in handle_block.iter().chain(static_block) {
                if let Decl::ConstDecl {
                    attributes, name, ..
                } = member
                {
                    ctx.consts.insert(
                        (name_of_type_decl(decl), name.clone()),
                        ConstInfo {
                            dot: AttributeRegistry::has(attributes, AttributeKind::Dot),
                            expr: match member {
                                Decl::ConstDecl { value, .. } => value.clone(),
                                _ => unreachable!(),
                            },
                            ty: BaseType::Unknown,
                        },
                    );
                }
                if let Decl::FnDecl {
                    name, attributes, ..
                } = member
                {
                    if AttributeRegistry::has(attributes, AttributeKind::Dot) {
                        ctx.dot_methods
                            .entry(name_of_type_decl(decl))
                            .or_default()
                            .insert(name.clone());
                    }
                    if AttributeRegistry::has(attributes, AttributeKind::Scoped) {
                        ctx.scoped_names.insert(name.clone());
                    }
                }
            }
        }
        Decl::EnumDecl {
            name,
            handle_block,
            ..
        } => {
            ctx.known_types.insert(name.clone());
            for member in handle_block {
                if let Decl::ConstDecl {
                    attributes, name, ..
                } = member
                {
                    ctx.consts.insert(
                        (name_of_type_decl(decl), name.clone()),
                        ConstInfo {
                            dot: AttributeRegistry::has(attributes, AttributeKind::Dot),
                            expr: match member {
                                Decl::ConstDecl { value, .. } => value.clone(),
                                _ => unreachable!(),
                            },
                            ty: BaseType::Unknown,
                        },
                    );
                }
            }
        }
        Decl::BlueprintDecl { name, .. } | Decl::ObjectDecl { name, .. } => {
            ctx.known_types.insert(name.clone());
        }
        Decl::NamespaceDecl { name, decls, .. } => {
            ctx.known_namespaces.insert(name.clone());
            for member in decls {
                collect_member_context_decl(member, ctx);
            }
        }
        Decl::CompileDecl { decls, .. } => {
            for member in decls {
                collect_member_context_decl(member, ctx);
            }
        }
        Decl::Import {
            module_path,
            alias,
            ..
        } => {
            if let Some(first) = module_path.first() {
                ctx.known_namespaces.insert(first.clone());
            }
            if let Some(alias) = alias {
                ctx.known_namespaces.insert(alias.clone());
            }
        }
        Decl::ImplDecl {
            target,
            methods,
            handle_block,
            static_block,
            ..
        } => {
            ctx.known_types.insert(target.clone());
            for member in methods.iter().chain(handle_block).chain(static_block) {
                match member {
                    Decl::ConstDecl {
                        attributes, name, value,
                    } => {
                        ctx.consts.insert(
                            (target.clone(), name.clone()),
                            ConstInfo {
                                dot: AttributeRegistry::has(attributes, AttributeKind::Dot),
                                expr: value.clone(),
                                ty: BaseType::Unknown,
                            },
                        );
                    }
                    Decl::FnDecl {
                        name, attributes, ..
                    } => {
                        if AttributeRegistry::has(attributes, AttributeKind::Scoped) {
                            ctx.scoped_names.insert(name.clone());
                        } else {
                            ctx.plain_methods
                                .entry(target.clone())
                                .or_default()
                                .insert(name.clone());
                        }
                        if AttributeRegistry::has(attributes, AttributeKind::Dot) {
                            ctx.dot_methods
                                .entry(target.clone())
                                .or_default()
                                .insert(name.clone());
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn name_of_type_decl(decl: &Decl) -> String {
    match decl {
        Decl::StructDecl { name, .. }
        | Decl::EnumDecl { name, .. }
        | Decl::BlueprintDecl { name, .. } => name.clone(),
        _ => String::new(),
    }
}

fn infer_const_type(
    expr: &Expr,
    consts: &std::collections::HashMap<(String, String), ConstInfo>,
    visiting: &mut std::collections::HashSet<(String, String)>,
) -> BaseType {
    match expr {
        Expr::Call { callee, .. } => match &**callee {
            Expr::Identifier(name) => BaseType::from_str(name),
            Expr::PropertyAccess { object, property } => {
                if let Expr::Identifier(type_name) = &**object {
                    let key = (type_name.clone(), property.clone());
                    if visiting.insert(key.clone())
                        && let Some(info) = consts.get(&key)
                    {
                        let ty = infer_const_type(&info.expr, consts, visiting);
                        visiting.remove(&key);
                        return ty;
                    }
                }
                BaseType::Unknown
            }
            Expr::NamespaceAccess {
                namespace,
                property,
            } => {
                if let Expr::Identifier(prop) = &**property {
                    let key = (namespace.clone(), prop.clone());
                    if visiting.insert(key.clone())
                        && let Some(info) = consts.get(&key)
                    {
                        let ty = infer_const_type(&info.expr, consts, visiting);
                        visiting.remove(&key);
                        return ty;
                    }
                }
                BaseType::Unknown
            }
            _ => crate::frontend::parser::ast::type_from_expr(expr),
        },
        Expr::Instantiate { target, .. } => match &**target {
            Expr::Identifier(name) => BaseType::from_str(name),
            _ => BaseType::Unknown,
        },
        Expr::BinaryOp { left, .. } => infer_const_type(left, consts, visiting),
        Expr::UnaryOp { operand, .. } | Expr::QuestionMark(operand) => {
            infer_const_type(operand, consts, visiting)
        }
        Expr::PropertyAccess { object, property } => {
            if let Expr::Identifier(type_name) = &**object {
                let key = (type_name.clone(), property.clone());
                if visiting.insert(key.clone())
                    && let Some(info) = consts.get(&key)
                {
                    let ty = infer_const_type(&info.expr, consts, visiting);
                    visiting.remove(&key);
                    return ty;
                }
            }
            crate::frontend::parser::ast::type_from_expr(expr)
        }
        Expr::NamespaceAccess {
            namespace,
            property,
        } => {
            if let Expr::Identifier(prop) = &**property {
                let key = (namespace.clone(), prop.clone());
                if visiting.insert(key.clone())
                    && let Some(info) = consts.get(&key)
                {
                    let ty = infer_const_type(&info.expr, consts, visiting);
                    visiting.remove(&key);
                    return ty;
                }
            }
            crate::frontend::parser::ast::type_from_expr(expr)
        }
        Expr::ArrayLiteral(items) => BaseType::Array {
            base_type: Box::new(
                items
                    .first()
                    .map(|item| infer_const_type(item, consts, visiting))
                    .unwrap_or(BaseType::Unknown),
            ),
            size: Box::new(None),
        },
        _ => crate::frontend::parser::ast::type_from_expr(expr),
    }
}

fn make_const_helper(name: String, value: Expr, return_type: BaseType) -> Decl {
    Decl::FnDecl {
        attributes: Vec::new(),
        is_inline: false,
        is_instance: false,
        extern_name: None,
        deprecated: None,
        must_use: false,
        visibility: crate::frontend::parser::ast::Visibility::Public,
        is_abstract: false,
        is_prototype: false,
        name: format!("__const_{}", name),
        generics: Vec::new(),
        generic_defaults: Vec::new(),
        params: Vec::new(),
        return_type,
        body: vec![Stmt::ReturnStmt(Some(value))],
        labels: Vec::new(),
        handle_block: Vec::new(),
    }
}

fn transform_member_list(
    list: &mut Vec<Decl>,
    target: &str,
    helpers: &mut Vec<Decl>,
    ctx: &MemberLowerCtx,
) {
    let old = std::mem::take(list);
    for mut member in old {
        match &mut member {
            Decl::ConstDecl { name, value, .. } => {
                let key = (target.to_string(), name.clone());
                let ty = ctx
                    .consts
                    .get(&key)
                    .map(|info| info.ty.clone())
                    .unwrap_or(BaseType::Unknown);
                helpers.push(make_const_helper(name.clone(), value.clone(), ty));
                continue;
            }
            Decl::FnDecl {
                name, attributes, ..
            } if AttributeRegistry::has(attributes, AttributeKind::Scoped) => {
                *name = scoped_hidden_name(name);
            }
            _ => {}
        }
        list.push(member);
    }
}

fn transform_impl_members_decl(decl: &mut Decl, ctx: &MemberLowerCtx) {
    match decl {
        Decl::ImplDecl {
            target,
            methods,
            handle_block,
            static_block,
            ..
        } => {
            let target_name = target.clone();
            let mut helpers = Vec::new();
            transform_member_list(methods, &target_name, &mut helpers, ctx);
            transform_member_list(handle_block, &target_name, &mut helpers, ctx);
            transform_member_list(static_block, &target_name, &mut helpers, ctx);
            static_block.extend(helpers);
        }
        Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
            for member in decls {
                transform_impl_members_decl(member, ctx);
            }
        }
        _ => {}
    }
}

fn lower_member_expr(expr: &mut Expr, ctx: &MemberLowerCtx) -> Result<(), String> {
    match expr {
        Expr::Call { callee, args, .. } => {
            if let Expr::PropertyAccess { object, property } = &mut **callee
                && let Expr::Identifier(type_name) = &**object
                && ctx
                    .dot_methods
                    .get(type_name)
                    .is_some_and(|methods| methods.contains(property))
            {
                let namespace = type_name.clone();
                let method = property.clone();
                **callee = Expr::NamespaceAccess {
                    namespace,
                    property: Box::new(Expr::Identifier(method)),
                };
            } else if let Expr::PropertyAccess { property, .. } = &**callee
                && ctx.scoped_names.contains(property)
            {
                return Err(format!(
                    "Semantic Error: '{}' is a #[scoped] method; call it with 'obj::{}()', not 'obj.{}()'",
                    property, property, property
                ));
            }
            lower_member_expr(callee, ctx)?;
            for arg in args {
                lower_member_expr(arg, ctx)?;
            }
        }
        Expr::PropertyAccess { object, property } => {
            if let Expr::Identifier(type_name) = &**object
                && let Some(info) = ctx.consts.get(&(type_name.clone(), property.clone()))
            {
                if !info.dot {
                    return Err(format!(
                        "Semantic Error: associated const '{}::{}' cannot be accessed with '.'; use '{}::{}' or add '#[dot]'",
                        type_name, property, type_name, property
                    ));
                }
                let namespace = type_name.clone();
                let helper = format!("__const_{}", property);
                *expr = Expr::Call {
                    callee: Box::new(Expr::NamespaceAccess {
                        namespace,
                        property: Box::new(Expr::Identifier(helper)),
                    }),
                    generics: Vec::new(),
                    args: Vec::new(),
                };
                return Ok(());
            }
            lower_member_expr(object, ctx)?;
        }
        Expr::NamespaceAccess {
            namespace,
            property,
        } => {
            if let Expr::Identifier(prop) = &**property {
                if ctx
                    .consts
                    .contains_key(&(namespace.clone(), prop.clone()))
                {
                    let helper = format!("__const_{}", prop);
                    let namespace = namespace.clone();
                    *expr = Expr::Call {
                        callee: Box::new(Expr::NamespaceAccess {
                            namespace,
                            property: Box::new(Expr::Identifier(helper)),
                        }),
                        generics: Vec::new(),
                        args: Vec::new(),
                    };
                    return Ok(());
                }
                if ctx.scoped_names.contains(prop) {
                    if !ctx.known_types.contains(namespace)
                        && !ctx.known_namespaces.contains(namespace)
                    {
                        let object = namespace.clone();
                        *expr = Expr::PropertyAccess {
                            object: Box::new(Expr::Identifier(object)),
                            property: scoped_hidden_name(prop),
                        };
                        return Ok(());
                    }
                    if ctx.known_types.contains(namespace)
                        && !ctx
                            .plain_methods
                            .get(namespace)
                            .is_some_and(|methods| methods.contains(prop))
                    {
                        return Err(format!(
                            "Semantic Error: '{}' is a #[scoped] method of '{}'; call it with 'obj::{}()', not '{}::{}()'",
                            prop, namespace, prop, namespace, prop
                        ));
                    }
                }
            }
            lower_member_expr(property, ctx)?;
        }
        Expr::ArrayLiteral(items) => {
            for item in items {
                lower_member_expr(item, ctx)?;
            }
        }
        Expr::Spread { operand, .. }
        | Expr::UnaryOp { operand, .. }
        | Expr::QuestionMark(operand)
        | Expr::Cast { expr: operand, .. } => lower_member_expr(operand, ctx)?,
        Expr::ObjectLiteral(stmts) => {
            for stmt in stmts {
                lower_member_stmt(stmt, ctx)?;
            }
        }
        Expr::Instantiate { target, args } => {
            lower_member_expr(target, ctx)?;
            for arg in args {
                lower_member_expr(arg, ctx)?;
            }
        }
        Expr::ArrayAllocate { size, length, .. } => {
            lower_member_expr(size, ctx)?;
            if let Some(length) = length {
                lower_member_expr(length, ctx)?;
            }
        }
        Expr::New { target, .. } => lower_member_expr(target, ctx)?,
        Expr::IndexAccess { object, indices } => {
            lower_member_expr(object, ctx)?;
            for index in indices {
                lower_member_expr(index, ctx)?;
            }
        }
        Expr::MacroCall { callee, args, .. } => {
            lower_member_expr(callee, ctx)?;
            for arg in args {
                lower_member_expr(arg, ctx)?;
            }
        }
        Expr::HandleCall { object, args, .. } => {
            lower_member_expr(object, ctx)?;
            for arg in args {
                lower_member_expr(arg, ctx)?;
            }
        }
        Expr::BinaryOp { left, right, .. } => {
            lower_member_expr(left, ctx)?;
            lower_member_expr(right, ctx)?;
        }
        Expr::PrefixUpdate { right, .. } => lower_member_expr(right, ctx)?,
        Expr::PostfixUpdate { left, .. } => lower_member_expr(left, ctx)?,
        Expr::Lambda { body, .. } => {
            for stmt in body {
                lower_member_stmt(stmt, ctx)?;
            }
        }
        Expr::IfExpr {
            condition,
            then_branch,
            else_branch,
        } => {
            lower_member_expr(condition, ctx)?;
            lower_member_expr(then_branch, ctx)?;
            lower_member_expr(else_branch, ctx)?;
        }
        Expr::BlockExpr {
            statements,
            final_expr,
        } => {
            for stmt in statements {
                lower_member_stmt(stmt, ctx)?;
            }
            if let Some(final_expr) = final_expr {
                lower_member_expr(final_expr, ctx)?;
            }
        }
        Expr::InPlaceBlock { body } => {
            for stmt in body {
                lower_member_stmt(stmt, ctx)?;
            }
        }
        Expr::ForeignBlock { chunks, .. } => {
            for chunk in chunks {
                match chunk {
                    ForeignChunk::Interpolation(expr) => lower_member_expr(expr, ctx)?,
                    ForeignChunk::Statements(stmts) => {
                        for stmt in stmts {
                            lower_member_stmt(stmt, ctx)?;
                        }
                    }
                    ForeignChunk::Static(_) => {}
                }
            }
        }
        Expr::LiteralInt(_)
        | Expr::LiteralUInt(_)
        | Expr::LiteralFloat(_)
        | Expr::LiteralString(_)
        | Expr::LiteralUString(_)
        | Expr::LiteralBool(_)
        | Expr::LiteralChar(_)
        | Expr::LiteralUChar(_)
        | Expr::LiteralVoid
        | Expr::LiteralUndefined
        | Expr::Identifier(_)
        | Expr::Label(_)
        | Expr::Super
        | Expr::This
        | Expr::Global
        | Expr::Default(_)
        | Expr::TokenStream(_) => {}
    }
    Ok(())
}

fn lower_member_block(
    block: &mut EitherBlock,
    ctx: &MemberLowerCtx,
) -> Result<(), String> {
    if let EitherBlock::Inline(stmts) = block {
        for stmt in stmts {
            lower_member_stmt(stmt, ctx)?;
        }
    }
    Ok(())
}

fn lower_member_decl(decl: &mut Decl, ctx: &MemberLowerCtx) -> Result<(), String> {
    match decl {
        Decl::VarDecl { value, .. }
        | Decl::ConstDecl { value, .. } => lower_member_expr(value, ctx)?,
        Decl::DestructureDecl { assignments, .. } => {
            for (_, _, value) in assignments {
                lower_member_expr(value, ctx)?;
            }
        }
        Decl::ObjectDestructureDecl { rhs, .. } => lower_member_expr(rhs, ctx)?,
        Decl::ArrayDecl { length, value, .. } => {
            lower_member_expr(length, ctx)?;
            lower_member_expr(value, ctx)?;
        }
        Decl::BlockDecl { statements, .. } => {
            for stmt in statements {
                lower_member_stmt(stmt, ctx)?;
            }
        }
        Decl::FnDecl {
            body,
            labels,
            handle_block,
            ..
        } => {
            for stmt in body {
                lower_member_stmt(stmt, ctx)?;
            }
            for label in labels {
                lower_member_decl(label, ctx)?;
            }
            for handler in handle_block {
                lower_member_decl(handler, ctx)?;
            }
        }
        Decl::ImplDecl {
            methods,
            handle_block,
            static_block,
            ..
        } => {
            for member in methods.iter_mut().chain(handle_block).chain(static_block) {
                lower_member_decl(member, ctx)?;
            }
        }
        Decl::StructDecl {
            public_block,
            private_block,
            protected_block,
            handle_block,
            static_block,
            ..
        } => {
            for member in public_block
                .iter_mut()
                .chain(private_block)
                .chain(protected_block)
                .chain(handle_block)
                .chain(static_block)
            {
                lower_member_decl(member, ctx)?;
            }
        }
        Decl::EnumDecl { handle_block, .. } => {
            for member in handle_block {
                lower_member_decl(member, ctx)?;
            }
        }
        Decl::LabelDecl { max_runs, body, .. } => {
            if let Some(max_runs) = max_runs {
                lower_member_expr(max_runs, ctx)?;
            }
            for stmt in body {
                lower_member_stmt(stmt, ctx)?;
            }
        }
        Decl::DefineDecl { value, .. } => {
            if let Some(value) = value {
                lower_member_expr(value, ctx)?;
            }
        }
        Decl::MacroDecl { body, .. } => {
            for stmt in body {
                lower_member_stmt(stmt, ctx)?;
            }
        }
        Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
            for member in decls {
                lower_member_decl(member, ctx)?;
            }
        }
        Decl::ExternBlockDecl { decls, .. } => {
            for member in decls {
                lower_member_decl(member, ctx)?;
            }
        }
        Decl::ObjectDecl { .. }
        | Decl::BlueprintDecl { .. }
        | Decl::FnAliasDecl { .. }
        | Decl::ExternFnDecl { .. }
        | Decl::Import { .. } => {}
    }
    Ok(())
}

fn lower_member_stmt(stmt: &mut Stmt, ctx: &MemberLowerCtx) -> Result<(), String> {
    match stmt {
        Stmt::Splice(items) | Stmt::Block(items) | Stmt::ThisBlock(items) => {
            for item in items {
                lower_member_stmt(item, ctx)?;
            }
        }
        Stmt::Declaration(decl) => lower_member_decl(decl, ctx)?,
        Stmt::CompileValidation { body, args } => {
            for item in body {
                lower_member_stmt(item, ctx)?;
            }
            for arg in args {
                lower_member_expr(arg, ctx)?;
            }
        }
        Stmt::CaseStmt {
            option,
            set,
            body,
        } => {
            lower_member_expr(option, ctx)?;
            lower_member_expr(set, ctx)?;
            for item in body {
                lower_member_stmt(item, ctx)?;
            }
        }
        Stmt::SwitchStmt {
            condition, cases, ..
        } => {
            lower_member_expr(condition, ctx)?;
            for case in cases {
                lower_member_stmt(case, ctx)?;
            }
        }
        Stmt::ReturnStmt(Some(expr))
        | Stmt::YieldStmt(Some(expr))
        | Stmt::CallStmt(expr)
        | Stmt::ExpressionStmt(expr)
        | Stmt::PanicStmt { value: expr, .. }
        | Stmt::AddPropertyStmt { value: expr, .. }
        | Stmt::GotoStmt(expr)
        | Stmt::DelStmt { target: expr, .. } => lower_member_expr(expr, ctx)?,
        Stmt::ForIn {
            item_decl,
            iterable,
            body,
        } => {
            lower_member_stmt(item_decl, ctx)?;
            lower_member_expr(iterable, ctx)?;
            for item in body {
                lower_member_stmt(item, ctx)?;
            }
        }
        Stmt::ReassignStmt { target, value, .. } => {
            lower_member_expr(target, ctx)?;
            lower_member_expr(value, ctx)?;
        }
        Stmt::IfStmt {
            condition,
            then_block,
            else_block,
        } => {
            lower_member_expr(condition, ctx)?;
            for item in then_block {
                lower_member_stmt(item, ctx)?;
            }
            if let Some(items) = else_block {
                for item in items {
                    lower_member_stmt(item, ctx)?;
                }
            }
        }
        Stmt::LoopStmt { count, body } => {
            if let Some(count) = count {
                lower_member_expr(count, ctx)?;
            }
            lower_member_block(body, ctx)?;
        }
        Stmt::WhileStmt { condition, body } => {
            lower_member_expr(condition, ctx)?;
            lower_member_block(body, ctx)?;
        }
        Stmt::DoWhileStmt { body, condition } => {
            lower_member_block(body, ctx)?;
            lower_member_expr(condition, ctx)?;
        }
        Stmt::ForStmt {
            init,
            condition,
            increment,
            body,
        } => {
            if let Some(init) = init {
                lower_member_stmt(init, ctx)?;
            }
            if let Some(condition) = condition {
                lower_member_expr(condition, ctx)?;
            }
            if let Some(increment) = increment {
                lower_member_stmt(increment, ctx)?;
            }
            lower_member_block(body, ctx)?;
        }
        Stmt::ForInStmt {
            item,
            iterable,
            body,
        } => {
            lower_member_stmt(item, ctx)?;
            lower_member_expr(iterable, ctx)?;
            lower_member_block(body, ctx)?;
        }
        Stmt::ReturnStmt(None)
        | Stmt::YieldStmt(None)
        | Stmt::BreakStmt
        | Stmt::ContinueStmt
        | Stmt::LeaveStmt
        | Stmt::UsingStmt(_) => {}
    }
    Ok(())
}

fn lower_impl_member_attributes(asts: &mut [&mut Vec<Stmt>]) -> Result<(), String> {
    let mut ctx = MemberLowerCtx {
        known_types: std::collections::HashSet::new(),
        known_namespaces: std::collections::HashSet::new(),
        scoped_names: std::collections::HashSet::new(),
        plain_methods: std::collections::HashMap::new(),
        dot_methods: std::collections::HashMap::new(),
        consts: std::collections::HashMap::new(),
    };
    for ast in asts.iter() {
        for stmt in ast.iter() {
            if let Stmt::Declaration(decl) = stmt {
                collect_member_context_decl(decl, &mut ctx);
            }
        }
    }
    let const_keys: Vec<(String, String)> = ctx.consts.keys().cloned().collect();
    for key in const_keys {
        let expr = ctx.consts[&key].expr.clone();
        let ty = infer_const_type(&expr, &ctx.consts, &mut std::collections::HashSet::new());
        if let Some(info) = ctx.consts.get_mut(&key) {
            info.ty = ty;
        }
    }
    for ast in asts.iter_mut() {
        for stmt in ast.iter_mut() {
            if let Stmt::Declaration(decl) = stmt {
                transform_impl_members_decl(decl, &ctx);
            }
        }
    }
    for ast in asts.iter_mut() {
        for stmt in ast.iter_mut() {
            if let Stmt::Declaration(decl) = stmt {
                lower_member_decl(decl, &ctx)?;
            }
        }
    }
    Ok(())
}

fn check_field_method_collisions(asts: &mut [&mut Vec<Stmt>]) -> Result<(), String> {
    struct TypeInfo {
        fields: std::collections::HashSet<String>,
        methods: std::collections::HashSet<String>,
        parent: Option<String>,
    }
    fn collect_blocks(
        blocks: &[&Vec<Decl>],
        fields: &mut std::collections::HashSet<String>,
        methods: &mut std::collections::HashSet<String>,
    ) {
        for block in blocks {
            for member in block.iter() {
                match member {
                    Decl::VarDecl { name, .. } | Decl::ArrayDecl { name, .. } => {
                        fields.insert(name.clone());
                    }
                    Decl::FnDecl { name, .. } => {
                        methods.insert(name.clone());
                    }
                    _ => {}
                }
            }
        }
    }
    fn walk_decl(
        decl: &Decl,
        types: &mut std::collections::HashMap<String, TypeInfo>,
    ) {
        match decl {
            Decl::StructDecl {
                name,
                parent,
                public_block,
                private_block,
                protected_block,
                layout_fields,
                static_block,
                ..
            } => {
                let entry = types.entry(name.clone()).or_insert_with(|| TypeInfo {
                    fields: std::collections::HashSet::new(),
                    methods: std::collections::HashSet::new(),
                    parent: parent.clone(),
                });
                entry.parent = parent.clone();
                collect_blocks(
                    &[public_block, private_block, protected_block, layout_fields],
                    &mut entry.fields,
                    &mut entry.methods,
                );
                for member in static_block {
                    if let Decl::FnDecl { name, .. } = member {
                        entry.methods.insert(name.clone());
                    }
                }
            }
            Decl::ImplDecl {
                target,
                methods,
                static_block,
                ..
            } => {
                let entry = types.entry(target.clone()).or_insert_with(|| TypeInfo {
                    fields: std::collections::HashSet::new(),
                    methods: std::collections::HashSet::new(),
                    parent: None,
                });
                for member in methods.iter().chain(static_block) {
                    if let Decl::FnDecl { name, .. } = member {
                        entry.methods.insert(name.clone());
                    }
                }
            }
            Decl::EnumDecl { name, .. } => {
                types.entry(name.clone()).or_insert_with(|| TypeInfo {
                    fields: std::collections::HashSet::new(),
                    methods: std::collections::HashSet::new(),
                    parent: None,
                });
            }
            Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
                for member in decls {
                    walk_decl(member, types);
                }
            }
            _ => {}
        }
    }
    let mut types = std::collections::HashMap::new();
    for ast in asts.iter() {
        for stmt in ast.iter() {
            if let Stmt::Declaration(decl) = stmt {
                walk_decl(decl, &mut types);
            }
        }
    }
    fn ancestor_members(
        name: &str,
        types: &std::collections::HashMap<String, TypeInfo>,
        depth: usize,
    ) -> (std::collections::HashSet<String>, std::collections::HashSet<String>) {
        let mut fields = std::collections::HashSet::new();
        let mut methods = std::collections::HashSet::new();
        if depth > 64 {
            return (fields, methods);
        }
        if let Some(info) = types.get(name)
            && let Some(parent) = &info.parent
        {
            let (ancestor_fields, ancestor_methods) =
                ancestor_members(parent, types, depth + 1);
            fields.extend(ancestor_fields);
            methods.extend(ancestor_methods);
            if let Some(parent_info) = types.get(parent) {
                fields.extend(parent_info.fields.iter().cloned());
                methods.extend(parent_info.methods.iter().cloned());
            }
        }
        (fields, methods)
    }
    for (name, info) in &types {
        let (inherited_fields, inherited_methods) = ancestor_members(name, &types, 0);
        let mut all_methods = info.methods.clone();
        all_methods.extend(inherited_methods);
        let mut all_fields = info.fields.clone();
        all_fields.extend(inherited_fields);
        // This checker only reports field-vs-method collisions. Parent and
        // child fields flattened onto the same layout are legal; inherited
        // field-vs-field collisions are handled by the #[extend] lowering.
        let collision = all_fields
            .iter()
            .find(|field| all_methods.contains(*field))
            .cloned();
        if let Some(collision) = collision {
            return Err(format!(
                "Compile-time Error: field '{}' collides with a method of the same name in '{}'",
                collision, name
            ));
        }
    }
    Ok(())
}

fn clear_builtin_attributes(stmts: &mut [Stmt]) {
    fn clear_decl(decl: &mut Decl) {
        match decl {
            Decl::StructDecl {
                attributes,
                public_block,
                private_block,
                protected_block,
                handle_block,
                static_block,
                ..
            } => {
                attributes.retain(|a| AttributeRegistry::resolve(&a.name).is_none());
                for member in public_block
                    .iter_mut()
                    .chain(private_block)
                    .chain(protected_block)
                    .chain(handle_block)
                    .chain(static_block)
                {
                    clear_decl(member);
                }
            }
            Decl::ImplDecl {
                attributes,
                methods,
                handle_block,
                static_block,
                ..
            } => {
                attributes.retain(|a| AttributeRegistry::resolve(&a.name).is_none());
                for member in methods.iter_mut().chain(handle_block).chain(static_block) {
                    clear_decl(member);
                }
            }
            Decl::FnDecl {
                attributes,
                handle_block,
                ..
            }
            | Decl::EnumDecl {
                attributes,
                handle_block,
                ..
            } => {
                attributes.retain(|a| AttributeRegistry::resolve(&a.name).is_none());
                for member in handle_block {
                    clear_decl(member);
                }
            }
            Decl::MacroDecl { attributes, .. }
            | Decl::DefineDecl { attributes, .. }
            | Decl::ConstDecl { attributes, .. } => {
                attributes.retain(|a| AttributeRegistry::resolve(&a.name).is_none())
            }
            Decl::NamespaceDecl { decls, .. } | Decl::CompileDecl { decls, .. } => {
                for member in decls {
                    clear_decl(member);
                }
            }
            _ => {}
        }
    }
    for stmt in stmts {
        if let Stmt::Declaration(decl) = stmt {
            clear_decl(decl);
        }
    }
}

fn deprecated_value(attributes: &[Attribute]) -> Option<Option<String>> {
    attributes
        .iter()
        .find(|a| AttributeRegistry::resolve(&a.name) == Some(AttributeKind::Deprecated))
        .map(|a| match a.args.first() {
            Some(Expr::LiteralString(reason)) => Some(reason.clone()),
            _ => None,
        })
}
fn diagnostic_placeholder(a: &Attribute, message: &str) -> String {
    format!(
        "Semantic Error: {} (span {}..{})",
        message, a.span.lo, a.span.hi
    )
}
