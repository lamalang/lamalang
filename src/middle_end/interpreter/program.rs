use crate::frontend::parser::ast::{BaseType, BlueprintDef, BlueprintShareDirective, Decl, Stmt};
use crate::middle_end::interpreter::value::FunctionValue;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone)]
pub struct ExternalFunction {
    pub library: Option<String>,
    pub symbol: String,
    pub params: Vec<BaseType>,
    pub return_type: BaseType,
}

#[derive(Clone, Default)]
pub struct ProgramTables {
    pub functions: HashMap<String, Vec<FunctionValue>>,
    pub function_aliases: HashMap<String, String>,
    pub constants: HashMap<String, crate::frontend::parser::ast::Expr>,
    pub global_declarations: Vec<Decl>,
    pub methods: HashMap<String, Vec<FunctionValue>>,
    pub handles: HashMap<String, Vec<FunctionValue>>,
    pub structs: HashMap<String, Decl>,
    pub enums: HashMap<String, Decl>,
    pub blueprints: HashMap<String, Decl>,
    pub macros: HashMap<String, Vec<Decl>>,
    pub user_attributes: HashMap<String, Decl>,
    pub native_intrinsics: HashMap<String, String>,
    pub extern_functions: HashMap<String, Vec<ExternalFunction>>,
}

/// Strips generic arguments and type-namespace prefixes so `unique<Tracked>`
/// and `blueprint::unique` both resolve to the plain type name `unique`.
pub fn base_type_name(name: &str) -> &str {
    let name = name.split('<').next().unwrap_or(name).trim();
    name.rsplit("::").next().unwrap_or(name).trim()
}

pub fn fn_value(decl: &Decl) -> Option<FunctionValue> {
    match decl {
        Decl::FnDecl {
            is_prototype: true, ..
        } => None,
        Decl::FnDecl {
            name,
            generics,
            params,
            body,
            labels,
            handle_block,
            return_type,
            ..
        } => Some(FunctionValue {
            name: name.clone(),
            namespace: None,
            generics: generics.clone(),
            params: params.clone(),
            body: body.clone(),
            labels: labels.clone(),
            handle_block: handle_block.clone(),
            closure_env: None,
            return_type: return_type.clone(),
        }),
        Decl::BlockDecl {
            name,
            return_type,
            statements,
            ..
        } => Some(FunctionValue {
            name: name.clone(),
            namespace: None,
            generics: Vec::new(),
            params: Vec::new(),
            body: statements.clone(),
            labels: Vec::new(),
            handle_block: Vec::new(),
            closure_env: None,
            return_type: return_type.clone().unwrap_or(BaseType::Void),
        }),
        _ => None,
    }
}

/// `type name = T;` members inside a blueprint body parse as fields whose
/// type is `type`/`type[]` — they are compile-time aliases, not runtime
/// storage, so default materialization skips them.
fn is_type_alias_field(type_node: &BaseType) -> bool {
    match type_node {
        BaseType::Type(_) => true,
        BaseType::Array { base_type, .. } => matches!(**base_type, BaseType::Type(_)),
        _ => false,
    }
}

fn register_fn_list(
    methods: &mut HashMap<String, Vec<FunctionValue>>,
    type_name: &str,
    decls: &[Decl],
    generics: &[BaseType],
) {
    let type_key = if type_name == "array"
        && generics.len() == 1
        && !matches!(generics[0], BaseType::GenericParam(_))
    {
        format!("array<{}>", generics[0].as_str())
    } else {
        base_type_name(type_name).to_string()
    };
    for decl in decls {
        if let Some(mut function) = fn_value(decl) {
            function.generics.extend_from_slice(generics);
            methods
                .entry(format!("{}::{}", type_key, function.name))
                .or_default()
                .push(function);
        }
    }
}

