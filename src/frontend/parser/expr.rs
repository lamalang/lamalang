use crate::frontend::lexer::token::TokenKind;
use crate::frontend::parser::ast::*;
use crate::frontend::parser::parser::Parser;

impl Parser {
    pub(crate) fn parse_generic_list(
        &mut self,
        generics: &mut Vec<BaseType>,
    ) -> Result<(), String> {
        if self.peek().kind != TokenKind::Greater {
            generics.push(self.parse_type()?);

            while self.peek().kind == TokenKind::Comma {
                self.advance();
                generics.push(self.parse_type()?);
            }
        }
        Ok(())
    }
    pub(crate) fn parse_return_type(&mut self) -> Result<BaseType, String> {
        if matches!(self.peek().kind, TokenKind::Identifier(_))
            && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::LParen)
        {
            let expr = self.parse_expression()?;
            Ok(BaseType::TypeExpr(Box::new(expr)))
        } else {
            self.parse_type()
        }
    }

    pub(crate) fn parse_type(&mut self) -> Result<BaseType, String> {
        if self.peek().kind == TokenKind::Ampersand {
            self.advance();
            let inner = self.parse_type()?;
            return Ok(BaseType::Address(Box::new(inner)));
        }

        let mut base_type = self.parse_base_type()?;

        while self.peek().kind == TokenKind::Multiply
            || self.peek().kind == TokenKind::Ampersand
            || self.peek().kind == TokenKind::LBracket
        {
            if self.peek().kind == TokenKind::Multiply {
                self.advance();
                base_type = BaseType::RawPointer(Box::new(base_type));
            } else if self.peek().kind == TokenKind::Ampersand {
                self.advance();
                base_type = BaseType::Address(Box::new(base_type));
            } else if self.peek().kind == TokenKind::LBracket {
                if let Some(after_tok) = self.token_after_bracket()
                    && matches!(after_tok.kind, TokenKind::Identifier(_)) {
                        return Err(format!(
                            "Syntax Error: Invalid array declaration syntax at line {}. In Lama, declare arrays using 'Type name[]' or 'array<Type> name', not 'Type[] name'.",
                            after_tok.line
                        ));
                    }
                if !self.is_array_type_bracket() {
                    break;
                }
                self.advance();
                let mut len = None;
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                }
                if self.peek().kind != TokenKind::RBracket {
                    len = Some(self.parse_expression()?);
                }
                self.consume(TokenKind::RBracket, "Expected ']' after array type")?;
                base_type = BaseType::Array {
                    base_type: Box::new(base_type),
                    size: Box::new(len),
                };
            }
        }

        Ok(base_type)
    }

    fn token_after_bracket(&self) -> Option<&crate::frontend::lexer::token::Token> {
        let mut offset = 1;
        let mut depth = 1;
        while let Some(tok) = self.tokens.get(self.current + offset) {
            match &tok.kind {
                TokenKind::LBracket => depth += 1,
                TokenKind::RBracket => {
                    depth -= 1;
                    if depth == 0 {
                        return self.tokens.get(self.current + offset + 1);
                    }
                }
                _ => {}
            }
            offset += 1;
        }
        None
    }

    fn is_array_type_bracket(&self) -> bool {
        let mut offset = 1;
        let mut depth = 1;
        let mut has_comma = false;
        while let Some(tok) = self.tokens.get(self.current + offset) {
            match &tok.kind {
                TokenKind::LBracket => {
                    depth += 1;
                }
                TokenKind::RBracket => {
                    depth -= 1;
                    if depth == 0 {
                        offset += 1;
                        break;
                    }
                }
                TokenKind::Comma if depth == 1 => {
                    has_comma = true;
                }
                TokenKind::SemiColon | TokenKind::Assign | TokenKind::Arrow if depth == 0 => {
                    break;
                }
                _ => {}
            }
            offset += 1;
        }
        if has_comma {
            return false;
        }
        if let Some(after_tok) = self.tokens.get(self.current + offset)
            && (after_tok.kind == TokenKind::Assign || after_tok.kind == TokenKind::Arrow) {
                return false;
            }
        true
    }

    pub(crate) fn parse_base_type(&mut self) -> Result<BaseType, String> {
        let kind = self.peek().kind.clone();

        match kind {
            // Tuple type: `(label: T, U, ...)` with optional field labels.
            TokenKind::LParen => {
                self.advance(); // consume '('
                let mut fields: Vec<(Option<String>, BaseType)> = Vec::new();
                if self.peek().kind != TokenKind::RParen {
                    loop {
                        // Optional label: `ident ':'` (single colon, not `::`).
                        let label = if matches!(self.peek().kind, TokenKind::Identifier(_))
                            && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::Colon)
                        {
                            let name = self.get_identifier("Expected tuple field label")?;
                            self.advance(); // consume ':'
                            Some(name)
                        } else {
                            None
                        };
                        let ty = self.parse_type()?;
                        fields.push((label, ty));
                        if self.peek().kind == TokenKind::Comma {
                            self.advance();
                            if self.peek().kind == TokenKind::RParen {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                }
                self.consume(TokenKind::RParen, "Expected ')' after tuple type")?;
                if fields.len() == 1 && fields[0].0.is_none() {
                    Ok(fields.into_iter().next().unwrap().1)
                } else {
                    Ok(BaseType::Tuple(fields))
                }
            }
            // Primitives
            TokenKind::TypeInt(default_size) => {
                self.advance(); // consume 'int' / 'int32'
                if self.peek().kind == TokenKind::Less {
                    self.advance();
                    let size = match self.peek().kind {
                        TokenKind::Int(s) => {
                            self.advance();
                            s
                        }
                        TokenKind::UInt(s) => {
                            self.advance();
                            s as i128
                        }
                        _ => {
                            return Err("Syntax Error: Expected integer size for type int<size>"
                                .to_string());
                        }
                    };
                    self.consume(TokenKind::Greater, "Expected '>' after type size")?;
                    match size {
                        8 => Ok(BaseType::Int(Size::S8)),
                        16 => Ok(BaseType::Int(Size::S16)),
                        32 => Ok(BaseType::Int(Size::S32)),
                        64 => Ok(BaseType::Int(Size::S64)),
                        128 => Ok(BaseType::Int(Size::S128)),
                        _ => Err(format!(
                            "Syntax Error: Invalid size {} for int. Allowed: 8, 16, 32, 64, 128",
                            size
                        )),
                    }
                } else {
                    match default_size {
                        8 => Ok(BaseType::Int(Size::S8)),
                        16 => Ok(BaseType::Int(Size::S16)),
                        32 => Ok(BaseType::Int(Size::S32)),
                        64 => Ok(BaseType::Int(Size::S64)),
                        128 => Ok(BaseType::Int(Size::S128)),
                        _ => Ok(BaseType::Int(Size::S32)),
                    }
                }
            }
            TokenKind::TypeUInt(default_size) => {
                self.advance(); // consume 'uint' / 'uint32' / 'byte'
                if self.peek().kind == TokenKind::Less {
                    self.advance();
                    let size = match self.peek().kind {
                        TokenKind::Int(s) => {
                            self.advance();
                            s
                        }
                        TokenKind::UInt(s) => {
                            self.advance();
                            s as i128
                        }
                        _ => {
                            return Err("Syntax Error: Expected integer size for type uint<size>"
                                .to_string());
                        }
                    };
                    self.consume(TokenKind::Greater, "Expected '>' after type size")?;
                    match size {
                        8 => Ok(BaseType::UInt(Size::S8)),
                        16 => Ok(BaseType::UInt(Size::S16)),
                        32 => Ok(BaseType::UInt(Size::S32)),
                        64 => Ok(BaseType::UInt(Size::S64)),
                        128 => Ok(BaseType::UInt(Size::S128)),
                        _ => Err(format!(
                            "Syntax Error: Invalid size {} for uint. Allowed: 8, 16, 32, 64, 128",
                            size
                        )),
                    }
                } else {
                    match default_size {
                        8 => Ok(BaseType::UInt(Size::S8)),
                        16 => Ok(BaseType::UInt(Size::S16)),
                        32 => Ok(BaseType::UInt(Size::S32)),
                        64 => Ok(BaseType::UInt(Size::S64)),
                        128 => Ok(BaseType::UInt(Size::S128)),
                        _ => Ok(BaseType::UInt(Size::S32)),
                    }
                }
            }
            TokenKind::TypeUSize => {
                self.advance();
                Ok(BaseType::USize)
            }
            TokenKind::TypeISize => {
                self.advance();
                Ok(BaseType::ISize)
            }
            TokenKind::TypeFloat(default_size) => {
                self.advance(); // consume 'float' / 'float32'
                if self.peek().kind == TokenKind::Less {
                    self.advance();
                    let size = match self.peek().kind {
                        TokenKind::Int(s) => {
                            self.advance();
                            s
                        }
                        TokenKind::UInt(s) => {
                            self.advance();
                            s as i128
                        }
                        _ => {
                            return Err(
                                "Syntax Error: Expected size for type float<size>".to_string()
                            );
                        }
                    };
                    self.consume(TokenKind::Greater, "Expected '>' after type size")?;
                    match size {
                        32 => Ok(BaseType::Float(Size::S32)),
                        64 => Ok(BaseType::Float(Size::S64)),
                        128 => Ok(BaseType::Float(Size::S128)),
                        _ => Err(format!(
                            "Syntax Error: Invalid size {} for float. Allowed: 32, 64, 128",
                            size
                        )),
                    }
                } else {
                    match default_size {
                        32 => Ok(BaseType::Float(Size::S32)),
                        64 => Ok(BaseType::Float(Size::S64)),
                        128 => Ok(BaseType::Float(Size::S128)),
                        _ => Ok(BaseType::Float(Size::S32)),
                    }
                }
            }
            TokenKind::Ampersand => {
                self.advance();
                let inner = self.parse_type()?;
                Ok(BaseType::Address(Box::new(inner)))
            }
            TokenKind::Multiply => {
                self.advance();
                let inner = self.parse_type()?;
                Ok(BaseType::RawPointer(Box::new(inner)))
            }
            TokenKind::TypeBool => {
                self.advance();
                Ok(BaseType::Bool)
            }
            TokenKind::TypeChar => {
                self.advance();
                Ok(BaseType::Char)
            }
            TokenKind::TypeUChar => {
                self.advance();
                Ok(BaseType::UChar)
            }
            TokenKind::TypeStr => {
                self.advance();
                Ok(BaseType::Str)
            }
            TokenKind::TypeUStr => {
                self.advance();
                Ok(BaseType::UStr)
            }
            TokenKind::TypeVoid => {
                self.advance();
                Ok(BaseType::Void)
            }
            TokenKind::TypeType => {
                self.advance();
                Ok(BaseType::Type(Box::new(BaseType::Unknown)))
            }
            TokenKind::TypeUnknown => {
                self.advance();
                Ok(BaseType::Unknown)
            }
            TokenKind::TypeAuto => {
                self.advance();
                Ok(BaseType::Auto)
            }
            TokenKind::TypeNumber => {
                self.advance();
                if self.peek().kind == TokenKind::DoubleColon {
                    self.advance(); // '::'
                    let inner = self.parse_type()?;
                    Ok(inner)
                } else {
                    Ok(BaseType::Number)
                }
            }
            TokenKind::TypeObject => {
                self.advance();
                if self.peek().kind == TokenKind::DoubleColon {
                    self.advance(); // '::'
                    let inner = self.parse_type()?;
                    Ok(inner)
                } else {
                    Ok(BaseType::Object)
                }
            }
            TokenKind::TypeFn | TokenKind::Fn | TokenKind::TypeLambda | TokenKind::TypeFunction => {
                let kind_str = match &self.peek().kind {
                    TokenKind::TypeLambda => "lambda",
                    TokenKind::TypeFunction => "function",
                    _ => "fn",
                };
                self.advance();

                let mut name = None;
                if self.peek().kind == TokenKind::DoubleColon {
                    self.advance(); // '::'
                    if let TokenKind::Identifier(id) = &self.peek().kind {
                        name = Some(id.clone());
                        self.advance();
                    } else if matches!(
                        self.peek().kind,
                        TokenKind::Fn | TokenKind::TypeFn | TokenKind::TypeLambda
                    ) {
                        let sub_kind = match self.peek().kind {
                            TokenKind::TypeLambda => "lambda",
                            _ => "fn",
                        };
                        self.advance();
                        name = Some(sub_kind.to_string());
                    }
                }

                let mut params = Vec::new();
                let mut return_type = Box::new(BaseType::Unknown);

                let has_less = if self.peek().kind == TokenKind::Less {
                    self.advance(); // consume '<'
                    true
                } else {
                    false
                };

                if !has_less && self.peek().kind != TokenKind::LParen {
                    // `function` remains the bare meta-type for an unknown
                    // callable descriptor; `lambda` and `fn` type annotations
                    // require an explicit parameter list.
                    if kind_str == "function" {
                        return Ok(BaseType::Function {
                            name,
                            params,
                            return_type,
                        });
                    }
                    let example = if kind_str == "lambda" {
                        "`lambda<(int32)>` or `lambda(int32)`".to_string()
                    } else {
                        "`fn(int32)`".to_string()
                    };
                    return Err(format!(
                        "Bare `{kind_str}` type is not allowed: specify the parameter list, e.g. {example} (the `-> ReturnType` part is optional)"
                    ));
                }

                if has_less || self.peek().kind == TokenKind::LParen {
                    if self.peek().kind == TokenKind::LParen {
                        self.advance(); // consume '('
                        while !self.is_at_end() && self.peek().kind != TokenKind::RParen {
                            if self.peek().kind == TokenKind::DotDotDot {
                                return Err(format!(
                                    "Variadic parameter marker '...' is not supported inside `{kind_str}` type annotations; list the fixed parameter types inside `{kind_str}(...)`"
                                ));
                            }
                            if self.peek().kind == TokenKind::TypeVoid {
                                self.advance();
                            } else {
                                params.push(self.parse_type()?);
                            }
                            if self.peek().kind == TokenKind::Comma {
                                self.advance();
                            } else if self.peek().kind != TokenKind::RParen {
                                return Err(format!(
                                    "Expected ',' or ')' in {} parameter types",
                                    kind_str
                                ));
                            }
                        }
                        self.consume(
                            TokenKind::RParen,
                            &format!("Expected ')' after {} parameter types", kind_str),
                        )?;
                        if self.peek().kind == TokenKind::Arrow
                            || (has_less && self.peek().kind == TokenKind::Comma)
                        {
                            self.advance(); // consume ',' or '->'
                            if !has_less || self.peek().kind != TokenKind::Greater {
                                return_type = Box::new(self.parse_type()?);
                            }
                        }
                    } else if self.peek().kind != TokenKind::Greater {
                        return_type = Box::new(self.parse_type()?);
                    }

                    if has_less {
                        self.consume(
                            TokenKind::Greater,
                            &format!("Expected '>' after {} type", kind_str),
                        )?;
                    }
                }

                match kind_str {
                    "lambda" => Ok(BaseType::Lambda {
                        name,
                        params,
                        return_type,
                    }),
                    "function" => Ok(BaseType::Function {
                        name,
                        params,
                        return_type,
                    }),
                    _ => Ok(BaseType::Fn {
                        name,
                        params,
                        return_type,
                        mode: ExecutionMode::Runtime,
                    }),
                }
            }
            TokenKind::TypeBlock => {
                self.advance();
                let mut name = String::new();
                if self.peek().kind == TokenKind::DoubleColon {
                    self.advance(); // '::'
                    if let TokenKind::Identifier(id) = &self.peek().kind {
                        name = id.clone();
                        self.advance();
                    }
                }
                if self.peek().kind == TokenKind::Less {
                    self.advance(); // '<'
                    let _ = self.parse_type()?;
                    self.consume(TokenKind::Greater, "Expected '>' after block type")?;
                }
                Ok(BaseType::Block {
                    name,
                    fields: Box::new(std::collections::HashMap::new()),
                    methods: Box::new(std::collections::HashMap::new()),
                })
            }
            TokenKind::TypeStruct | TokenKind::TypeBluePrint | TokenKind::TypeEnum => {
                let token_kind = self.peek().kind.clone();
                self.advance();
                let mut obj_name = String::new();
                if self.peek().kind == TokenKind::DoubleColon {
                    self.advance(); // '::'
                    if let TokenKind::Identifier(id) = &self.peek().kind {
                        obj_name = id.clone();
                        self.advance();
                    }
                }
                let mut generics = Vec::new();
                if self.peek().kind == TokenKind::Less {
                    self.advance(); // '<'
                    self.parse_generic_list(&mut generics)?;
                    self.consume(
                        TokenKind::Greater,
                        "Expected '>' after generic type parameter",
                    )?;
                }
                match token_kind {
                    TokenKind::TypeStruct => Ok(BaseType::Struct {
                        name: obj_name,
                        fields: Box::new(std::collections::HashMap::new()),
                        methods: Box::new(std::collections::HashMap::new()),
                        generics,
                    }),
                    TokenKind::TypeBluePrint => Ok(BaseType::Blueprint {
                        name: obj_name,
                        fields: Box::new(std::collections::HashMap::new()),
                        methods: Box::new(std::collections::HashMap::new()),
                        generics,
                    }),
                    _ => Ok(BaseType::Enum {
                        name: obj_name,
                        underlying_type: None,
                        variants: Vec::new(),
                        methods: Box::new(std::collections::HashMap::new()),
                        generics,
                    }),
                }
            }
            TokenKind::Identifier(mut n) => {
                self.advance();
                if n != "num" {
                    while self.peek().kind == TokenKind::DoubleColon
                        && matches!(
                            self.peek_ahead(1).map(|t| &t.kind),
                            Some(TokenKind::Identifier(_))
                        )
                    {
                        self.advance(); // '::'
                        if let TokenKind::Identifier(seg) = &self.peek().kind {
                            n = format!("{}::{}", n, seg);
                            self.advance();
                        }
                    }
                }
                if self.current_generics.contains(&n) {
                    return Ok(BaseType::GenericParam(n));
                }
                if n == "ident" {
                    return Ok(BaseType::Identifier);
                }
                if n == "expr" {
                    return Ok(BaseType::Expr);
                }
                if n == "num" {
                    if self.peek().kind == TokenKind::DoubleColon {
                        self.advance(); // '::'
                        let inner = self.parse_type()?;
                        return Ok(inner);
                    } else {
                        return Ok(BaseType::Number);
                    }
                }
                let mut generics = Vec::new();
                if self.peek().kind == TokenKind::Less {
                    self.advance(); // '<'
                    self.parse_generic_list(&mut generics)?;
                    self.consume(
                        TokenKind::Greater,
                        "Expected '>' after generic type parameter",
                    )?;
                }

                if let Some(aliased) = self.type_aliases.get(&n).cloned() {
                    return Ok(aliased);
                }

                if n == "array" {
                    let elem = if generics.is_empty() {
                        BaseType::Unknown
                    } else {
                        generics.into_iter().next().unwrap()
                    };
                    return Ok(BaseType::Array {
                        base_type: Box::new(elem),
                        size: Box::new(None),
                    });
                }

                if let Some(meta) = self.metadata.get(&n).cloned() {
                    let fields = Box::new(meta.fields.clone());
                    let methods = Box::new(meta.methods.clone());

                    if meta.ty.as_str().starts_with("enum") {
                        let underlying_type = if let BaseType::Enum {
                            ref underlying_type,
                            ..
                        } = meta.ty
                        {
                            underlying_type.clone()
                        } else {
                            None
                        };
                        Ok(BaseType::Enum {
                            name: n.clone(),
                            underlying_type,
                            variants: meta.variants.unwrap_or(Vec::new()),
                            methods,
                            generics,
                        })
                    } else if meta.ty.as_str().starts_with("struct") {
                        Ok(BaseType::Struct {
                            name: n.clone(),
                            fields,
                            methods,
                            generics,
                        })
                    } else {
                        Ok(BaseType::Blueprint {
                            name: n.clone(),
                            fields,
                            methods,
                            generics,
                        })
                    }
                } else {
                    Ok(BaseType::Blueprint {
                        name: n.clone(),
                        fields: Box::new(std::collections::HashMap::new()),
                        methods: Box::new(std::collections::HashMap::new()),
                        generics,
                    })
                }
            }
            TokenKind::LabelName(ref lbl) if lbl == "@compile" => {
                let expr = self.parse_expression()?;
                Ok(BaseType::TypeExpr(Box::new(expr)))
            }
            _ => Err(format!(
                "Syntax Error: Expected a type, found '{}'. at line {}, column {}",
                self.peek().kind.as_str(),
                self.peek().line,
                self.peek().column
            )),
        }
    }

    pub(crate) fn parse_expression(&mut self) -> Result<Expr, String> {
        self.parse_expr(0)
    }

    pub(crate) fn parse_expr(&mut self, min_bp: u8) -> Result<Expr, String> {
        let lhs = self.parse_prefix()?;
        self.parse_expr_with_lhs(lhs, min_bp)
    }

    pub(crate) fn parse_expr_with_lhs(
        &mut self,
        mut lhs: Expr,
        min_bp: u8,
    ) -> Result<Expr, String> {
        // --- Infix / Postfix
        loop {
            if let Some(postfix_bp) = self.postfix_binding_power() {
                if postfix_bp < min_bp {
                    break;
                }
                let before = self.current;
                lhs = self.parse_postfix(lhs)?;
                if self.current == before {
                    // Postfix handler declined to consume (e.g. a `{` that
                    // belongs to a control-flow body, not a struct literal or
                    // macro call). Stop to avoid an infinite loop.
                    break;
                }

                continue;
            }

            if self.peek().kind == TokenKind::As {
                let as_bp = 14;
                if as_bp < min_bp {
                    break;
                }
                self.advance(); // consume 'as'
                let target_type = self.parse_type()?;
                lhs = Expr::Cast {
                    expr: Box::new(lhs),
                    target_type,
                };
                continue;
            }

            if self.peek().kind == TokenKind::Question && self.is_ternary_ahead() {
                let ternary_bp = 1;
                if ternary_bp < min_bp {
                    break;
                }
                self.advance(); // consume '?'
                let then_branch = self.parse_expr(0)?;
                self.consume(
                    TokenKind::Colon,
                    "Expected ':' in ternary conditional operator '?:'",
                )?;
                let else_branch = self.parse_expr(ternary_bp)?;
                lhs = Expr::IfExpr {
                    condition: Box::new(lhs),
                    then_branch: Box::new(then_branch),
                    else_branch: Box::new(else_branch),
                };
                continue;
            }

            if let Some(macro_expr) = self.try_match_infix_macro(lhs.clone(), min_bp)? {
                lhs = macro_expr;
                continue;
            }

            if let Some((left_bp, right_bp)) = self.infix_binding_power() {
                if left_bp < min_bp {
                    break;
                }
                let op_str = self.current_op_str();
                self.advance();
                let rhs = self.parse_expr(right_bp)?;

                lhs = Expr::BinaryOp {
                    left: Box::new(lhs),
                    operator: op_str,
                    right: Box::new(rhs),
                };
                continue;
            }

            if let Expr::LiteralString(ref mut s1) = lhs
                && let TokenKind::String(ref s2) = self.peek().kind {
                    s1.push_str(s2);
                    self.advance();
                    continue;
                }

            if let Expr::LiteralUString(ref mut s1) = lhs
                && let TokenKind::UString(ref s2) = self.peek().kind {
                    s1.push_str(s2);
                    self.advance();
                    continue;
                }

            break;
        }

        Ok(lhs)
    }

    pub(crate) fn parse_prefix(&mut self) -> Result<Expr, String> {
        if let Some(prefix_macro) = self.try_match_prefix_macro()? {
            return Ok(prefix_macro);
        }
        if matches!(self.peek().kind, TokenKind::Unknown { .. })
            && let Some(macro_call) = self.try_match_macro_call()?
        {
            return Ok(macro_call);
        }
        match &self.peek().kind.clone() {
            // --- Literals ---
            TokenKind::Super => {
                self.advance();
                Ok(Expr::Super)
            }
            TokenKind::This => {
                let tok = self.peek().clone();
                self.advance();
                if self.member_scope_depth == 0 {
                    return Err(format!(
                        "`this` can only be used inside an `impl` or `handle` block (at line {}, column {})",
                        tok.line, tok.column
                    ));
                }
                Ok(Expr::This)
            }
            TokenKind::Global => {
                self.advance();
                Ok(Expr::Global)
            }
            TokenKind::Int(v) => {
                let val = *v;
                self.advance();

                Ok(Expr::LiteralInt(val))
            }
            TokenKind::UInt(v) => {
                let val = *v;
                self.advance();

                Ok(Expr::LiteralUInt(val))
            }
            TokenKind::Float(v) => {
                let val = *v;
                self.advance();

                Ok(Expr::LiteralFloat(val))
            }
            TokenKind::String(s) => {
                let val = s.clone();
                let tok = self.peek().clone();
                self.advance();
                self.parse_interpolated_string(
                    &val,
                    tok.line,
                    tok.column.saturating_add(1),
                    tok.span.file,
                    tok.span.lo.saturating_add(1),
                )
            }
            TokenKind::TemplateText(t) => {
                let val = t.clone();
                let tok = self.peek().clone();
                self.advance();
                self.parse_interpolated_string(&val, tok.line, tok.column, tok.span.file, tok.span.lo)
            }
            TokenKind::TokenStream(stream) => {
                let stream = stream.clone();
                self.advance();
                Ok(Expr::TokenStream(stream))
            }
            TokenKind::UString(s) => {
                let val = s.clone();
                self.advance();

                Ok(Expr::LiteralUString(val.to_string()))
            }
            TokenKind::Char(c) => {
                let val = *c;
                self.advance();

                Ok(Expr::LiteralChar(val))
            }
            TokenKind::UChar(c) => {
                let val = *c;
                self.advance();

                Ok(Expr::LiteralUChar(val))
            }
            TokenKind::DoubleLBrace => self.parse_inplace_block(),
            TokenKind::Bool(b) => {
                let val = *b;
                self.advance();

                Ok(Expr::LiteralBool(val))
            }
            TokenKind::TypeVoid => {
                self.advance();
                Ok(Expr::LiteralVoid)
            }
            TokenKind::Undefined => {
                self.advance();
                Ok(Expr::LiteralUndefined)
            }
            TokenKind::TypeInt(_)
            | TokenKind::TypeUInt(_)
            | TokenKind::TypeUSize
            | TokenKind::TypeISize
            | TokenKind::TypeFloat(_)
            | TokenKind::TypeChar
            | TokenKind::TypeUChar
            | TokenKind::TypeStr
            | TokenKind::TypeUStr
            | TokenKind::TypeBool
            | TokenKind::TypeType => {
                let t = self.parse_type()?;
                Ok(Expr::Identifier(t.as_str()))
            }

            TokenKind::Fn => {
                self.advance(); // consume 'fn'
                // Optional name or '_' (e.g. fn _(...) or fn(...))
                if let TokenKind::Identifier(ref name) = self.peek().kind {
                    if name == "_"
                        || self
                            .peek_ahead(1)
                            .map(|t| t.kind == TokenKind::LParen)
                            .unwrap_or(false)
                    {
                        self.advance();
                    }
                } else if self.peek().kind == TokenKind::Underscore {
                    self.advance();
                }

                self.consume(TokenKind::LParen, "Expected '(' for lambda parameter list")?;
                let mut params = Vec::new();
                if self.peek().kind != TokenKind::RParen {
                    loop {
                        let p_list = self.parse_params_entry()?;
                        params.extend(p_list);
                        if self.peek().kind == TokenKind::Comma {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                }
                self.consume(
                    TokenKind::RParen,
                    "Expected ')' after lambda parameter list",
                )?;

                let mut return_type = None;
                if self.peek().kind == TokenKind::Arrow {
                    self.advance();
                    return_type = Some(self.parse_type()?);
                }

                self.consume(TokenKind::LBrace, "Expected '{' to open lambda body")?;
                let mut body = Vec::new();
                while !self.is_at_end() && self.peek().kind != TokenKind::RBrace {
                    if let Some(stmt) = self.parse_statement(ScopeType::Fn)? {
                        body.push(stmt);
                    }
                }
                self.consume(TokenKind::RBrace, "Expected '}' to close lambda body")?;

                Ok(Expr::Lambda {
                    params,
                    return_type,
                    body,
                })
            }

            TokenKind::If => {
                self.advance(); // consume 'if'
                let condition = if self.peek().kind == TokenKind::LParen {
                    self.advance();
                    let c = self.parse_expression()?;
                    self.consume(
                        TokenKind::RParen,
                        "Expected ')' after condition in if expression",
                    )?;
                    c
                } else {
                    self.parse_expression()?
                };

                let then_branch = if self.peek().kind == TokenKind::LBrace {
                    self.parse_expression_block()?
                } else {
                    self.parse_expression()?
                };

                self.consume(
                    TokenKind::Else,
                    "Syntax Error: 'else' is mandatory in if expression",
                )?;

                let else_branch = if self.peek().kind == TokenKind::LBrace {
                    self.parse_expression_block()?
                } else {
                    self.parse_expression()?
                };

                Ok(Expr::IfExpr {
                    condition: Box::new(condition),
                    then_branch: Box::new(then_branch),
                    else_branch: Box::new(else_branch),
                })
            }

            // --- Identifier ---
            TokenKind::Identifier(name) => {
                if self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::Less)
                    && !self.is_generic_call_ahead()
                    && self.is_generic_type_ahead()
                {
                    let t = self.parse_type()?;
                    Ok(Expr::Identifier(t.as_str()))
                } else {
                    let val: String = name.clone();
                    self.advance();
                    Ok(Expr::Identifier(val.to_string()))
                }
            }
            TokenKind::LabelName(name) => {
                let val = name.clone();
                let is_namespace = self
                    .peek_ahead(1)
                    .is_some_and(|token| token.kind == TokenKind::DoubleColon);
                self.advance();
                if is_namespace {
                    Ok(Expr::Identifier(val))
                } else {
                    Ok(Expr::Label(val))
                }
            }
            // Prefix unary operators bind looser than postfix (20/21) and
            // tighter than `as` casts (14) and all binary operators (max 12).
            // Nested prefixes remain right-associative via `parse_prefix()`.
            // --- Unary: !expr ---
            TokenKind::Not => {
                self.advance();
                let operand = self.parse_expr(16)?;
                Ok(Expr::UnaryOp {
                    operator: "!".to_string(),
                    operand: Box::new(operand),
                })
            }

            // --- Unary: -expr ---
            TokenKind::Minus => {
                self.advance();
                let operand = self.parse_expr(16)?;
                Ok(Expr::UnaryOp {
                    operator: "-".to_string(),
                    operand: Box::new(operand),
                })
            }

            // --- Prefix: ++expr ---
            TokenKind::PlusPlus => {
                self.advance();
                let operand = self.parse_expr(16)?;
                Ok(Expr::PrefixUpdate {
                    right: Box::new(operand),
                    operator: "++".to_string(),
                })
            }
            // --- Prefix: --expr ---
            TokenKind::MinusMinus => {
                self.advance();
                let operand = self.parse_expr(16)?;
                Ok(Expr::PrefixUpdate {
                    right: Box::new(operand),
                    operator: "--".to_string(),
                })
            }
            // --- Unary: &expr ---
            TokenKind::Ampersand => {
                self.advance();
                let operand = self.parse_expr(16)?;
                Ok(Expr::UnaryOp {
                    operator: "&".to_string(),
                    operand: Box::new(operand),
                })
            }
            TokenKind::Multiply => {
                self.advance();
                let operand = self.parse_expr(16)?;
                Ok(Expr::UnaryOp {
                    operator: "*".to_string(),
                    operand: Box::new(operand),
                })
            }
            TokenKind::DotDotDot => {
                let spread_token = self.advance().clone();
                let operand = self.parse_expr(16)?;
                Ok(Expr::Spread {
                    operand: Box::new(operand),
                    line: spread_token.line,
                    column: spread_token.column,
                })
            }

            // --- Arrays: [1, 2, 3] ---
            TokenKind::LBracket => {
                self.advance();
                let mut elements = Vec::new();
                if self.peek().kind != TokenKind::RBracket {
                    elements.push(self.parse_expr(0)?);

                    while self.peek().kind == TokenKind::Comma {
                        self.advance();
                        elements.push(self.parse_expr(0)?);
                    }
                }
                self.consume(TokenKind::RBracket, "Expected ']' to close array literal")?;

                Ok(Expr::ArrayLiteral(elements))
            }

            // --- new T(...) or new T[...] ---
            // Handles:
            //   new SomeClass(args)      → Instantiate
            //   new int(32)[1,2,3,4,5]  → ArrayAllocate
            // --- new T(...) or new T[...] ---
            TokenKind::New => {
                let new_token = self.peek().clone();
                self.advance(); // consume 'new'

                let type_node = self.parse_base_type()?;

                // Check for dynamic array allocation with length: new T[](length)
                if self.peek().kind == TokenKind::LBracket
                    && self
                        .peek_ahead(1)
                        .map(|t| t.kind == TokenKind::RBracket)
                        .unwrap_or(false)
                {
                    self.advance(); // consume '['
                    self.advance(); // consume ']'
                    self.consume(
                        TokenKind::LParen,
                        "Expected '(' after '[]' for array length",
                    )?;
                    let len_expr = self.parse_expr(0)?;
                    self.consume(TokenKind::RParen, "Expected ')' after array length")?;
                    return Ok(Expr::New {
                        type_node: BaseType::Array {
                            base_type: Box::new(type_node),
                            size: Box::new(Some(len_expr)),
                        },
                        target: Box::new(Expr::Default(None)),
                    });
                }

                let target = match self.peek().kind {
                    TokenKind::LBracket => {
                        self.advance(); // consume '['
                        let mut elements = Vec::new();
                        if self.peek().kind != TokenKind::RBracket {
                            elements.push(self.parse_expr(0)?);
                            while self.peek().kind == TokenKind::Comma {
                                self.advance(); // consume ','
                                elements.push(self.parse_expr(0)?);
                            }
                        }
                        self.consume(
                            TokenKind::RBracket,
                            "Expected ']' to close array allocation",
                        )?;
                        if elements.len() == 1 {
                            eprintln!(
                                "warning: 'new {}[expr]' with one item is a one-element array literal; use 'new {}[](expr)' for an allocation count (at line {}, column {})",
                                type_node.as_str(),
                                type_node.as_str(),
                                new_token.line,
                                new_token.column
                            );
                        }
                        Expr::ArrayLiteral(elements)
                    }
                    TokenKind::LParen => {
                        self.advance(); // consume '('
                        let mut args = Vec::new();
                        if self.peek().kind != TokenKind::RParen {
                            args.push(self.parse_expr(0)?);
                            while self.peek().kind == TokenKind::Comma {
                                self.advance(); // consume ','
                                args.push(self.parse_expr(0)?);
                            }
                        }
                        self.consume(
                            TokenKind::RParen,
                            "Expected ')' after constructor arguments",
                        )?;

                        Expr::Instantiate {
                            target: Box::new(Expr::Identifier(type_node.as_str())),
                            args,
                        }
                    }
                    _ => Expr::Default(None),
                };
                Ok(Expr::New {
                    type_node,
                    target: Box::new(target),
                })
            }

            // --- Grouped: (expr) or Tuple/Stack: (expr, expr, ...) or Default: () or Lambda: (params) -> { ... } or () -> expr ---
            TokenKind::LParen => {
                if self.is_lambda_ahead() {
                    self.parse_lambda_expr()
                } else {
                    self.advance(); // (
                    if self.peek().kind == TokenKind::RParen {
                        self.advance();
                        // () represents default / unit / void
                        return Ok(Expr::LiteralVoid);
                    }
                    let first = self.parse_expr(0)?;
                    if self.peek().kind == TokenKind::Comma {
                        let mut elements = vec![first];
                        while self.peek().kind == TokenKind::Comma {
                            self.advance(); // consume ','
                            if self.peek().kind == TokenKind::RParen {
                                break;
                            }
                            elements.push(self.parse_expr(0)?);
                        }
                        self.consume(
                            TokenKind::RParen,
                            "Expected ')' to close tuple/stack expression",
                        )?;
                        Ok(Expr::ArrayLiteral(elements))
                    } else {
                        self.consume(
                            TokenKind::RParen,
                            "Expected ')' to close grouped expression",
                        )?;
                        Ok(first)
                    }
                }
            }

            // --- Object Literals: { stmt; stmt; } ---
            TokenKind::LBrace => {
                self.advance(); //{
                let stmts = self.parse_block("object".to_string())?;
                self.consume(TokenKind::RBrace, "Expected '}' after object literal")?;
                Ok(Expr::ObjectLiteral(stmts))
            }

            // --- Pipe Lambdas: |x: int, y: int| x + y ---
            TokenKind::Pipe => {
                self.advance(); // consume opening '|'
                let mut params = Vec::new();
                while !self.is_at_end() && self.peek().kind != TokenKind::Pipe {
                    let is_untyped = if let TokenKind::Identifier(_) = &self.peek().kind {
                        self.peek_ahead(1)
                            .map(|t| t.kind == TokenKind::Comma || t.kind == TokenKind::Pipe)
                            .unwrap_or(false)
                    } else {
                        false
                    };

                    let p = if is_untyped {
                        let name = self.get_identifier("Expected parameter name in lambda")?;
                        Param {
                            name,
                            type_node: BaseType::Unknown,
                            default_value: None,
                            is_variadic: false,
                        }
                    } else {
                        self.parse_single_param()?
                    };

                    params.push(p);
                    if self.peek().kind == TokenKind::Comma {
                        self.advance();
                    } else if self.peek().kind != TokenKind::Pipe {
                        return Err("Expected ',' or '|' in lambda parameters".to_string());
                    }
                }
                self.consume(TokenKind::Pipe, "Expected '|' to close lambda parameters")?;

                let body_expr = self.parse_expression()?;
                Ok(Expr::Lambda {
                    params,
                    return_type: None,
                    body: vec![Stmt::ReturnStmt(Some(body_expr))],
                })
            }
            TokenKind::Underscore => {
                self.advance();
                Ok(Expr::Identifier("_".to_string()))
            }
            TokenKind::Handle => {
                self.advance();
                Ok(Expr::Identifier("handle".to_string()))
            }
            TokenKind::Unknown { text, .. } => Err(format!(
                "Syntax Error: unknown token '{}' outside a balanced #{{...}} TokenStream at line {}, col {}",
                text,
                self.peek().line,
                self.peek().column
            )),
            // --- Keywords used as identifier expressions (e.g. `flag && check`) ---
            // !!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!
            other => Err(format!(
                "Syntax Error: Unexpected token '{:?}' in expression at line {}, col {}",
                other,
                self.peek().line,
                self.peek().column
            )),
        }
    }

    pub(crate) fn is_struct_instantiation_ahead(&self) -> bool {
        if self.peek().kind != TokenKind::LBrace {
            return false;
        }
        if self.current > 0 {
            let prev = &self.tokens[self.current - 1].kind;
            match prev {
                TokenKind::Identifier(name) => {
                    if self.var_metadata.contains_key(name) {
                        return false;
                    }
                }
                TokenKind::Greater => {}
                _ => return false,
            }
        }
        let idx = self.current + 1;
        if idx < self.tokens.len() {
            if self.tokens[idx].kind == TokenKind::RBrace
                || self.tokens[idx].kind == TokenKind::DotDot
                || self.tokens[idx].kind == TokenKind::DotDotDot
            {
                return true;
            }
            if matches!(&self.tokens[idx].kind, TokenKind::Identifier(_))
                && let Some(next_tok) = self.tokens.get(idx + 1)
                && matches!(
                    next_tok.kind,
                    TokenKind::Assign | TokenKind::Colon | TokenKind::Comma | TokenKind::RBrace
                )
            {
                return true;
            }
        }
        false
    }

    /// True when the previous token is an identifier naming a macro that
    /// declares a `block` parameter, so a following `{ ... }` is a macro
    /// block argument rather than a struct instantiation.
    pub(crate) fn is_macro_block_ahead(&self) -> bool {
        if self.peek().kind != TokenKind::LBrace || self.current == 0 {
            return false;
        }
        if let TokenKind::Identifier(name) = &self.tokens[self.current - 1].kind
            && let Some(sig) = self.macro_call_signature(name) {
                return sig.has_block_param;
            }
        false
    }

    pub(crate) fn is_generic_call_ahead(&self) -> bool {
        let mut offset = 1;
        let mut depth = 1;
        while let Some(tok) = self.tokens.get(self.current + offset) {
            match &tok.kind {
                TokenKind::Less => depth += 1,
                TokenKind::Greater => {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(next_tok) = self.tokens.get(self.current + offset + 1) {
                            return matches!(
                                next_tok.kind,
                                TokenKind::LParen | TokenKind::Dot | TokenKind::DoubleColon
                            );
                        }
                        return false;
                    }
                }
                TokenKind::ShiftRight => {
                    if depth >= 2 {
                        depth -= 2;
                    } else {
                        depth -= 1;
                    }
                    if depth == 0 {
                        if let Some(next_tok) = self.tokens.get(self.current + offset + 1) {
                            return matches!(
                                next_tok.kind,
                                TokenKind::LParen | TokenKind::Dot | TokenKind::DoubleColon
                            );
                        }
                        return false;
                    }
                }
                TokenKind::SemiColon
                | TokenKind::LBrace
                | TokenKind::RBrace
                | TokenKind::Assign
                | TokenKind::Arrow => return false,
                _ => {}
            }
            offset += 1;
        }
        false
    }

    pub(crate) fn is_generic_type_ahead(&self) -> bool {
        if self.peek_ahead(1).map(|t| &t.kind) != Some(&TokenKind::Less) {
            return false;
        }
        let mut offset = 2;
        let mut depth = 1;
        while let Some(tok) = self.tokens.get(self.current + offset) {
            match &tok.kind {
                TokenKind::Less => depth += 1,
                TokenKind::Greater => {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(next_tok) = self.tokens.get(self.current + offset + 1) {
                            return matches!(
                                next_tok.kind,
                                TokenKind::RParen
                                    | TokenKind::RBracket
                                    | TokenKind::RBrace
                                    | TokenKind::SemiColon
                                    | TokenKind::Comma
                                    | TokenKind::Eq
                                    | TokenKind::NotEq
                                    | TokenKind::And
                                    | TokenKind::Or
                                    | TokenKind::Colon
                            );
                        }
                        return false;
                    }
                }
                TokenKind::ShiftRight => {
                    if depth >= 2 {
                        depth -= 2;
                    } else {
                        depth -= 1;
                    }
                    if depth == 0 {
                        if let Some(next_tok) = self.tokens.get(self.current + offset + 1) {
                            return matches!(
                                next_tok.kind,
                                TokenKind::RParen
                                    | TokenKind::RBracket
                                    | TokenKind::RBrace
                                    | TokenKind::SemiColon
                                    | TokenKind::Comma
                                    | TokenKind::Eq
                                    | TokenKind::NotEq
                                    | TokenKind::And
                                    | TokenKind::Or
                                    | TokenKind::Colon
                            );
                        }
                        return false;
                    }
                }
                TokenKind::TypeInt(_)
                | TokenKind::TypeUInt(_)
                | TokenKind::TypeFloat(_)
                | TokenKind::TypeChar
                | TokenKind::TypeUChar
                | TokenKind::TypeStr
                | TokenKind::TypeUStr
                | TokenKind::TypeBool
                | TokenKind::TypeVoid
                | TokenKind::TypeUSize
                | TokenKind::TypeISize
                | TokenKind::TypeType
                | TokenKind::Identifier(_)
                | TokenKind::Comma
                | TokenKind::Multiply
                | TokenKind::LBracket
                | TokenKind::RBracket => {}
                _ => return false,
            }
            offset += 1;
        }
        false
    }

    pub(crate) fn is_ternary_ahead(&self) -> bool {
        if self.peek().kind != TokenKind::Question {
            return false;
        }
        let first_after = match self.peek_ahead(1) {
            Some(t) => t,
            None => return false,
        };
        match &first_after.kind {
            TokenKind::Colon
            | TokenKind::SemiColon
            | TokenKind::Comma
            | TokenKind::RParen
            | TokenKind::RBracket
            | TokenKind::RBrace
            | TokenKind::Plus
            | TokenKind::Minus
            | TokenKind::Multiply
            | TokenKind::Divide
            | TokenKind::Mod
            | TokenKind::Eq
            | TokenKind::NotEq
            | TokenKind::Less
            | TokenKind::Greater
            | TokenKind::LessEq
            | TokenKind::GreaterEq
            | TokenKind::And
            | TokenKind::Or => return false,
            _ => {}
        }

        let mut offset = 1;
        let mut depth = 0;
        while let Some(tok) = self.peek_ahead(offset) {
            match &tok.kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    if depth > 0 {
                        depth -= 1;
                    } else {
                        return false;
                    }
                }
                TokenKind::Colon if depth == 0 => return true,
                TokenKind::SemiColon if depth == 0 => return false,
                TokenKind::EOF => return false,
                _ => {}
            }
            offset += 1;
        }
        false
    }

    /// True when an identifier-led macro (pattern starts with `[param : ident]`
    /// followed by a brace group) is registered and the upcoming `{ ... }`
    /// body contains a top-level `:` separator, so it may be a pattern-matched
    /// macro call rather than a struct literal or plain block.
    fn is_ident_led_macro_ahead(&self) -> bool {
        self.is_ident_led_macro_call_ahead()
    }

    pub(crate) fn postfix_binding_power(&self) -> Option<u8> {
        match &self.peek().kind {
            TokenKind::Dot => Some(20),         // property access: obj.field
            TokenKind::DoubleColon => Some(20), // static access: Type::field
            TokenKind::DashDot => Some(20),     // handle access: obj-.handle(...)
            TokenKind::LParen => Some(20),      // function call:   foo(...)
            TokenKind::Less => {
                if self.is_generic_call_ahead() {
                    Some(20) // generic function call or type member access: foo<T>(...) or foo<T>.bar
                } else {
                    None
                }
            }
            TokenKind::LBracket => Some(20), // array indexing: arr[0]
            TokenKind::LBrace => {
                if self.is_struct_instantiation_ahead()
                    || self.is_macro_block_ahead()
                    || self.is_ident_led_macro_ahead()
                {
                    Some(20) // object instantiation, macro block arg, or pattern-matched macro call
                } else {
                    None
                }
            }
            TokenKind::PlusPlus => Some(21),   // postfix ++
            TokenKind::MinusMinus => Some(21), // postfix --
            TokenKind::Question => {
                if !self.is_ternary_ahead() {
                    Some(21) // postfix ?
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub(crate) fn parse_postfix(&mut self, lhs: Expr) -> Result<Expr, String> {
        match &self.peek().kind.clone() {
            // --- Generic Function Call or Type Access: lhs<T1, T2>(...) or lhs<T1, T2>.prop ---
            TokenKind::Less => {
                self.advance(); // consume '<'
                let mut generics = Vec::new();
                self.parse_generic_list(&mut generics)?;
                self.consume(
                    TokenKind::Greater,
                    "Expected '>' after generic type arguments",
                )?;
                if self.peek().kind == TokenKind::LParen {
                    self.advance(); // consume '('
                    let mut args = Vec::new();
                    if self.peek().kind != TokenKind::RParen {
                        args.push(self.parse_expr(0)?);
                        while self.peek().kind == TokenKind::Comma {
                            self.advance();
                            args.push(self.parse_expr(0)?);
                        }
                    }
                    self.consume(
                        TokenKind::RParen,
                        "Expected ')' to close function call argument list",
                    )?;
                    Ok(Expr::Call {
                        callee: Box::new(lhs),
                        generics,
                        args,
                    })
                } else {
                    let gen_str = generics
                        .iter()
                        .map(|g| g.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    match lhs {
                        Expr::Identifier(name) => {
                            Ok(Expr::Identifier(format!("{}<{}>", name, gen_str)))
                        }
                        Expr::NamespaceAccess {
                            namespace,
                            property,
                        } => {
                            if let Expr::Identifier(prop_name) = *property {
                                Ok(Expr::NamespaceAccess {
                                    namespace,
                                    property: Box::new(Expr::Identifier(format!(
                                        "{}<{}>",
                                        prop_name, gen_str
                                    ))),
                                })
                            } else {
                                Err("Syntax Error: Unexpected property expression before generic arguments".to_string())
                            }
                        }
                        _ => Err("Syntax Error: Generic type arguments can only follow an identifier or namespace access".to_string()),
                    }
                }
            }

            // --- Property Access: lhs.identifier ---
            TokenKind::Dot => {
                self.advance();

                let prop = if let TokenKind::Identifier(name) = &self.peek().kind.clone() {
                    let p = name.to_string();
                    self.advance();
                    p
                } else {
                    let kw_name = self.peek().kind.clone().as_str().to_string();
                    self.advance();
                    kw_name
                };
                Ok(Expr::PropertyAccess {
                    object: Box::new(lhs),
                    property: prop,
                })
            }

            // --- Namespace Access: lhs::identifier ---
            TokenKind::DoubleColon => {
                self.advance();
                let prop = self.get_member_identifier("Expected member name after '::'")?;

                let namespace = if let Expr::Identifier(n) = lhs {
                    n
                } else if let Expr::NamespaceAccess {
                    namespace: prev_ns,
                    property: prev_prop,
                } = lhs
                {
                    format!("{}::{}", prev_ns, prev_prop.as_str())
                } else {
                    return Err(
                        "Syntax Error: Expected namespace identifier before '::'".to_string()
                    );
                };

                Ok(Expr::NamespaceAccess {
                    namespace,
                    property: Box::new(Expr::Identifier(prop)),
                })
            }

            // --- Handle Access / Call: lhs-.handle_name(...) ---
            TokenKind::DashDot => {
                self.advance();
                let handle_name = self.get_handle_identifier("Expected handle name after '-.'")?;
                let mut args = Vec::new();
                if self.peek().kind == TokenKind::LParen {
                    self.advance();
                    if self.peek().kind != TokenKind::RParen {
                        args.push(self.parse_expr(0)?);
                        while self.peek().kind == TokenKind::Comma {
                            self.advance();
                            args.push(self.parse_expr(0)?);
                        }
                    }
                    self.consume(
                        TokenKind::RParen,
                        "Expected ')' after handle call argument list",
                    )?;
                }
                Ok(Expr::HandleCall {
                    object: Box::new(lhs),
                    handle_name,
                    args,
                })
            }

            // --- Function Call: lhs(arg1, arg2, ...) ---
            TokenKind::LParen => {
                let call_span = self
                    .tokens
                    .get(self.current.saturating_sub(1))
                    .map(|t| t.span)
                    .unwrap_or_else(|| self.peek().span);
                self.advance(); // consume '('
                let mut args = Vec::new();

                // Parse arguments if argument list is not empty
                if self.peek().kind != TokenKind::RParen {
                    args.push(self.parse_expr(0)?);
                    while self.peek().kind == TokenKind::Comma {
                        self.advance(); // consume ','
                        args.push(self.parse_expr(0)?);
                    }
                }

                self.consume(
                    TokenKind::RParen,
                    "Expected ')' to close function call argument list",
                )?;
                // Function-style macro call: preserve the real call-site
                // span so expansion diagnostics point at the source call.
                if let Expr::Identifier(name) = &lhs
                    && self.macro_call_signature(name).is_some()
                {
                    return Ok(Expr::MacroCall {
                        callee: Box::new(lhs),
                        args,
                        span: call_span,
                    });
                }
                Ok(Expr::Call {
                    callee: Box::new(lhs),
                    generics: Vec::new(),
                    args,
                })
            }

            TokenKind::PlusPlus => {
                self.advance();
                Ok(Expr::PostfixUpdate {
                    left: Box::new(lhs),
                    operator: "++".to_string(),
                })
            }

            TokenKind::MinusMinus => {
                self.advance();
                Ok(Expr::PostfixUpdate {
                    left: Box::new(lhs),
                    operator: "--".to_string(),
                })
            }

            // --- Array Indexing: lhs[index] or lhs[i, j] ---
            TokenKind::LBracket => {
                self.advance();
                let mut indices = Vec::new();
                if self.peek().kind != TokenKind::RBracket {
                    indices.push(self.parse_expr(0)?);
                    while self.peek().kind == TokenKind::Comma {
                        self.advance();
                        indices.push(self.parse_expr(0)?);
                    }
                }
                self.consume(TokenKind::RBracket, "Expected ']' after array index")?;

                let matching_bracket_macro = if let Expr::Identifier(ref id) = lhs {
                    self.macro_patterns
                        .iter()
                        .find(|d| {
                            if let Decl::MacroDecl { name, pattern, .. } = d {
                                let matches_name = name == id
                                    || name.trim_start_matches('$') == id.trim_start_matches('$');
                                if !matches_name {
                                    return false;
                                }
                                if let Some(MacroPatternItem::ParamGroup { delimiter, .. }) =
                                    pattern.first()
                                {
                                    matches!(
                                        delimiter,
                                        MacroDelimiter::Bracket
                                            | MacroDelimiter::UniversalAny
                                            | MacroDelimiter::BracketedAny
                                            | MacroDelimiter::Excluded(_)
                                    )
                                } else {
                                    false
                                }
                            } else {
                                false
                            }
                        })
                        .cloned()
                } else {
                    None
                };

                if let Some(Decl::MacroDecl { name, .. }) = matching_bracket_macro {
                    Ok(Expr::MacroCall {
                        callee: Box::new(Expr::Identifier(name)),
                        args: indices,
                        span: self.peek().span,
                    })
                } else {
                    Ok(Expr::IndexAccess {
                        object: Box::new(lhs),
                        indices,
                    })
                }
            }

            // --- TypeName { ... } instantiation or macro { ... } block arg ---
            TokenKind::LBrace => {
                let macro_name = match &lhs {
                    Expr::Identifier(id) => Some(id.clone()),
                    _ => None,
                };
                let is_macro_block = macro_name
                    .as_deref()
                    .and_then(|n| self.macro_call_signature(n))
                    .map(|s| s.has_block_param)
                    .unwrap_or(false);

                // Identifier-led pattern-matched macro call: `map { "k" : v, ... }`
                // matched against a registered macro whose pattern starts with
                // `[param : ident]`. Falls back to struct literal / block parsing
                // when no pattern matches.
                if let Some(mc) = self.try_match_ident_led_macro(&lhs)? {
                    return Ok(mc);
                }

                // No macro pattern matched and this is not a struct
                // instantiation or name-based macro block: leave the `{` for
                // the caller (e.g. a control-flow body such as
                // `for x in xs { ... }`). The permissive ident-led lookahead
                // may have fired here without a real macro call.
                if !is_macro_block && !self.is_struct_instantiation_ahead() {
                    return Ok(lhs);
                }

                self.advance();
                let stmts = self.parse_block("object".to_string())?;
                self.consume(TokenKind::RBrace, "Expected '}' after object literal")?;
                if is_macro_block {
                    Ok(Expr::MacroCall {
                        callee: Box::new(lhs),
                        args: vec![Expr::BlockExpr {
                            statements: stmts,
                            final_expr: None,
                        }],
                        span: self.peek().span,
                    })
                } else {
                    Ok(Expr::Instantiate {
                        target: Box::new(lhs),
                        args: vec![Expr::ObjectLiteral(stmts)],
                    })
                }
            }

            TokenKind::Question => {
                self.advance();
                Ok(Expr::QuestionMark(Box::new(lhs)))
            }

            other => Err(format!(
                "Internal error: parse_postfix called with non-postfix token '{:?}'",
                other
            )),
        }
    }

    pub(crate) fn infix_binding_power(&self) -> Option<(u8, u8)> {
        // Go-style precedence: bitwise `&`, `^`, `|` bind tighter than
        // comparisons, so `flags & mask == 0` parses as `(flags & mask) == 0`.
        // Shifts stay tighter than `&`, and unary `&x` uses the prefix table.
        match &self.peek().kind {
            TokenKind::Or => Some((1, 2)),        // ||
            TokenKind::And => Some((2, 3)),       // &&
            TokenKind::Eq => Some((4, 5)),        // comparisons grouped
            TokenKind::NotEq => Some((4, 5)),
            TokenKind::Less => Some((4, 5)),
            TokenKind::Greater => Some((4, 5)),
            TokenKind::LessEq => Some((4, 5)),
            TokenKind::GreaterEq => Some((4, 5)),
            TokenKind::Pipe => Some((5, 6)),      // | looser than ^
            TokenKind::Caret => Some((6, 7)),     // ^ looser than &
            TokenKind::Ampersand => Some((7, 8)), // & tighter than comparisons
            TokenKind::ShiftLeft => Some((8, 9)), // shifts tighter than &
            TokenKind::ShiftRight => Some((8, 9)),
            TokenKind::Plus => Some((9, 10)), // left-associative
            TokenKind::Minus => Some((9, 10)),
            TokenKind::Multiply => Some((11, 12)),
            TokenKind::Divide => Some((11, 12)),
            TokenKind::Mod => Some((11, 12)),
            TokenKind::Arrow => {
                if self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::LBrace) {
                    None
                } else {
                    Some((11, 12))
                }
            }
            TokenKind::FatArrow => {
                if self.in_match_pattern {
                    None
                } else {
                    Some((11, 12))
                }
            }
            _ => None,
        }
    }
    pub(crate) fn current_op_str(&self) -> String {
        match &self.peek().kind {
            TokenKind::Plus => "+".to_string(),
            TokenKind::Minus => "-".to_string(),
            TokenKind::Multiply => "*".to_string(),
            TokenKind::Divide => "/".to_string(),
            TokenKind::Mod => "%".to_string(),
            TokenKind::Arrow => "->".to_string(),
            TokenKind::FatArrow => "=>".to_string(),
            TokenKind::Eq => "==".to_string(),
            TokenKind::NotEq => "!=".to_string(),
            TokenKind::Less => "<".to_string(),
            TokenKind::Greater => ">".to_string(),
            TokenKind::GreaterEq => ">=".to_string(),
            TokenKind::LessEq => "<=".to_string(),
            TokenKind::And => "&&".to_string(),
            TokenKind::Ampersand => "&".to_string(),
            TokenKind::Or => "||".to_string(),
            TokenKind::Pipe => "|".to_string(),
            TokenKind::Caret => "^".to_string(),
            TokenKind::ShiftLeft => "<<".to_string(),
            TokenKind::ShiftRight => ">>".to_string(),
            other => format!("{:?}", other),
        }
    }

    pub(crate) fn is_lambda_ahead(&self) -> bool {
        let mut offset = 0;
        let mut depth = 0;
        while let Some(tok) = self.tokens.get(self.current + offset) {
            match &tok.kind {
                TokenKind::LParen => {
                    depth += 1;
                }
                TokenKind::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(next_tok) = self.tokens.get(self.current + offset + 1) {
                            return next_tok.kind == TokenKind::Arrow;
                        }
                        return false;
                    }
                }
                TokenKind::SemiColon if depth == 0 => {
                    return false;
                }
                _ => {}
            }
            offset += 1;
        }
        false
    }

    fn parse_lambda_expr(&mut self) -> Result<Expr, String> {
        self.consume(TokenKind::LParen, "Expected '(' at start of lambda")?;
        let mut params = Vec::new();
        while !self.is_at_end() && self.peek().kind != TokenKind::RParen {
            let p_list = self.parse_params_entry()?;
            params.extend(p_list);
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else if self.peek().kind != TokenKind::RParen {
                return Err("Expected ',' or ')' in lambda parameters".to_string());
            }
        }
        self.consume(TokenKind::RParen, "Expected ')' after lambda parameters")?;
        self.consume(TokenKind::Arrow, "Expected '->' after lambda parameters")?;

        if self.peek().kind == TokenKind::LBrace {
            self.advance();
            self.fn_body_depth += 1;
            let body = self.parse_block("lambda".to_string())?;
            self.fn_body_depth -= 1;
            self.consume(TokenKind::RBrace, "Expected '}' to close lambda body")?;
            Ok(Expr::Lambda {
                params,
                return_type: None,
                body,
            })
        } else {
            let expr = self.parse_expression()?;
            Ok(Expr::Lambda {
                params,
                return_type: None,
                body: vec![Stmt::ExpressionStmt(expr)],
            })
        }
    }

    pub(crate) fn parse_expression_block(&mut self) -> Result<Expr, String> {
        self.consume(TokenKind::LBrace, "Expected '{' to open expression block")?;
        let mut stmts = Vec::new();
        let mut final_expr = None;

        while !self.is_at_end() && self.peek().kind != TokenKind::RBrace {
            let stmt_start = self.current;
            match self.parse_statement(ScopeType::Block) {
                Ok(Some(Stmt::Splice(list))) => {
                    if self.fn_body_depth > 0 {
                        for s in &list {
                            self.check_no_higher_level_decl(s, stmt_start)?;
                        }
                    }
                    stmts.extend(list);
                }
                Ok(Some(stmt)) => {
                    if self.fn_body_depth > 0 {
                        self.check_no_higher_level_decl(&stmt, stmt_start)?;
                    }
                    if self.peek().kind == TokenKind::RBrace {
                        if let Stmt::ExpressionStmt(expr) = stmt {
                            if self.previous(None).kind != TokenKind::SemiColon {
                                final_expr = Some(Box::new(expr));
                                break;
                            } else {
                                stmts.push(Stmt::ExpressionStmt(expr));
                            }
                        } else {
                            stmts.push(stmt);
                        }
                    } else {
                        stmts.push(stmt);
                    }
                }
                Ok(None) => {}
                Err(e) => return Err(e),
            }
        }

        self.consume(TokenKind::RBrace, "Expected '}' to close expression block")?;

        Ok(Expr::BlockExpr {
            statements: stmts,
            final_expr,
        })
    }

    pub(crate) fn parse_inplace_block(&mut self) -> Result<Expr, String> {
        self.consume(
            TokenKind::DoubleLBrace,
            "Expected '{{' to open in-place block",
        )?;
        self.inplace_block_depth += 1;
        let mut stmts = Vec::new();

        while !self.is_at_end() && self.peek().kind != TokenKind::DoubleRBrace {
            let stmt_start = self.current;
            match self.parse_statement(ScopeType::Block) {
                Ok(Some(Stmt::Splice(list))) => {
                    if self.fn_body_depth > 0 {
                        for s in &list {
                            self.check_no_higher_level_decl(s, stmt_start)?;
                        }
                    }
                    stmts.push(Stmt::Splice(list));
                }
                Ok(Some(stmt)) => {
                    if self.fn_body_depth > 0 {
                        self.check_no_higher_level_decl(&stmt, stmt_start)?;
                    }
                    stmts.push(stmt);
                }
                Ok(None) => {}
                Err(e) => {
                    self.inplace_block_depth = self.inplace_block_depth.saturating_sub(1);
                    return Err(e);
                }
            }
        }

        self.inplace_block_depth = self.inplace_block_depth.saturating_sub(1);
        self.consume(
            TokenKind::DoubleRBrace,
            "Expected '}}' to close in-place block",
        )?;

        Ok(Expr::InPlaceBlock { body: stmts })
    }

    pub(crate) fn try_match_infix_macro(
        &mut self,
        lhs: Expr,
        min_bp: u8,
    ) -> Result<Option<Expr>, String> {
        let op_opt = MacroOperator::from_token_kind(&self.peek().kind);
        let Some(current_op) = op_opt else {
            return Ok(None);
        };

        let candidate_macros: Vec<Decl> = self.macro_patterns
            .iter()
            .filter(|d| {
                if let Decl::MacroDecl { pattern, .. } = d {
                    pattern.len() >= 3
                        && matches!(&pattern[0], MacroPatternItem::ParamGroup { .. })
                        && matches!(&pattern[1], MacroPatternItem::Operator(op) if *op == current_op)
                } else {
                    false
                }
            })
            .cloned()
            .collect();

        if candidate_macros.is_empty() {
            return Ok(None);
        }

        let bp = match current_op {
            MacroOperator::DotDot | MacroOperator::DotDotDot => 3,
            MacroOperator::Question => 1,
            MacroOperator::Plus | MacroOperator::Minus => 11,
            MacroOperator::Multiply | MacroOperator::Divide | MacroOperator::Mod => 12,
            _ => 3,
        };

        if bp < min_bp {
            return Ok(None);
        }

        self.advance();

        let macro_name = if let Decl::MacroDecl { name, .. } = &candidate_macros[0] {
            name.clone()
        } else {
            "macro".to_string()
        };

        let mut args = vec![lhs];
        let first_rhs = self.parse_expr(bp)?;
        args.push(first_rhs);

        let supports_extra_params = candidate_macros.iter().any(|d| {
            if let Decl::MacroDecl { pattern, .. } = d {
                if let Some(MacroPatternItem::ParamGroup { params, .. }) = pattern.get(2) {
                    params.len() > 1
                } else {
                    false
                }
            } else {
                false
            }
        });

        if supports_extra_params && self.peek().kind == TokenKind::Comma {
            let look = self.peek_ahead(1).map(|t| &t.kind);
            if look.is_some()
                && !matches!(
                    look,
                    Some(
                        TokenKind::RParen
                            | TokenKind::RBracket
                            | TokenKind::RBrace
                            | TokenKind::SemiColon
                    )
                )
            {
                self.advance();
                let second_rhs = self.parse_expr(bp)?;
                args.push(second_rhs);
            }
        }

        Ok(Some(Expr::MacroCall {
            callee: Box::new(Expr::Identifier(macro_name)),
            args,
            span: self.peek().span,
        }))
    }

    /// Captures the `#{...}` / `{...}` / template-text block that follows a
    /// label-style macro invocation into the argument expression expected by
    /// `param` (`TokenStream` params get the raw stream, others get text).
    fn capture_label_macro_block(&mut self, param: &Param) -> Expr {
        let wants_token_stream = matches!(
            &param.type_node,
            BaseType::Blueprint { name, .. }
                | BaseType::Struct { name, .. }
                | BaseType::New(name) if name == "TokenStream"
        );
        let span = self.peek().span;
        let mut captured_stream: Option<crate::frontend::lexer::token::TokenStream> = None;
        let mut block_text = String::new();
        match &self.peek().kind {
            TokenKind::TemplateText(text) => {
                block_text = text.clone();
                captured_stream = Some(crate::frontend::lexer::token::TokenStream::raw(
                    span,
                    block_text.clone(),
                ));
                self.advance();
            }
            TokenKind::TokenStream(stream) => {
                block_text = stream.as_str();
                captured_stream = Some(stream.clone());
                self.advance();
            }
            _ => {
                if self.peek().kind == TokenKind::Hash {
                    self.advance();
                }
                if self.peek().kind == TokenKind::LBrace {
                    self.advance();
                    let mut depth = 1;
                    while !self.is_at_end() && depth > 0 {
                        if self.peek().kind == TokenKind::LBrace {
                            depth += 1;
                            block_text.push('{');
                        } else if self.peek().kind == TokenKind::RBrace {
                            depth -= 1;
                            if depth == 0 {
                                self.advance();
                                break;
                            }
                            block_text.push('}');
                        } else {
                            let tok_str = match &self.peek().kind {
                                TokenKind::TemplateText(text) => text.clone(),
                                TokenKind::TokenStream(stream) => stream.as_str(),
                                other => other.as_str().to_string(),
                            };
                            if !block_text.is_empty()
                                && !block_text.ends_with('\n')
                                && !block_text.ends_with(' ')
                            {
                                block_text.push(' ');
                            }
                            block_text.push_str(&tok_str);
                        }
                        self.advance();
                    }
                    captured_stream = Some(crate::frontend::lexer::token::TokenStream::raw(
                        span,
                        block_text.clone(),
                    ));
                }
            }
        }
        if wants_token_stream {
            let stream = captured_stream.unwrap_or_else(|| {
                crate::frontend::lexer::token::TokenStream::raw(span, block_text.clone())
            });
            Expr::TokenStream(stream)
        } else {
            Expr::LiteralString(block_text.trim().to_string())
        }
    }

    pub(crate) fn try_match_prefix_macro(&mut self) -> Result<Option<Expr>, String> {
        if let TokenKind::LabelName(lbl) = &self.peek().kind.clone() {
            let label_span = self.peek().span;
            if self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::DoubleColon)
                || lbl == "@compile"
                || lbl == "@sys"
            {
                return Ok(None);
            }
            let candidate = self
                .macro_patterns
                .iter()
                .find(|d| {
                    if let Decl::MacroDecl { pattern, .. } = d {
                        matches!(pattern.first(), Some(MacroPatternItem::LabelParam(_)))
                    } else {
                        false
                    }
                })
                .cloned();

            if let Some(Decl::MacroDecl {
                name: macro_name,
                pattern,
                ..
            }) = candidate
            {
                let label_str = lbl.trim_start_matches('@').to_string();
                self.advance();

                let mut args = vec![Expr::LiteralString(label_str.clone())];

                if let Some(MacroPatternItem::BlockParam { param, .. }) = pattern.get(1) {
                    args.push(self.capture_label_macro_block(param));
                }

                return Ok(Some(Expr::MacroCall {
                    callee: Box::new(Expr::Identifier(macro_name)),
                    args,
                    span: label_span,
                }));
            }
            // `@name { ... }` / `@name #{...}` invoking a macro literally
            // named `@name` whose pattern opens with a `#{...}` block
            // capture (e.g. `macro @dependency #{ffi : str}`). Runs only
            // when no generic `@[label]` macro claimed the label above, so
            // built-in label directives keep precedence.
            if let Some((macro_name, pattern)) = self.name_anchored_block_macro(lbl) {
                self.advance(); // consume '@name'
                let mut args = Vec::new();
                if let Some(MacroPatternItem::BlockParam { param, .. }) = pattern.first() {
                    args.push(self.capture_label_macro_block(param));
                }
                return Ok(Some(Expr::MacroCall {
                    callee: Box::new(Expr::Identifier(macro_name)),
                    args,
                    span: label_span,
                }));
            }
        }
        Ok(None)
    }

    /// Finds a macro literally named `@name` (the `LabelName` spelling) whose
    /// pattern opens with a `#{...}` block capture, when a block token
    /// (`{`, `#{`, template text, or token stream) immediately follows the
    /// label. Used for `@name { ... }` statement/expression invocations.
    pub(crate) fn name_anchored_block_macro(
        &self,
        lbl: &str,
    ) -> Option<(String, Vec<MacroPatternItem>)> {
        if self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::DoubleColon) {
            return None;
        }
        if !matches!(
            self.peek_ahead(1).map(|t| &t.kind),
            Some(TokenKind::Hash)
                | Some(TokenKind::LBrace)
                | Some(TokenKind::TemplateText(_))
                | Some(TokenKind::TokenStream(_))
        ) {
            return None;
        }
        self.macro_patterns
            .iter()
            .find_map(|d| {
                if let Decl::MacroDecl {
                    name,
                    pattern,
                    ..
                } = d
                    && name == lbl
                    && matches!(
                        pattern.first(),
                        Some(MacroPatternItem::BlockParam { .. })
                    )
                {
                    Some((name.clone(), pattern.clone()))
                } else {
                    None
                }
            })
    }

    /// Statement-level `@name { ... }` macro invocation; the trailing `;`
    /// is optional, matching `try_match_macro_statement` semantics.
    pub(crate) fn try_match_name_macro_statement(
        &mut self,
    ) -> Result<Option<crate::frontend::parser::ast::Stmt>, String> {
        let TokenKind::LabelName(lbl) = self.peek().kind.clone() else {
            return Ok(None);
        };
        if lbl.eq_ignore_ascii_case("@compile") || lbl.eq_ignore_ascii_case("@sys") {
            return Ok(None);
        }
        let Some((macro_name, pattern)) = self.name_anchored_block_macro(&lbl) else {
            return Ok(None);
        };
        let label_span = self.peek().span;
        self.advance(); // consume '@name'
        let mut args = Vec::new();
        if let Some(MacroPatternItem::BlockParam { param, .. }) = pattern.first() {
            args.push(self.capture_label_macro_block(param));
        }
        if self.peek().kind == TokenKind::SemiColon {
            self.advance();
        }
        Ok(Some(crate::frontend::parser::ast::Stmt::ExpressionStmt(
            Expr::MacroCall {
                callee: Box::new(Expr::Identifier(macro_name)),
                args,
                span: label_span,
            },
        )))
    }

    pub(crate) fn parse_interpolated_string(
        &mut self,
        text: &str,
        line: usize,
        column: usize,
        file_id: crate::frontend::lexer::token::FileId,
        base_offset: u32,
    ) -> Result<Expr, String> {
        parse_interpolated_text(
            text,
            &self.type_aliases,
            line,
            column,
            file_id,
            base_offset,
        )
    }
}

