use crate::frontend::parser::ast::Expr;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct InterpreterEnv {
    variables: HashMap<String, Expr>,
    /// Comptime type names tracked alongside values so constructs like
    /// `throw e` can resolve `handle fn throw()` on the thrown type even
    /// after the value itself has been folded to a simpler `Expr`.
    types: HashMap<String, String>,
    parent: Option<Box<InterpreterEnv>>,
}

impl Default for InterpreterEnv {
    fn default() -> Self {
        Self::new()
    }
}

impl InterpreterEnv {
    pub fn new() -> Self {
        Self {
            variables: HashMap::new(),
            types: HashMap::new(),
            parent: None,
        }
    }

    pub fn with_parent(parent: InterpreterEnv) -> Self {
        Self {
            variables: HashMap::new(),
            types: HashMap::new(),
            parent: Some(Box::new(parent)),
        }
    }

    pub fn push_scope(&mut self) {
        let old = std::mem::take(self);
        *self = InterpreterEnv::with_parent(old);
    }

    pub fn pop_scope(&mut self) {
        if let Some(parent) = self.parent.take() {
            *self = *parent;
        }
    }

    pub fn define(&mut self, name: String, value: Expr) {
        self.variables.insert(name, value);
    }

    pub fn define_type(&mut self, name: &str, ty: String) {
        self.types.insert(name.to_string(), ty);
    }

    pub fn get_type(&self, name: &str) -> Option<String> {
        if let Some(ty) = self.types.get(name) {
            Some(ty.clone())
        } else {
            self.parent.as_ref().and_then(|p| p.get_type(name))
        }
    }

    pub fn assign(&mut self, name: &str, value: Expr) -> Result<(), String> {
        if self.variables.contains_key(name) {
            self.variables.insert(name.to_string(), value);
            Ok(())
        } else if let Some(ref mut parent) = self.parent {
            parent.assign(name, value)
        } else {
            Err(format!("Undefined variable '{}' at compile time.", name))
        }
    }

    pub fn get_ref(&self, name: &str) -> Option<&Expr> {
        if let Some(val) = self.variables.get(name) {
            Some(val)
        } else if let Some(ref parent) = self.parent {
            parent.get_ref(name)
        } else {
            None
        }
    }

    pub fn contains(&self, name: &str) -> bool {
        self.variables.contains_key(name) || self.parent.as_ref().is_some_and(|p| p.contains(name))
    }

    pub fn get(&self, name: &str) -> Result<Expr, String> {
        if let Some(val) = self.get_ref(name) {
            Ok(val.clone())
        } else {
            Err(format!("Undefined variable '{}' at compile time.", name))
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.variables.remove(name);
        self.types.remove(name);
        if let Some(ref mut parent) = self.parent {
            parent.remove(name);
        }
    }
}