impl ProgramTables {
    pub fn collect(main: &[Stmt], modules: &[(String, Vec<Stmt>)]) -> Rc<Self> {
        let mut tables = Self::default();
        for (module_name, statements) in modules {
            // Namespace keys for this module: the full `a::b::mod` path
            // plus the short last segment (`mod`) so both
            // `a::b::mod::f()` and `mod::f()` resolve. Functions also keep
            // a bare-name entry for unqualified cross-module calls; calls
            // inside the module prefer the qualified key first.
            let segs: Vec<String> = module_name
                .split('/')
                .map(|s| s.replace('-', "_"))
                .collect();
            let mut keys: Vec<String> = Vec::new();
            let full = segs.join("::");
            if !full.is_empty() {
                keys.push(full.clone());
            }
            if let Some(last) = segs.last()
                && last != &full
            {
                keys.push(last.clone());
            }
            for statement in statements {
                if let Stmt::Declaration(decl) = statement {
                    tables.register_module_decl(decl, &keys);
                    if matches!(decl, Decl::VarDecl { .. } | Decl::ArrayDecl { .. }) {
                        tables.global_declarations.push(decl.clone());
                    }
                }
            }
        }
        for statement in main {
            if let Stmt::Declaration(decl) = statement {
                tables.register(decl);
                if matches!(decl, Decl::VarDecl { .. } | Decl::ArrayDecl { .. }) {
                    tables.global_declarations.push(decl.clone());
                }
            }
        }
        Rc::new(tables)
    }

    /// Registers one module-level declaration. Functions/blocks get a
    /// qualified entry per namespace key plus one bare-name entry;
    /// everything else defers to [`Self::register`].
    fn register_module_decl(&mut self, decl: &Decl, namespaces: &[String]) {
        match decl {
            Decl::FnDecl { .. } | Decl::BlockDecl { .. } => {
                if let Some(mut function) = fn_value(decl) {
                    function.namespace = namespaces.first().cloned();
                    for ns in namespaces {
                        let qualified = format!("{ns}::{}", function.name);
                        let mut qualified_fn = function.clone();
                        qualified_fn.name = qualified.clone();
                        self.functions
                            .entry(qualified)
                            .or_default()
                            .push(qualified_fn);
                    }
                    self.functions
                        .entry(function.name.clone())
                        .or_default()
                        .push(function);
                }
            }
            _ => self.register(decl),
        }
    }

    fn register(&mut self, decl: &Decl) {
        match decl {
            Decl::FnDecl { name, .. } => {
                if let Some(function) = fn_value(decl) {
                    self.functions
                        .entry(name.clone())
                        .or_default()
                        .push(function);
                }
            }
            Decl::ExternBlockDecl { header, decls, .. } => {
                for nested in decls {
                    self.register_external(nested, header.as_deref());
                }
            }
            Decl::ExternFnDecl { .. } => self.register_external(decl, None),
            Decl::BlockDecl { name, .. } => {
                if let Some(function) = fn_value(decl) {
                    self.functions
                        .entry(name.clone())
                        .or_default()
                        .push(function);
                }
            }
            Decl::StructDecl {
                name,
                generics,
                public_block,
                private_block,
                protected_block,
                handle_block,
                static_block,
                share_directive,
                ..
            } => {
                self.structs.insert(name.clone(), decl.clone());
                // Methods declared inside visibility blocks
                // (`public -> { fn push() ... }`) register alongside
                // `handle`/`static` blocks — field decls are ignored by
                // `fn_value`.
                register_fn_list(&mut self.methods, name, public_block, generics);
                register_fn_list(&mut self.methods, name, private_block, generics);
                register_fn_list(&mut self.methods, name, protected_block, generics);
                register_fn_list(&mut self.methods, name, handle_block, generics);
                register_fn_list(&mut self.methods, name, static_block, generics);
                let _ = share_directive;
            }
            Decl::EnumDecl {
                name,
                generics,
                handle_block,
                ..
            } => {
                self.enums.insert(name.clone(), decl.clone());
                register_fn_list(&mut self.methods, name, handle_block, generics);
            }
            Decl::BlueprintDecl { name, .. } => {
                self.blueprints.insert(name.clone(), decl.clone());
            }
            Decl::ImplDecl {
                target,
                methods,
                handle_block,
                static_block,
                target_generics,
                ..
            } => {
                register_fn_list(&mut self.methods, target, methods, target_generics);
                register_fn_list(
                    &mut self.methods,
                    target,
                    handle_block,
                    target_generics,
                );
                register_fn_list(&mut self.methods, target, static_block, target_generics);
            }
            Decl::MacroDecl { name, .. } => {
                self.macros
                    .entry(name.clone())
                    .or_default()
                    .push(decl.clone());
            }
            Decl::NamespaceDecl { name, decls, .. } => {
                self.register_namespace(name, decls);
            }
            Decl::FnAliasDecl { name, target, .. } => {
                self.function_aliases.insert(name.clone(), target.clone());
            }
            Decl::DefineDecl {
                name,
                value: Some(value),
                ..
            } => {
                self.constants.insert(name.clone(), value.clone());
            }
            _ => {}
        }
    }

