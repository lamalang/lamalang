//! Runtime and compile-time values used by the production interpreter.

use crate::frontend::lexer::token::{TokenKind as TokenValue, TokenStream};
use crate::frontend::parser::ast::{BaseType, Decl, Param, Stmt};
use indexmap::IndexMap;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

pub type EnvFrame = Rc<RefCell<Frame>>;

#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// Insertion-ordered so scope-exit `drop` handles run in reverse
    /// declaration order, matching the C99/C++ backends.
    pub values: IndexMap<String, Rc<RefCell<Value>>>,
    /// Declared types for local bindings, used by `.len` to distinguish
    /// C-style `str` (bytes) from Rust-style `ustr` (Unicode scalars).
    pub types: IndexMap<String, BaseType>,
    pub parent: Option<EnvFrame>,
}

impl Frame {
    pub fn child(parent: &EnvFrame) -> EnvFrame {
        Rc::new(RefCell::new(Self {
            values: IndexMap::new(),
            types: IndexMap::new(),
            parent: Some(parent.clone()),
        }))
    }

    pub fn define(frame: &EnvFrame, name: impl Into<String>, value: Value) {
        frame
            .borrow_mut()
            .values
            .insert(name.into(), Rc::new(RefCell::new(value)));
    }

    pub fn define_typed(
        frame: &EnvFrame,
        name: impl Into<String>,
        value: Value,
        type_node: BaseType,
    ) {
        let name = name.into();
        let mut borrowed = frame.borrow_mut();
        borrowed
            .values
            .insert(name.clone(), Rc::new(RefCell::new(value)));
        borrowed.types.insert(name, type_node);
    }

    pub fn get_type(frame: &EnvFrame, name: &str) -> Option<BaseType> {
        let borrowed = frame.borrow();
        if borrowed.values.contains_key(name) {
            return borrowed.types.get(name).cloned();
        }
        let parent = borrowed.parent.clone();
        drop(borrowed);
        parent.and_then(|parent| Self::get_type(&parent, name))
    }

    pub fn get_slot(frame: &EnvFrame, name: &str) -> Option<Rc<RefCell<Value>>> {
        let (slot, parent) = {
            let borrowed = frame.borrow();
            (borrowed.values.get(name).cloned(), borrowed.parent.clone())
        };
        slot.or_else(|| parent.and_then(|parent| Self::get_slot(&parent, name)))
    }

    pub fn get(frame: &EnvFrame, name: &str) -> Option<Value> {
        Self::get_slot(frame, name).map(|slot| slot.borrow().clone())
    }

    pub fn assign(frame: &EnvFrame, name: &str, value: Value) -> bool {
        if let Some(slot) = Self::get_slot(frame, name) {
            *slot.borrow_mut() = value;
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Debug)]
pub enum RefTarget {
    Slot(Rc<RefCell<Value>>),
    ArrayElem {
        array: Rc<RefCell<Vec<Value>>>,
        index: usize,
    },
    StructField {
        fields: Rc<RefCell<IndexMap<String, Value>>>,
        field: String,
    },
}

impl RefTarget {
    pub fn read(&self) -> Result<Value, String> {
        match self {
            Self::Slot(slot) => Ok(slot.borrow().deref()),
            Self::ArrayElem { array, index } => array
                .borrow()
                .get(*index)
                .map(Value::deref)
                .ok_or_else(|| format!("pointer index {index} out of bounds")),
            Self::StructField { fields, field } => Ok(fields
                .borrow()
                .get(field)
                .map(Value::deref)
                .unwrap_or(Value::Undefined)),
        }
    }