/// Finds the closing `}}` of an interpolation starting after `{{`. Nested
/// braces, string/char literals and comments are skipped so `"}}"`, `{ ... }`
/// blocks and comments inside `{{...}}` do not end the expression early.
fn find_interpolation_close(source: &str) -> Option<usize> {
    let mut iter = source.char_indices().peekable();
    let mut depth: i32 = 0;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut line_comment = false;
    let mut block_comment = false;
    while let Some((idx, ch)) = iter.next() {
        if line_comment {
            if ch == '\n' {
                line_comment = false;
            }
            continue;
        }
        if block_comment {
            if ch == '*' && matches!(iter.peek(), Some((_, '/'))) {
                iter.next();
                block_comment = false;
            }
            continue;
        }
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '/' {
            match iter.peek() {
                Some((_, '/')) => {
                    iter.next();
                    line_comment = true;
                    continue;
                }
                Some((_, '*')) => {
                    iter.next();
                    block_comment = true;
                    continue;
                }
                _ => {}
            }
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            continue;
        }
        match ch {
            '{' => depth += 1,
            '}' => {
                if depth > 0 {
                    depth -= 1;
                } else if matches!(iter.peek(), Some((_, '}') ))
                {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn interpolation_position_at(
    text: &str,
    byte_offset: usize,
    base_line: usize,
    base_column: usize,
) -> (usize, usize) {
    let mut line = base_line;
    let mut column = base_column;
    let end = byte_offset.min(text.len());
    for ch in text[..end].chars() {
        if ch == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}

/// Build an `Expr::ForeignBlock` (or plain `LiteralString`) from text
/// containing `{{...}}` interpolation chunks. Shared by string literals and
/// by `Expr::TokenStream` values consumed in expression position.
///
/// `\{{` and `\}}` produce literal `{{` / `}}` without interpolation; single
/// braces stay untouched. `line`/`column`/`file_id`/`base_offset` describe the
/// real source position of `text` so errors inside `{{...}}` point at the
/// original file
pub(crate) fn parse_interpolated_text(
    text: &str,
    type_aliases: &std::collections::HashMap<String, BaseType>,
    base_line: usize,
    base_column: usize,
    file_id: crate::frontend::lexer::token::FileId,
    base_offset: u32,
) -> Result<Expr, String> {
    let escaped_braces = text.contains("\\{{") || text.contains("\\}}");
    if (!text.contains("{{") || !text.contains("}}")) && !escaped_braces {
        return Ok(Expr::LiteralString(text.to_string()));
    }

    let mut chunks = Vec::new();
    let mut pending = String::new();
    let mut index = 0usize;

    while index < text.len() {
        let rest = &text[index..];
        if rest.starts_with("\\{{") {
            pending.push_str("{{");
            index += 3;
            continue;
        }
        if rest.starts_with("\\}}") {
            pending.push_str("}}");
            index += 3;
            continue;
        }
        if rest.starts_with("{{") {
            if !pending.is_empty() {
                chunks.push(ForeignChunk::Static(std::mem::take(&mut pending)));
            }
            let after_open = &text[index + 2..];
            let Some(end_idx) = find_interpolation_close(after_open) else {
                return Err(format!(
                    "Unclosed in-place block '{{{{' inside string literal at line {}, column {}",
                    base_line, base_column
                ));
            };
            let raw_inner = &after_open[..end_idx];
            let trimmed = raw_inner.trim();
            if !trimmed.is_empty() {
                let leading = trimmed.as_ptr() as usize - raw_inner.as_ptr() as usize;
                let inner_offset = index + 2 + leading;
                let (inner_line, inner_column) =
                    interpolation_position_at(text, inner_offset, base_line, base_column);
                let sub_tokens = crate::frontend::lexer::scanner::Scanner::scan_all_at(
                    trimmed,
                    file_id,
                    inner_line,
                    inner_column,
                    base_offset.saturating_add(inner_offset as u32),
                );
                let mut sub_parser = Parser::new_with_aliases(sub_tokens, type_aliases.clone());
                if trimmed.starts_with("for ")
                    || trimmed.starts_with("while ")
                    || (trimmed.contains(';') && !trimmed.starts_with('{'))
                {
                    let mut stmts = Vec::new();
                    while !sub_parser.is_at_end() {
                        if let Some(s) = sub_parser.parse_statement(ScopeType::Block)? {
                            stmts.push(s);
                        }
                    }
                    chunks.push(ForeignChunk::Statements(stmts));
                } else {
                    let sub_expr = sub_parser.parse_expression()?;
                    let handle_expr = match sub_expr {
                        Expr::LiteralString(_) => sub_expr,
                        _ => Expr::HandleCall {
                            object: Box::new(sub_expr),
                            handle_name: "display".to_string(),
                            args: Vec::new(),
                        },
                    };
                    chunks.push(ForeignChunk::Interpolation(Box::new(handle_expr)));
                }
            }
            index += 2 + end_idx + 2;
            continue;
        }
        let ch = rest.chars().next().unwrap();
        pending.push(ch);
        index += ch.len_utf8();
    }

    if !pending.is_empty() {
        chunks.push(ForeignChunk::Static(pending));
    }

    if chunks.is_empty() || chunks.iter().all(|c| matches!(c, ForeignChunk::Static(_))) {
        let literal: String = chunks
            .into_iter()
            .map(|c| match c {
                ForeignChunk::Static(s) => s,
                _ => String::new(),
            })
            .collect();
        return Ok(Expr::LiteralString(literal));
    }

    Ok(Expr::ForeignBlock {
        kind: ForeignKind::Safe,
        chunks,
    })
}