    fn register_external(&mut self, decl: &Decl, header: Option<&str>) {
        let (name, symbol, params, return_type) = match decl {
            Decl::FnDecl {
                name,
                extern_name,
                params,
                return_type,
                is_prototype: true,
                ..
            } => (
                name.clone(),
                extern_name.clone().unwrap_or_else(|| name.clone()),
                params.iter().map(|p| p.type_node.clone()).collect(),
                return_type.clone(),
            ),
            Decl::ExternFnDecl {
                name,
                alias,
                params,
                return_type,
                ..
            } => (
                name.clone(),
                alias.clone().unwrap_or_else(|| name.clone()),
                params.iter().map(|p| p.type_node.clone()).collect(),
                return_type.clone(),
            ),
            _ => return,
        };
        let entry = ExternalFunction {
            library: header.map(str::to_owned),
            symbol,
            params,
            return_type,
        };
        self.extern_functions
            .entry(name.clone())
            .or_default()
            .push(entry.clone());
        self.extern_functions
            .entry(format!("@c::{name}"))
            .or_default()
            .push(entry);
    }

    fn register_namespace(&mut self, namespace: &str, decls: &[Decl]) {
        for decl in decls {
            match decl {
                Decl::FnDecl { name, .. } | Decl::BlockDecl { name, .. } => {
                    if let Some(mut function) = fn_value(decl) {
                        function.namespace = Some(namespace.to_string());
                        let qualified_name = format!("{namespace}::{name}");
                        function.name = qualified_name.clone();
                        self.functions
                            .entry(qualified_name)
                            .or_default()
                            .push(function.clone());
                        function.name = name.clone();
                        self.functions
                            .entry(name.clone())
                            .or_default()
                            .push(function);
                    }
                }
                Decl::NamespaceDecl {
                    name: nested_name,
                    decls,
                    ..
                } => self.register_namespace(&format!("{namespace}::{nested_name}"), decls),
                Decl::FnAliasDecl { name, target, .. } => {
                    let qualified_name = format!("{namespace}::{name}");
                    let qualified_target = if target.contains("::") {
                        target.clone()
                    } else {
                        format!("{namespace}::{target}")
                    };
                    self.function_aliases
                        .insert(qualified_name, qualified_target.clone());
                    self.function_aliases.insert(name.clone(), qualified_target);
                }
                _ => self.register(decl),
            }
        }
    }

    /// All functions named `name`, in registration order. Callers filter
    /// by arity and score by argument types for overload resolution.
    pub fn functions_named(&self, name: &str) -> &[FunctionValue] {
        self.functions.get(name).map(Vec::as_slice).unwrap_or(&[])
    }