    pub fn write(&self, value: Value) -> Result<(), String> {
        match self {
            Self::Slot(slot) => {
                *slot.borrow_mut() = value;
                Ok(())
            }
            Self::ArrayElem { array, index } => {
                let mut items = array.borrow_mut();
                if let Some(elem) = items.get_mut(*index) {
                    *elem = value;
                    Ok(())
                } else {
                    Err(format!("pointer index {index} out of bounds"))
                }
            }
            Self::StructField { fields, field } => {
                fields.borrow_mut().insert(field.clone(), value);
                Ok(())
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct FunctionValue {
    pub name: String,
    /// Namespace the function was declared in (e.g. `other_mod` for
    /// `other_mod::other_value`). Unqualified calls inside the function
    /// resolve against this namespace before the global table.
    pub namespace: Option<String>,
    pub generics: Vec<BaseType>,
    pub params: Vec<Param>,
    pub body: Vec<Stmt>,
    pub labels: Vec<Decl>,
    pub handle_block: Vec<Decl>,
    pub closure_env: Option<EnvFrame>,
    /// Declared return type; used to apply `share` copy semantics on
    /// `return` of reference-counted wrapper values.
    pub return_type: BaseType,
}

#[derive(Clone, Debug)]
pub enum Value {
    Int(i128),
    UInt(u128),
    Float(f64),
    Bool(bool),
    Char(char),
    Str(String),
    Void,
    Undefined,
    Array(Rc<RefCell<Vec<Value>>>),
    Iterator {
        items: Rc<RefCell<Vec<Value>>>,
        index: Rc<RefCell<usize>>,
    },
    Tuple(Vec<Value>),
    Struct {
        type_name: String,
        fields: Rc<RefCell<IndexMap<String, Value>>>,
    },
    Enum {
        enum_name: String,
        variant: String,
        payload: Vec<Value>,
    },
    Function(FunctionValue),
    NativeFn(String),
    Ref {
        target: RefTarget,
        mutable: bool,
    },
    Type(BaseType),
    TokenStream(TokenStream),
    Token(TokenValue),
    TokenKind {
        variant: String,
        payload: Option<Box<Value>>,
    },
    AstItem(Rc<RefCell<Decl>>),
    TomlDoc(toml::Value),
}

impl Value {
    fn array_is_string(values: &[Self]) -> bool {
        let contains_char = values
            .iter()
            .any(|value| matches!(value.deref(), Self::Char(_)));
        let has_null_terminator = values
            .iter()
            .any(|value| matches!(value.deref(), Self::Int(0)));
        (contains_char || has_null_terminator)
            && values.iter().all(|value| {
                matches!(value.deref(), Self::Char(_) | Self::Str(_) | Self::Int(0))
            })
    }

    pub fn is_string_array(&self) -> bool {
        match self.deref() {
            Self::Array(values) => Self::array_is_string(&values.borrow()),
            _ => false,
        }
    }

    pub fn deref(&self) -> Value {
        match self {
            Self::Ref { target, .. } => target.read().unwrap_or(Self::Undefined),
            value => value.clone(),
        }
    }

    pub fn truthy(&self) -> bool {
        match self.deref() {
            Self::Bool(value) => value,
            Self::Int(value) => value != 0,
            Self::UInt(value) => value != 0,
            Self::Float(value) => value != 0.0,
            Self::Str(value) => !value.is_empty(),
            Self::Array(value) => !value.borrow().is_empty(),
            Self::Void | Self::Undefined => false,
            _ => true,
        }
    }

    pub fn as_string(&self) -> String {
        match self.deref() {
            Self::Str(value) => value,
            Self::Char(value) => value.to_string(),
            Self::Bool(value) => value.to_string(),
            Self::Int(value) => value.to_string(),
            Self::UInt(value) => value.to_string(),
            Self::Float(value) => value.to_string(),
            Self::Void => String::new(),
            Self::Undefined => "undefined".to_string(),
            Self::Enum { variant, .. } => variant.clone(),
            Self::Array(values) => {
                let values = values.borrow();
                if Self::array_is_string(&values) {
                    values.iter().fold(String::new(), |mut output, value| {
                        match value.deref() {
                            Self::Char(character) => output.push(character),
                            Self::Str(fragment) => output.push_str(&fragment),
                            Self::Int(0) => {}
                            _ => unreachable!(),
                        }
                        output
                    })
                } else {
                    format!(
                        "[{}]",
                        values
                            .iter()
                            .map(Self::as_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
            value => format!("{value:?}"),
        }
    }

    pub fn to_const_expr(&self) -> Option<crate::frontend::parser::ast::Expr> {
        use crate::frontend::parser::ast::Expr;
        match self.deref() {
            Self::Int(value) => Some(Expr::LiteralInt(value)),
            Self::UInt(value) => Some(Expr::LiteralUInt(value)),
            Self::Float(value) => Some(Expr::LiteralFloat(value)),
            Self::Bool(value) => Some(Expr::LiteralBool(value)),
            Self::Char(value) => Some(Expr::LiteralChar(value)),
            Self::Str(value) => Some(Expr::LiteralString(value)),
            Self::Void => Some(Expr::LiteralVoid),
            Self::Undefined => Some(Expr::LiteralUndefined),
            Self::Array(values) => Some(Expr::ArrayLiteral(
                values
                    .borrow()
                    .iter()
                    .map(Self::to_const_expr)
                    .collect::<Option<Vec<_>>>()?,
            )),
            Self::TokenStream(stream) => Some(Expr::TokenStream(stream)),
            _ => None,
        }
    }

    pub fn from_const_expr(expr: &crate::frontend::parser::ast::Expr) -> Option<Self> {
        use crate::frontend::parser::ast::Expr;
        match expr {
            Expr::LiteralInt(value) => Some(Self::Int(*value)),
            Expr::LiteralUInt(value) => Some(Self::UInt(*value)),
            Expr::LiteralFloat(value) => Some(Self::Float(*value)),
            Expr::LiteralBool(value) => Some(Self::Bool(*value)),
            Expr::LiteralChar(value) => Some(Self::Char(*value)),
            Expr::LiteralUChar(value) => char::from_u32(*value).map(Self::Char),
            Expr::LiteralString(value) | Expr::LiteralUString(value) => {
                Some(Self::Str(value.clone()))
            }
            Expr::LiteralVoid => Some(Self::Void),
            Expr::LiteralUndefined => Some(Self::Undefined),
            Expr::ArrayLiteral(values) => Some(Self::Array(Rc::new(RefCell::new(
                values
                    .iter()
                    .map(Self::from_const_expr)
                    .collect::<Option<Vec<_>>>()?,
            )))),
            Expr::TokenStream(stream) => Some(Self::TokenStream(stream.clone())),
            _ => None,
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self.deref(), other.deref()) {
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::UInt(a), Self::UInt(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Char(a), Self::Char(b)) => a == b,
            (Self::Str(a), Self::Str(b)) => a == b,
            (Self::Void, Self::Void) | (Self::Undefined, Self::Undefined) => true,
            (Self::Array(a), Self::Array(b)) => *a.borrow() == *b.borrow(),
            (Self::Tuple(a), Self::Tuple(b)) => a == b,
            (
                Self::Enum {
                    enum_name: ae,
                    variant: av,
                    payload: ap,
                },
                Self::Enum {
                    enum_name: be,
                    variant: bv,
                    payload: bp,
                },
            ) => ae == be && av == bv && ap == bp,
            (Self::Type(a), Self::Type(b)) => a == b,
            _ => false,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.as_string())
    }
}
