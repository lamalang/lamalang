use crate::frontend::lexer::token::{Span, context_marks, expansion_info};
use crate::middle_end::interpreter::value::Value;
use std::fmt;

#[derive(Debug, Clone)]
pub struct InterpreterError {
    pub message: String,
    pub span: Option<Span>,
    pub kind: InterpreterErrorKind,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpreterErrorKind {
    Runtime,
    UnsupportedFeature,
}

impl InterpreterError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            span: None,
            kind: InterpreterErrorKind::Runtime,
            exit_code: None,
        }
    }

    pub fn at(message: impl Into<String>, span: Span) -> Self {
        Self {
            message: message.into(),
            span: Some(span),
            kind: InterpreterErrorKind::Runtime,
            exit_code: None,
        }
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            span: None,
            kind: InterpreterErrorKind::UnsupportedFeature,
            exit_code: None,
        }
    }

    /// Runtime panic: `message` is already formatted with the source location.
    pub fn panic(message: impl Into<String>, code: i32) -> Self {
        Self {
            message: message.into(),
            span: None,
            kind: InterpreterErrorKind::Runtime,
            exit_code: Some(code),
        }
    }

    /// `@sys::exit(code)` request; the caller exits with `code` after drops.
    pub fn exit(code: i32) -> Self {
        Self {
            message: String::new(),
            span: None,
            kind: InterpreterErrorKind::Runtime,
            exit_code: Some(code),
        }
    }

    pub fn is_unsupported(&self) -> bool {
        self.kind == InterpreterErrorKind::UnsupportedFeature
    }

    pub fn with_expansion(mut self) -> Self {
        if let Some(span) = self.span {
            for mark in context_marks(span.ctxt).into_iter().rev() {
                if let Some(info) = expansion_info(mark)
                    && info.call_site != Span::DUMMY
                    && info.def_site != Span::DUMMY
                {
                    self.message = format!(
                        "{} at {:?} (expanded from macro defined at {:?})",
                        self.message, info.call_site, info.def_site
                    );
                    break;
                }
            }
        }
        self
    }
}

impl fmt::Display for InterpreterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for InterpreterError {}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlFlow {
    Normal(Value),
    Break,
    Continue,
    Return(Value),
    Throw(Value),
}