    /// All methods/handles named `method_name` on `type_name` (both the
    /// `Type::method` and `type_name::method` keys), in registration order.
    pub fn methods_named(&self, type_name: &str, method_name: &str) -> Vec<FunctionValue> {
        let base = base_type_name(type_name);
        let mut out = Vec::new();
        let aliases = [
            method_name.to_string(),
            method_name.trim_start_matches('$').to_string(),
            format!("${}", method_name.trim_start_matches('$')),
        ];
        for alias in aliases {
            let mut keys = Vec::new();
            if type_name != base {
                keys.push(format!("{}::{}", type_name, alias));
            }
            let base_key = format!("{}::{}", base, alias);
            if !keys.contains(&base_key) {
                keys.push(base_key);
            }
            for key in keys {
                if let Some(candidates) = self.methods.get(&key) {
                    out.extend(candidates.iter().cloned());
                }
            }
        }
        out
    }

    pub fn function(&self, name: &str, arity: usize) -> Option<FunctionValue> {
        self.functions
            .get(name)?
            .iter()
            .find(|function| {
                let required = function
                    .params
                    .iter()
                    .filter(|param| param.default_value.is_none() && !param.is_variadic)
                    .count();
                (function.params.iter().any(|param| param.is_variadic) && arity >= required)
                    || (arity >= required && arity <= function.params.len())
            })
            .cloned()
    }

    /// Finds a method or handle implementation for `type_name::method_name`
    /// with the given argument count (excluding the implicit `this`).
    pub fn method(
        &self,
        type_name: &str,
        method_name: &str,
        arity: usize,
    ) -> Option<FunctionValue> {
        let base = base_type_name(type_name);
        for key in [
            format!("{}::{}", base, method_name),
            format!("{}::{}", type_name, method_name),
        ] {
            if let Some(function) = self.methods.get(&key).and_then(|candidates| {
                candidates.iter().find(|function| {
                    let required = function
                        .params
                        .iter()
                        .filter(|param| param.default_value.is_none() && !param.is_variadic)
                        .count();
                    (function.params.iter().any(|param| param.is_variadic) && arity >= required)
                        || (arity >= required && arity <= function.params.len())
                })
            }) {
                return Some(function.clone());
            }
        }
        None
    }

    /// Returns true when `type_name` implements the named handle method.
    pub fn has_handle(&self, type_name: &str, handle_name: &str) -> bool {
        self.method(type_name, handle_name, 1).is_some()
            || self.method(type_name, handle_name, 0).is_some()
    }

    /// The `share` directive declared on a struct or blueprint, if any.
    pub fn share_directive(&self, type_name: &str) -> Option<BlueprintShareDirective> {
        let base = base_type_name(type_name);
        if let Some(Decl::StructDecl {
            share_directive, ..
        }) = self.structs.get(base)
        {
            return share_directive.clone();
        }
        if let Some(Decl::BlueprintDecl {
            share_directive, ..
        }) = self.blueprints.get(base)
        {
            return share_directive.clone();
        }
        None
    }

    /// Field declarations (name + default expression) for a blueprint's
    /// explicit field list, used to materialize default instances.
    pub fn blueprint_fields(
        &self,
        type_name: &str,
    ) -> Option<Vec<(String, BaseType, Option<crate::frontend::parser::ast::Expr>)>> {
        let base = base_type_name(type_name);
        let Decl::BlueprintDecl { definition, .. } = self.blueprints.get(base)? else {
            return None;
        };
        if let BlueprintDef::Explicit(fields) = definition {
            Some(
                fields
                    .iter()
                    .filter(|field| {
                        !field.is_static && !is_type_alias_field(&field.type_node)
                    })
                    .map(|field| {
                        (
                            field.name.clone(),
                            field.type_node.clone(),
                            field.default_value.clone(),
                        )
                    })
                    .collect(),
            )
        } else {
            None
        }
    }
}
