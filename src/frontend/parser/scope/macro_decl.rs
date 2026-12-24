use crate::frontend::lexer::scanner::Scanner;
use crate::frontend::lexer::token::TokenKind;
use crate::frontend::parser::ast::*;
use crate::frontend::parser::parser::{MacroDeclId, Parser};

const MAX_MACRO_MATCH_BACKTRACKING: usize = 16;
const MACRO_CONFLICT_HORIZON: usize = 4;

fn is_token_stream_type(ty: &BaseType) -> bool {
    match ty {
        BaseType::Blueprint { name, .. } | BaseType::Struct { name, .. } | BaseType::New(name) => {
            name == "TokenStream"
        }
        _ => false,
    }
}

fn macro_has_value_return(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|stmt| match stmt {
        Stmt::ReturnStmt(Some(expr)) => !matches!(expr, Expr::BlockExpr { .. }),
        Stmt::Block(inner) | Stmt::ThisBlock(inner) | Stmt::Splice(inner) => {
            macro_has_value_return(inner)
        }
        Stmt::IfStmt {
            then_block,
            else_block,
            ..
        } => {
            macro_has_value_return(then_block)
                || else_block.as_deref().is_some_and(macro_has_value_return)
        }
        Stmt::ForIn { body, .. }
        | Stmt::LoopStmt {
            body: EitherBlock::Inline(body),
            ..
        }
        | Stmt::WhileStmt {
            body: EitherBlock::Inline(body),
            ..
        }
        | Stmt::DoWhileStmt {
            body: EitherBlock::Inline(body),
            ..
        } => macro_has_value_return(body),
        Stmt::ForStmt {
            body: EitherBlock::Inline(body),
            ..
        } => macro_has_value_return(body),
        _ => false,
    })
}

/// Signature info for a macro resolved at a call site.
#[derive(Debug, Clone)]
pub(crate) struct MacroCallSig {
    pub params: Vec<Param>,
    pub requires_semi: bool,
    pub has_block_param: bool,
}

/// A macro pattern that matched at the call site, kept while the matcher
/// scans all candidates for the most specific one.
struct MatchedMacro {
    score: u32,
    sealed: bool,
    name: String,
    params: Vec<Param>,
    bindings: Vec<(String, Expr)>,
    /// Parser position right after the matched pattern (before `;`).
    end_pos: usize,
}

#[derive(Clone)]
struct MacroMatchState {
    steps: usize,
    depth: usize,
    limit_exceeded: bool,
    commit_depth: usize,
    commit_labels: Vec<String>,
    failure: Option<(usize, String)>,
}

fn macro_pattern_witnesses(items: &[MacroPatternItem]) -> Vec<Vec<String>> {
    let mut sequences = vec![Vec::new()];
    for item in items {
        let item_sequences = macro_pattern_item_witnesses(item);
        let mut next = Vec::new();
        for prefix in &sequences {
            for suffix in &item_sequences {
                if prefix.len() + suffix.len() <= MACRO_CONFLICT_HORIZON {
                    let mut joined = prefix.clone();
                    joined.extend(suffix.iter().cloned());
                    if !next.contains(&joined) {
                        next.push(joined);
                    }
                }
            }
        }
        sequences = next;
        if sequences.is_empty() {
            break;
        }
    }
    sequences
}

fn macro_definition_witnesses(name: &str, items: &[MacroPatternItem]) -> Vec<Vec<String>> {
    let mut witnesses = macro_pattern_witnesses(items);
    let has_explicit_head = items.first().is_some_and(|item| {
        matches!(
            item,
            MacroPatternItem::Keyword(_)
                | MacroPatternItem::Operator(_)
                | MacroPatternItem::UnknownTokens(_)
                | MacroPatternItem::Group { .. }
        )
    });
    if !(name.starts_with('_') && name.ends_with('_'))
        && !has_explicit_head
        && !witnesses.is_empty()
    {
        for witness in &mut witnesses {
            witness.insert(0, format!("macro-name:{name}"));
            witness.truncate(MACRO_CONFLICT_HORIZON);
        }
    }
    witnesses
}

fn macro_pattern_item_witnesses(item: &MacroPatternItem) -> Vec<Vec<String>> {
    match item {
        MacroPatternItem::Keyword(keyword) => vec![vec![format!("keyword:{keyword:?}")]],
        MacroPatternItem::UnknownTokens(tokens) => vec![
            tokens
                .iter()
                .map(|token| format!("unknown:{token}"))
                .collect(),
        ],
        MacroPatternItem::Operator(operator) => vec![vec![format!("operator:{operator:?}")]],
        MacroPatternItem::LabelParam(_) => vec![vec!["capture:label".to_string()]],
        MacroPatternItem::HashParam(_) => vec![vec!["capture:hash".to_string()]],
        MacroPatternItem::BlockParam { .. } => vec![vec!["capture:block".to_string()]],
        MacroPatternItem::ParamGroup { delimiter, params } => {
            let mut sequence = Vec::new();
            if let Some((open, close)) = macro_delimiter_witness(delimiter) {
                sequence.push(open);
                for (index, param) in params.iter().enumerate() {
                    if index > 0 {
                        sequence.push("operator:Comma".to_string());
                    }
                    sequence.push(macro_param_witness(param));
                }
                sequence.push(close);
            } else {
                for (index, param) in params.iter().enumerate() {
                    if index > 0 {
                        sequence.push("operator:Comma".to_string());
                    }
                    sequence.push(macro_param_witness(param));
                }
            }
            vec![sequence]
        }
        MacroPatternItem::Optional(items) => {
            let mut variants = vec![Vec::new()];
            variants.extend(macro_pattern_witnesses(items));
            variants
        }
        MacroPatternItem::Alternation(branches)
        | MacroPatternItem::TaggedAlternation { branches, .. } => branches
            .iter()
            .flat_map(|branch| macro_pattern_witnesses(branch))
            .collect(),
        MacroPatternItem::Group { delimiter, items } => {
            let Some((open, close)) = macro_delimiter_witness(delimiter) else {
                return Vec::new();
            };
            macro_pattern_witnesses(items)
                .into_iter()
                .filter_map(|inner| {
                    (inner.len() + 2 <= MACRO_CONFLICT_HORIZON).then(|| {
                        let mut sequence = vec![open.clone()];
                        sequence.extend(inner);
                        sequence.push(close.clone());
                        sequence
                    })
                })
                .collect()
        }
        MacroPatternItem::Repetition { items, min, .. } => {
            let unit = macro_pattern_witnesses(items);
            let mut variants = if *min == 0 {
                vec![Vec::new()]
            } else {
                Vec::new()
            };
            let mut repeated = vec![Vec::new()];
            for count in 1..=MACRO_CONFLICT_HORIZON {
                let mut next = Vec::new();
                for prefix in &repeated {
                    for part in &unit {
                        let separators = if count > 1 {
                            vec![
                                Some("operator:Comma".to_string()),
                                Some("operator:SemiColon".to_string()),
                            ]
                        } else {
                            vec![None]
                        };
                        for separator in &separators {
                            if prefix.len() + usize::from(separator.is_some()) + part.len()
                                <= MACRO_CONFLICT_HORIZON
                            {
                                let mut joined = prefix.clone();
                                if let Some(separator) = separator {
                                    joined.push(separator.clone());
                                }
                                joined.extend(part.iter().cloned());
                                if !next.contains(&joined) {
                                    next.push(joined);
                                }
                            }
                        }
                    }
                }
                repeated = next;
                if repeated.is_empty() {
                    break;
                }
                if count >= *min {
                    variants.extend(repeated.iter().cloned());
                }
            }
            variants
        }
    }
}

fn macro_delimiter_witness(delimiter: &MacroDelimiter) -> Option<(String, String)> {
    match delimiter {
        MacroDelimiter::Brace => Some(("delimiter:{".into(), "delimiter:}".into())),
        MacroDelimiter::Bracket => Some(("delimiter:[".into(), "delimiter:]".into())),
        MacroDelimiter::Paren => Some(("delimiter:(".into(), "delimiter:)".into())),
        MacroDelimiter::Angle => Some(("delimiter:<".into(), "delimiter:>".into())),
        MacroDelimiter::Pipe => Some(("delimiter:|".into(), "delimiter:|".into())),
        MacroDelimiter::UniversalAny | MacroDelimiter::BracketedAny => {
            Some(("delimiter:any-open".into(), "delimiter:any-close".into()))
        }
        _ => None,
    }
}

fn macro_param_witness(param: &Param) -> String {
    match param.type_node {
        BaseType::Identifier => "capture:ident".to_string(),
        BaseType::Block { .. } | BaseType::Object => "capture:block".to_string(),
        _ => "capture:expr".to_string(),
    }
}

fn macro_keyword_spelling(keyword: &MacroKeyword) -> String {
    match keyword {
        MacroKeyword::New => "new".to_string(),
        MacroKeyword::If => "if".to_string(),
        MacroKeyword::Else => "else".to_string(),
        MacroKeyword::Match => "match".to_string(),
        MacroKeyword::While => "while".to_string(),
        MacroKeyword::For => "for".to_string(),
        MacroKeyword::In => "in".to_string(),
        MacroKeyword::Loop => "loop".to_string(),
        MacroKeyword::Do => "do".to_string(),
        MacroKeyword::Return => "return".to_string(),
        MacroKeyword::Define => "define".to_string(),
        MacroKeyword::Break => "break".to_string(),
        MacroKeyword::Continue => "continue".to_string(),
        MacroKeyword::Fn => "fn".to_string(),
        MacroKeyword::Import => "import".to_string(),
        MacroKeyword::Extern => "extern".to_string(),
        MacroKeyword::Type => "type".to_string(),
        MacroKeyword::Handle => "handle".to_string(),
        MacroKeyword::Share => "share".to_string(),
        MacroKeyword::Custom(name) => name.clone(),
    }
}

fn macro_operator_spelling(operator: &MacroOperator) -> &'static str {
    match operator {
        MacroOperator::At => "@",
        MacroOperator::Question => "?",
        MacroOperator::Colon => ":",
        MacroOperator::DoubleColon => "::",
        MacroOperator::Arrow => "->",
        MacroOperator::FatArrow => "=>",
        MacroOperator::Plus => "+",
        MacroOperator::Minus => "-",
        MacroOperator::Multiply => "*",
        MacroOperator::Divide => "/",
        MacroOperator::Mod => "%",
        MacroOperator::Dot => ".",
        MacroOperator::DotDot => "..",
        MacroOperator::DotDotDot => "...",
        MacroOperator::Pipe => "|",
        MacroOperator::Bang => "!",
        MacroOperator::Eq => "==",
        MacroOperator::NotEq => "!=",
        MacroOperator::Less => "<",
        MacroOperator::Greater => ">",
        MacroOperator::LessEq => "<=",
        MacroOperator::GreaterEq => ">=",
        MacroOperator::Ampersand => "&",
        MacroOperator::Caret => "^",
        MacroOperator::Tilde => "~",
        MacroOperator::Hash => "#",
        MacroOperator::Dollar => "$",
        MacroOperator::Assign => "=",
        MacroOperator::Comma => ",",
        MacroOperator::Underscore => "_",
        MacroOperator::SemiColon => ";",
    }
}

fn macro_capture_types(items: &[MacroPatternItem]) -> Vec<BaseType> {
    let mut types = Vec::new();
    for item in items {
        match item {
            MacroPatternItem::ParamGroup { params, .. } => {
                types.extend(params.iter().map(|param| param.type_node.clone()));
            }
            MacroPatternItem::BlockParam { param, .. }
            | MacroPatternItem::LabelParam(param)
            | MacroPatternItem::HashParam(param) => types.push(param.type_node.clone()),
            MacroPatternItem::Optional(nested) | MacroPatternItem::Group { items: nested, .. } => {
                types.extend(macro_capture_types(nested));
            }
            MacroPatternItem::Alternation(branches)
            | MacroPatternItem::TaggedAlternation { branches, .. } => {
                if let Some(branch) = branches.first() {
                    types.extend(macro_capture_types(branch));
                }
            }
            MacroPatternItem::Repetition { items: nested, .. } => {
                types.extend(macro_capture_types(nested));
            }
            MacroPatternItem::Keyword(_)
            | MacroPatternItem::UnknownTokens(_)
            | MacroPatternItem::Operator(_) => {}
        }
    }
    types
}

fn macro_classes_overlap(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let expression_overlaps = |capture: &str, other: &str| {
        capture == "capture:expr"
            && (other == "capture:ident"
                || other.starts_with("keyword:Custom")
                || other.starts_with("literal:number")
                || other.starts_with("literal:string")
                || other.starts_with("literal:bool")
                || matches!(
                    other,
                    "operator:Plus"
                        | "operator:Minus"
                        | "operator:Multiply"
                        | "operator:Ampersand"
                        | "operator:Bang"
                        | "operator:Tilde"
                )
                || other.starts_with("delimiter:("))
    };
    expression_overlaps(left, right) || expression_overlaps(right, left)
}

fn macro_witness_intersection(left: &[String], right: &[String]) -> Option<Vec<String>> {
    if left.len() != right.len() || left.is_empty() || left.len() > MACRO_CONFLICT_HORIZON {
        return None;
    }
    let mut witness = Vec::with_capacity(left.len());
    for (a, b) in left.iter().zip(right) {
        if !macro_classes_overlap(a, b) {
            return None;
        }
        let class = if a == "capture:expr" { b } else { a };
        witness.push(class.clone());
    }
    Some(witness)
}

fn format_macro_witness(witness: &[String]) -> String {
    witness.join(" ")
}

impl Parser {
    pub(crate) fn parse_macro_decl(&mut self) -> Result<Decl, String> {
        self.parse_macro_decl_inner(false, true, Vec::new())
    }

    pub(crate) fn parse_macro_decl_inner(
        &mut self,
        mut sealed: bool,
        consume_keyword: bool,
        mut attributes: Vec<Attribute>,
    ) -> Result<Decl, String> {
        let def_span = self.peek().span;
        if consume_keyword {
            self.advance(); // consume 'macro'
        }

        let mut visibility = if self.peek().kind == TokenKind::Public {
            self.advance();
            Visibility::Public
        } else {
            Visibility::Private
        };
        while self.peek().kind == TokenKind::Hash
            && self.peek_ahead(1).map(|token| &token.kind) == Some(&TokenKind::LBracket)
        {
            let attr_token = self.peek().clone();
            let attr_span = attr_token.span;
            self.advance();
            self.advance();
            let attr = self.get_identifier("Expected macro attribute")?;
            self.consume(TokenKind::RBracket, "Expected ']' after macro attribute")?;
            if attr != "sealed" && attr != "override" {
                return Err(format!(
                    "Syntax Error: unsupported macro attribute '#[{}]'",
                    attr
                ));
            }
            if attr == "sealed" {
                sealed = true;
            }
            attributes.push(Attribute {
                name: attr,
                args: Vec::new(),
                span: attr_span,
                binding: None,
            });
        }
        if attributes.iter().any(|a| a.name == "sealed") {
            sealed = true;
        }
        let name = if self.peek().kind == TokenKind::DollarSign {
            self.advance();
            let id = self.get_handle_identifier("Expected identifier after '$'")?;
            format!("${}", id)
        } else if let TokenKind::LabelName(lbl) = &self.peek().kind {
            let label = lbl.clone();
            self.advance();
            label
        } else {
            let n = self.get_handle_identifier("Expected macro name after 'macro'")?;
            if let TokenKind::LabelName(lbl) = &self.peek().kind {
                let label = lbl.clone();
                self.advance();
                label
            } else {
                n
            }
        };
        self.macro_metadata.insert(name.clone());

        let mut generics: Vec<BaseType> = Vec::new();
        if self.peek().kind == TokenKind::Less {
            self.parse_generics(&mut generics, &mut Vec::new())?;
            for g in &generics {
                if let BaseType::GenericParam(gen_name) = g {
                    self.current_generics.insert(gen_name.clone());
                }
            }
        }

        let mut params = Vec::new();
        let mut pattern = Vec::new();

        if self.peek().kind == TokenKind::Assign {
            self.advance();
        }
        let has_legacy_params = self.peek().kind == TokenKind::LParen;

        // Legacy macro signatures use a parenthesized typed parameter list.
        if self.peek().kind == TokenKind::LParen {
            self.advance();
            while !self.is_at_end() && self.peek().kind != TokenKind::RParen {
                let param = self.parse_single_param()?;
                params.push(param);
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                } else if self.peek().kind != TokenKind::RParen {
                    return Err("Expected ',' or ')' in legacy macro parameter list".to_string());
                }
            }
            self.consume(
                TokenKind::RParen,
                "Expected ')' after legacy macro parameters",
            )?;
        }

        // Loop parsing pattern elements until `->`
        while !self.is_at_end() && self.peek().kind != TokenKind::Arrow {
            if pattern.is_empty()
                && ((self.peek().kind == TokenKind::Multiply
                    && self.peek_ahead(1).map(|token| &token.kind) == Some(&TokenKind::LBracket))
                    || (self.peek().kind == TokenKind::And
                        && self.peek_ahead(1).map(|token| &token.kind)
                            == Some(&TokenKind::LBracket)))
                && !(name.starts_with('_') && name.ends_with('_'))
            {
                pattern.push(MacroPatternItem::Keyword(MacroKeyword::Custom(
                    name.clone(),
                )));
            }
            if !self.parse_macro_pattern_item(&mut pattern, &mut params, MacroDelimiter::None)? {
                break;
            }
        }

        if pattern.is_empty()
            && params.is_empty()
            && !has_legacy_params
            && !(name.starts_with('_') && name.ends_with('_'))
        {
            pattern.push(MacroPatternItem::Keyword(MacroKeyword::Custom(
                name.clone(),
            )));
        }

        let has_return_type = if self.peek().kind == TokenKind::Arrow {
            self.advance();
            if self.peek().kind == TokenKind::LBrace {
                false
            } else {
                self.parse_base_type()?;
                true
            }
        } else {
            false
        };

        let body = if self.peek().kind == TokenKind::LBrace {
            self.advance();
            let mut stmts = Vec::new();
            while !self.is_at_end() && self.peek().kind != TokenKind::RBrace {
                let start_pos = self.current;
                match self.parse_statement(ScopeType::Block)? {
                    Some(stmt) => stmts.push(stmt),
                    None => {
                        if self.current == start_pos
                            && !self.is_at_end()
                            && self.peek().kind != TokenKind::RBrace
                        {
                            self.advance();
                        }
                    }
                }
            }
            self.consume(TokenKind::RBrace, "Expected '}' to close macro body")?;
            stmts
        } else {
            match self.parse_statement(ScopeType::Block)? {
                Some(stmt) => vec![stmt],
                None => vec![],
            }
        };

        if has_return_type && macro_has_value_return(&body) {
            return Err(
                "Syntax Error: macros emit syntax with `return in { ... }`; function-style macro return types are not supported"
                    .to_string(),
            );
        }

        if self.peek().kind == TokenKind::SemiColon {
            self.advance();
        }

        for g in &generics {
            if let BaseType::GenericParam(gen_name) = g {
                self.current_generics.remove(gen_name);
            }
        }

        let decl_id: Option<MacroDeclId> = self
            .current_source_file
            .clone()
            .map(|path| (path, def_span.lo, def_span.hi));
        let decl = Decl::MacroDecl {
            attributes,
            visibility: std::mem::replace(&mut visibility, Visibility::Private),
            name,
            generics,
            params,
            pattern,
            body,
            sealed,
            span: def_span,
        };
        self.validate_macro_definition_with_id(&decl, decl_id.as_ref())?;
        self.last_macro_decl_id = decl_id.clone();
        self.push_macro_pattern_with_id(decl.clone(), decl_id);
        Ok(decl)
    }

    /// Parses a single macro pattern item (param group, keyword, operator,
    /// label/hash param, block param, brace group, or repetition).
    fn tagged_alternation_ahead(&self) -> bool {
        if self.peek().kind != TokenKind::LBracket
            || !matches!(
                self.peek_ahead(1).map(|token| &token.kind),
                Some(TokenKind::Identifier(_))
            )
            || self.peek_ahead(2).map(|token| &token.kind) != Some(&TokenKind::Colon)
        {
            return false;
        }

        let mut depth = 1usize;
        let mut has_top_level_pipe = false;
        for token in self.tokens.iter().skip(self.current + 1) {
            match token.kind {
                TokenKind::LBracket => depth += 1,
                TokenKind::RBracket => {
                    depth -= 1;
                    if depth == 0 {
                        return has_top_level_pipe;
                    }
                }
                TokenKind::Pipe if depth == 1 => has_top_level_pipe = true,
                TokenKind::EOF => return false,
                _ => {}
            }
        }
        false
    }

    fn optional_pattern_group_ahead(&self) -> bool {
        if self.peek().kind != TokenKind::LBracket
            || self.peek_ahead(1).map(|token| &token.kind) != Some(&TokenKind::Ampersand)
        {
            return false;
        }

        let mut depth = 1usize;
        for (offset, token) in self.tokens.iter().enumerate().skip(self.current + 1) {
            match token.kind {
                TokenKind::LBracket => depth += 1,
                TokenKind::RBracket => {
                    depth -= 1;
                    if depth == 0 {
                        return self
                            .tokens
                            .get(offset + 1)
                            .is_some_and(|next| next.kind == TokenKind::Question);
                    }
                }
                TokenKind::EOF => return false,
                _ => {}
            }
        }
        false
    }

    fn parse_tagged_alternation(
        &mut self,
        pattern: &mut Vec<MacroPatternItem>,
        params: &mut Vec<Param>,
        group_delim: MacroDelimiter,
    ) -> Result<(), String> {
        self.advance();
        let tag_name = self.get_identifier("Expected tag name in macro alternation")?;
        self.consume(TokenKind::Colon, "Expected ':' after macro alternation tag")?;
        let tag = Param {
            name: tag_name,
            type_node: BaseType::Unknown,
            default_value: None,
            is_variadic: false,
        };
        let mut branches = Vec::new();
        let mut branch_params = Vec::new();

        loop {
            let mut branch = Vec::new();
            let mut captures = Vec::new();
            while !self.is_at_end()
                && self.peek().kind != TokenKind::Pipe
                && self.peek().kind != TokenKind::RBracket
            {
                if !self.parse_macro_pattern_item(
                    &mut branch,
                    &mut captures,
                    group_delim.clone(),
                )? {
                    return Err(
                        "Syntax Error: expected a pattern item in tagged alternation".to_string(),
                    );
                }
            }
            if branch.is_empty() {
                return Err("Syntax Error: tagged alternation branches cannot be empty".to_string());
            }
            let has_capture_group = branch
                .iter()
                .any(|item| matches!(item, MacroPatternItem::ParamGroup { .. }));
            let has_flat_operator = branch
                .iter()
                .any(|item| matches!(item, MacroPatternItem::Operator(_)));
            if has_capture_group && has_flat_operator {
                return Err(
                    "Syntax Error: a tagged alternation branch cannot mix captures with flat '&[...]' literals"
                        .to_string(),
                );
            }
            branches.push(branch);
            branch_params.push(captures);

            if self.peek().kind == TokenKind::Pipe {
                self.advance();
                continue;
            }
            break;
        }

        self.consume(TokenKind::RBracket, "Expected ']' after tagged alternation")?;
        if branches.len() < 2 {
            return Err(
                "Syntax Error: tagged alternation requires at least two branches".to_string(),
            );
        }

        let mut seen_names = std::collections::HashSet::new();
        seen_names.insert(tag.name.clone());
        params.push(tag.clone());
        for branch in branch_params {
            for param in branch {
                if seen_names.insert(param.name.clone()) {
                    params.push(param);
                }
            }
        }
        pattern.push(MacroPatternItem::TaggedAlternation { tag, branches });
        Ok(())
    }

    /// Returns `Ok(true)` when an item was consumed, `Ok(false)` when the
    /// current token does not start a pattern item.
    pub(crate) fn parse_macro_pattern_item(
        &mut self,
        pattern: &mut Vec<MacroPatternItem>,
        params: &mut Vec<Param>,
        group_delim: MacroDelimiter,
    ) -> Result<bool, String> {
        if self.macro_pattern_parse_depth >= MAX_MACRO_MATCH_BACKTRACKING {
            return Err(Self::macro_match_limit_message());
        }
        self.macro_pattern_parse_depth += 1;
        let result = self.parse_macro_pattern_item_inner(pattern, params, group_delim);
        self.macro_pattern_parse_depth -= 1;
        result
    }

    fn parse_macro_pattern_item_inner(
        &mut self,
        pattern: &mut Vec<MacroPatternItem>,
        params: &mut Vec<Param>,
        group_delim: MacroDelimiter,
    ) -> Result<bool, String> {
        if self.tagged_alternation_ahead() {
            self.parse_tagged_alternation(pattern, params, group_delim)?;
        } else if self.optional_pattern_group_ahead() {
            self.advance();
            let mut optional_items = Vec::new();
            let mut optional_params = Vec::new();
            while !self.is_at_end() && self.peek().kind != TokenKind::RBracket {
                if !self.parse_macro_pattern_item(
                    &mut optional_items,
                    &mut optional_params,
                    group_delim.clone(),
                )? {
                    return Err(
                        "Syntax Error: expected a pattern item in optional group".to_string()
                    );
                }
            }
            self.consume(
                TokenKind::RBracket,
                "Expected ']' after optional macro pattern group",
            )?;
            self.consume(
                TokenKind::Question,
                "Expected '?' after optional macro pattern group",
            )?;
            params.extend(optional_params);
            pattern.push(MacroPatternItem::Optional(optional_items));
        } else if self.peek().kind == TokenKind::And
            && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::LBracket)
        {
            self.advance(); // consume '&&'
            self.advance(); // consume '['
            let mut unknown_tokens = Vec::new();
            while let TokenKind::Unknown { text, .. } = &self.peek().kind {
                unknown_tokens.push(text.clone());
                self.advance();
            }
            if unknown_tokens.is_empty() {
                return Err(
                    "Syntax Error: '&&[...]' must contain at least one foreign token".to_string(),
                );
            }
            self.consume(
                TokenKind::RBracket,
                "Expected ']' after unknown-token pattern",
            )?;
            pattern.push(MacroPatternItem::UnknownTokens(unknown_tokens));
        } else if self.peek().kind == TokenKind::At
            && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::LBracket)
        {
            self.advance(); // consume '@'
            self.advance(); // consume '['
            let p = self.parse_single_param()?;
            self.consume(TokenKind::RBracket, "Expected ']' after @[param]")?;
            pattern.push(MacroPatternItem::LabelParam(p.clone()));
            params.push(p);
        } else if self.peek().kind == TokenKind::Hash
            && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::LBracket)
        {
            self.advance(); // consume '#'
            self.advance(); // consume '['
            let p = self.parse_single_param()?;
            self.consume(TokenKind::RBracket, "Expected ']' after #[param]")?;
            pattern.push(MacroPatternItem::HashParam(p.clone()));
            params.push(p);
        } else if self.peek().kind == TokenKind::Multiply
            && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::LBracket)
        {
            if pattern.is_empty() {
                return Err(
                    "Syntax Error: unanchored wildcard macro head '*[...]' is not allowed; anchor the pattern first"
                        .to_string(),
                );
            }
            self.advance(); // consume '*'
            self.advance(); // consume '['
            let mut group_params = Vec::new();
            while !self.is_at_end() && self.peek().kind != TokenKind::RBracket {
                let p = self.parse_single_param()?;
                if matches!(&p.type_node, BaseType::Block { .. } | BaseType::Object) {
                    return Err(format!(
                        "Syntax Error: block or object not allowed in non-delimiter parameter '{}'. You must use a delimiter instead.",
                        p.name
                    ));
                }
                group_params.push(p.clone());
                params.push(p);
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                }
            }
            self.consume(TokenKind::RBracket, "Expected ']' after *[...]")?;
            pattern.push(MacroPatternItem::ParamGroup {
                delimiter: MacroDelimiter::UniversalAny,
                params: group_params,
            });
        } else if self.peek().kind == TokenKind::Caret
            && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::LBracket)
        {
            return Err(
                "Syntax Error: bare '^[...]' requires a preceding exclusion delimiter array `[[...], ^[...]]`"
                    .to_string(),
            );
            #[allow(unreachable_code)]
            {
                self.advance(); // consume '^'
                self.advance(); // consume '['
                let mut group_params = Vec::new();
                while !self.is_at_end() && self.peek().kind != TokenKind::RBracket {
                    let p = self.parse_single_param()?;
                    group_params.push(p.clone());
                    params.push(p);
                    if self.peek().kind == TokenKind::Comma {
                        self.advance();
                    }
                }
                self.consume(TokenKind::RBracket, "Expected ']' after ^[...]")?;
                pattern.push(MacroPatternItem::ParamGroup {
                    delimiter: MacroDelimiter::BracketedAny,
                    params: group_params,
                });
            }
        } else if self.peek().kind == TokenKind::Ampersand {
            self.advance(); // consume '&'
            if self.peek().kind == TokenKind::LBracket {
                if self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::At)
                    && self.peek_ahead(2).map(|t| &t.kind) == Some(&TokenKind::RBracket)
                {
                    return Err("Syntax Error: '&[@]' followed by an identifier is forbidden; '@' is reserved for @label constructs".to_string());
                }
                self.advance(); // consume '['
                let operator_start = pattern.len();
                while !self.is_at_end() && self.peek().kind != TokenKind::RBracket {
                    let tok = self.advance();
                    if let Some(op) = MacroOperator::from_token_kind(&tok.kind) {
                        pattern.push(MacroPatternItem::Operator(op));
                    } else {
                        return Err(format!(
                            "Syntax Error: Unsupported operator in macro pattern &[...]: {:?}",
                            tok.kind
                        ));
                    }
                }
                self.consume(
                    TokenKind::RBracket,
                    "Expected ']' after operator in macro pattern",
                )?;
                if self.peek().kind == TokenKind::Question {
                    self.advance();
                    let optional_items = pattern.drain(operator_start..).collect();
                    pattern.push(MacroPatternItem::Optional(optional_items));
                }
            } else if let Some(kw) = MacroKeyword::from_token_kind(&self.peek().kind) {
                self.advance();
                pattern.push(MacroPatternItem::Keyword(kw));
            } else {
                return Err(format!(
                    "Syntax Error: Unexpected token after '&' in macro pattern: {:?}",
                    self.peek().kind
                ));
            }
        } else if self.peek().kind == TokenKind::DotDotDot {
            // Repetition group: `...[ ... ]`, `...( ... )`, `...{ ... }`, `...< ... >`
            self.advance(); // consume '...'
            let (rep_delim, close_tok) = match self.peek().kind {
                TokenKind::LBracket => (MacroDelimiter::Bracket, Some(TokenKind::RBracket)),
                TokenKind::LParen => (MacroDelimiter::Paren, Some(TokenKind::RParen)),
                TokenKind::LBrace => (MacroDelimiter::Brace, Some(TokenKind::RBrace)),
                TokenKind::Less => (MacroDelimiter::Angle, Some(TokenKind::Greater)),
                _ => (MacroDelimiter::None, None),
            };
            if close_tok.is_some() {
                self.advance(); // consume opening delimiter
            }
            let mut rep_items = Vec::new();
            while !self.is_at_end() {
                if let Some(ref close) = close_tok {
                    if self.peek().kind == *close {
                        break;
                    }
                } else if self.peek().kind == TokenKind::RBracket {
                    break;
                }
                if !self.parse_macro_pattern_item(&mut rep_items, params, rep_delim.clone())? {
                    break;
                }
            }
            if let Some(close) = close_tok {
                self.consume(
                    close,
                    "Expected closing delimiter after '...' repetition group",
                )?;
            }
            let mut min = 1;
            let optional_zero_or_more = self.peek().kind == TokenKind::Question;
            if optional_zero_or_more {
                self.advance();
                min = 0;
            }
            pattern.push(MacroPatternItem::Repetition {
                delimiter: rep_delim,
                items: rep_items,
                min,
            });
        } else if self.peek().kind == TokenKind::LBrace {
            // Brace-delimited pattern group: `{body : block}` or `{ ...[ ... ] }`
            self.advance(); // consume '{'
            let mut inner_pattern = Vec::new();
            let mut inner_params = Vec::new();
            while !self.is_at_end() && self.peek().kind != TokenKind::RBrace {
                if !self.parse_macro_pattern_item(
                    &mut inner_pattern,
                    &mut inner_params,
                    MacroDelimiter::Brace,
                )? {
                    break;
                }
            }
            self.consume(
                TokenKind::RBrace,
                "Expected '}' after brace macro pattern group",
            )?;
            let is_single_param_group = inner_pattern.len() == 1
                && matches!(inner_pattern[0], MacroPatternItem::ParamGroup { .. });
            if is_single_param_group {
                pattern.extend(inner_pattern);
            } else {
                pattern.push(MacroPatternItem::Group {
                    delimiter: MacroDelimiter::Brace,
                    items: inner_pattern,
                });
            }
            params.extend(inner_params);
        } else if self.peek().kind == TokenKind::LParen {
            // Explicit `;` terminator before `->`: call site must end with `;`
            self.advance(); // consume ';'
            pattern.push(MacroPatternItem::Operator(MacroOperator::SemiColon));
        } else if let TokenKind::Identifier(_) = self.peek().kind {
            if self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::Colon) {
                // Bare parameter inside a brace/repetition group: `{body : block}`
                let p = self.parse_single_param()?;
                pattern.push(MacroPatternItem::ParamGroup {
                    delimiter: group_delim,
                    params: vec![p.clone()],
                });
                params.push(p);
            } else {
                return Err(format!(
                    "Syntax Error: literal macro pattern token '{:?}' must be prefixed with '&'",
                    self.peek().kind
                ));
            }
        } else if let Some(kw) = MacroKeyword::from_token_kind(&self.peek().kind) {
            let _ = kw;
            return Err(format!(
                "Syntax Error: literal macro pattern token '{:?}' must be prefixed with '&'",
                self.peek().kind
            ));
        } else if matches!(
            self.peek().kind,
            TokenKind::TemplateText(_) | TokenKind::TokenStream(_)
        ) {
            let text = match self.peek().kind.clone() {
                TokenKind::TemplateText(text) => text,
                TokenKind::TokenStream(stream) => stream.as_str(),
                _ => unreachable!(),
            };
            self.advance(); // consume the balanced #{...} macro parameter signature
            let sub_tokens = Scanner::scan_all(&text);
            let mut sub_parser = Parser::new_with_aliases(sub_tokens, self.type_aliases.clone());
            let p = sub_parser.parse_single_param()?;
            let kind = MacroBlockKind::HashBrace;
            pattern.push(MacroPatternItem::BlockParam {
                kind,
                param: p.clone(),
            });
            params.push(p);
        } else if self.peek().kind == TokenKind::LParen
            && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::Pipe)
        {
            let checkpoint = self.current;
            self.advance();
            let mut branches = Vec::new();
            let mut branch = Vec::new();
            let mut branch_params = Vec::new();
            loop {
                if matches!(self.peek().kind, TokenKind::Pipe | TokenKind::RParen) {
                    branches.push(std::mem::take(&mut branch));
                    if self.peek().kind == TokenKind::RParen {
                        self.advance();
                        break;
                    }
                    self.advance();
                    continue;
                }
                if !self.parse_macro_pattern_item(
                    &mut branch,
                    &mut branch_params,
                    group_delim.clone(),
                )? {
                    self.current = checkpoint;
                    return Ok(false);
                }
            }
            if branches.len() < 2 {
                self.current = checkpoint;
                return Ok(false);
            }
            params.extend(branch_params);
            pattern.push(MacroPatternItem::Alternation(branches));
        } else if MacroOperator::from_token_kind(&self.peek().kind).is_some() {
            return Err(format!(
                "Syntax Error: literal macro pattern token '{:?}' must be prefixed with '&'",
                self.peek().kind
            ));
        } else if self.peek().kind == TokenKind::LBracket {
            self.advance(); // consume outer '['
            // Check if this is an exclusion list: [[{}, ...] ^ [params]]
            let is_exclusion = if self.peek().kind == TokenKind::LBracket {
                let mut is_excl = false;
                let mut look = 1;
                let mut depth = 1;
                while let Some(tok) = self.peek_ahead(look) {
                    if tok.kind == TokenKind::LBracket {
                        depth += 1;
                    } else if tok.kind == TokenKind::RBracket {
                        depth -= 1;
                        if depth == 0 {
                            if self.peek_ahead(look + 1).map(|t| &t.kind) == Some(&TokenKind::Caret)
                            {
                                is_excl = true;
                            }
                            break;
                        }
                    }
                    look += 1;
                }
                is_excl
            } else {
                false
            };

            if is_exclusion {
                self.advance(); // consume inner '['
                let mut excluded = Vec::new();
                while !self.is_at_end() && self.peek().kind != TokenKind::RBracket {
                    if self.peek().kind == TokenKind::LBrace
                        && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::RBrace)
                    {
                        self.advance();
                        self.advance();
                        excluded.push(MacroDelimiter::Brace);
                    } else if self.peek().kind == TokenKind::LBracket
                        && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::RBracket)
                    {
                        self.advance();
                        self.advance();
                        excluded.push(MacroDelimiter::Bracket);
                    } else if self.peek().kind == TokenKind::LParen
                        && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::RParen)
                    {
                        self.advance();
                        self.advance();
                        excluded.push(MacroDelimiter::Paren);
                    } else if self.peek().kind == TokenKind::Less
                        && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::Greater)
                    {
                        self.advance();
                        self.advance();
                        excluded.push(MacroDelimiter::Angle);
                    } else if self.peek().kind == TokenKind::Comma {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.consume(
                    TokenKind::RBracket,
                    "Expected ']' after excluded delimiter list",
                )?;
                self.consume(
                    TokenKind::Caret,
                    "Expected '^' after excluded delimiter array",
                )?;
                self.consume(
                    TokenKind::LBracket,
                    "Expected '[' for parameter list in exclusion pattern",
                )?;
                let mut group_params = Vec::new();
                while !self.is_at_end() && self.peek().kind != TokenKind::RBracket {
                    let p = self.parse_single_param()?;
                    group_params.push(p.clone());
                    params.push(p);
                    if self.peek().kind == TokenKind::Comma {
                        self.advance();
                    }
                }
                self.consume(TokenKind::RBracket, "Expected ']' after parameter list")?;
                self.consume(
                    TokenKind::RBracket,
                    "Expected outer ']' to close exclusion definition",
                )?;
                pattern.push(MacroPatternItem::ParamGroup {
                    delimiter: MacroDelimiter::Excluded(excluded),
                    params: group_params,
                });
            } else {
                let delimiter = match self.peek().kind {
                    TokenKind::LBracket => {
                        self.advance();
                        MacroDelimiter::Bracket
                    }
                    TokenKind::LBrace => {
                        self.advance();
                        MacroDelimiter::Brace
                    }
                    TokenKind::LParen => {
                        self.advance();
                        MacroDelimiter::Paren
                    }
                    TokenKind::Less => {
                        self.advance();
                        MacroDelimiter::Angle
                    }
                    TokenKind::Pipe => {
                        self.advance();
                        MacroDelimiter::Pipe
                    }
                    _ => MacroDelimiter::None,
                };
                let mut group_params = Vec::new();
                let close_token = match &delimiter {
                    MacroDelimiter::Bracket => Some(TokenKind::RBracket),
                    MacroDelimiter::Brace => Some(TokenKind::RBrace),
                    MacroDelimiter::Paren => Some(TokenKind::RParen),
                    MacroDelimiter::Angle => Some(TokenKind::Greater),
                    MacroDelimiter::Pipe => Some(TokenKind::Pipe),
                    _ => None,
                };

                let stop_condition = |k: &TokenKind| {
                    if let Some(ref close) = close_token {
                        k == close
                    } else {
                        k == &TokenKind::RBracket
                    }
                };

                while !self.is_at_end() && !stop_condition(&self.peek().kind) {
                    let p = self.parse_single_param()?;
                    if delimiter == MacroDelimiter::None {
                        if matches!(&p.type_node, BaseType::Object) {
                            return Err(format!(
                                "Syntax Error: object not allowed in non-delimiter parameter '{}'. You must use a delimiter instead.",
                                p.name
                            ));
                        }
                    }
                    group_params.push(p.clone());
                    params.push(p);
                    if self.peek().kind == TokenKind::Comma {
                        self.advance();
                    }
                }

                if let Some(close) = close_token {
                    self.consume(close, "Expected closing delimiter for parameter group")?;
                }
                self.consume(
                    TokenKind::RBracket,
                    "Expected ']' to close macro parameter definition",
                )?;

                if self.peek().kind == TokenKind::Question {
                    self.advance();
                    pattern.push(MacroPatternItem::Optional(vec![
                        MacroPatternItem::ParamGroup {
                            delimiter,
                            params: group_params.clone(),
                        },
                    ]));
                } else {
                    pattern.push(MacroPatternItem::ParamGroup {
                        delimiter,
                        params: group_params,
                    });
                }
            }
        } else if self.peek().kind == TokenKind::LParen {
            self.advance(); // consume '('
            let mut group_params = Vec::new();
            while !self.is_at_end() && self.peek().kind != TokenKind::RParen {
                let p = self.parse_single_param()?;
                group_params.push(p.clone());
                params.push(p);
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                }
            }
            self.consume(TokenKind::RParen, "Expected ')' after parameter list")?;
            pattern.push(MacroPatternItem::ParamGroup {
                delimiter: MacroDelimiter::Paren,
                params: group_params,
            });
        } else if self.peek().kind == TokenKind::Pipe {
            self.advance(); // consume '|'
            let mut group_params = Vec::new();
            while !self.is_at_end() && self.peek().kind != TokenKind::Pipe {
                let p = self.parse_single_param()?;
                group_params.push(p.clone());
                params.push(p);
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                }
            }
            self.consume(TokenKind::Pipe, "Expected '|' after pipe parameters")?;
            pattern.push(MacroPatternItem::ParamGroup {
                delimiter: MacroDelimiter::Pipe,
                params: group_params,
            });
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    pub(crate) fn validate_macro_definition_with_id(
        &self,
        decl: &Decl,
        decl_id: Option<&MacroDeclId>,
    ) -> Result<(), String> {
        let Decl::MacroDecl {
            name,
            pattern,
            sealed,
            attributes,
            span,
            ..
        } = decl
        else {
            return Ok(());
        };
        let allow_override = attributes.iter().any(|a| a.name == "override");
        if pattern.first().is_some_and(|item| {
            matches!(
                item,
                MacroPatternItem::Keyword(
                    MacroKeyword::If
                        | MacroKeyword::For
                        | MacroKeyword::Return
                        | MacroKeyword::Define
                )
            )
        }) {
            let keyword = match pattern.first().unwrap() {
                MacroPatternItem::Keyword(MacroKeyword::If) => "if",
                MacroPatternItem::Keyword(MacroKeyword::For) => "for",
                MacroPatternItem::Keyword(MacroKeyword::Define) => "define",
                _ => "return",
            };
            let collides = match keyword {
                "if" => {
                    let condition = pattern.get(1).is_some_and(|item| {
                        matches!(
                            item,
                            MacroPatternItem::ParamGroup {
                                delimiter: MacroDelimiter::Paren,
                                ..
                            }
                        )
                    });
                    let body = pattern.get(2).is_some_and(|item| {
                        matches!(
                            item,
                            MacroPatternItem::Group {
                                delimiter: MacroDelimiter::Brace,
                                ..
                            } | MacroPatternItem::ParamGroup {
                                delimiter: MacroDelimiter::Brace,
                                ..
                            }
                        )
                    });
                    condition && body
                }
                "for" => {
                    let identifier = pattern.get(1).is_some_and(|item| {
                        matches!(item, MacroPatternItem::ParamGroup { delimiter: MacroDelimiter::None, params } if params.len() == 1 && matches!(params[0].type_node, BaseType::Identifier))
                    });
                    let in_keyword = pattern.get(2).is_some_and(|item| {
                        matches!(item, MacroPatternItem::Keyword(MacroKeyword::In))
                    });
                    let expression = pattern.get(3).is_some_and(|item| {
                        matches!(
                            item,
                            MacroPatternItem::ParamGroup {
                                delimiter: MacroDelimiter::None,
                                ..
                            }
                        )
                    });
                    let body = pattern.get(4).is_some_and(|item| {
                        matches!(
                            item,
                            MacroPatternItem::Group {
                                delimiter: MacroDelimiter::Brace,
                                ..
                            } | MacroPatternItem::ParamGroup {
                                delimiter: MacroDelimiter::Brace,
                                ..
                            }
                        )
                    });
                    identifier && in_keyword && expression && body
                }
                "return" | "define" => true,
                _ => false,
            };
            if collides {
                return Err(format!(
                    "Macro definition '{}' collides with core '{}' statement syntax",
                    name, keyword
                ));
            }
        }
        let signature = format!("{}:{:?}", name, pattern);
        for (index, existing) in self.macro_patterns.iter().enumerate() {
            // Re-registering the exact same declaration from the same source
            // file is module-identity deduplication, not a collision.
            if let Some(id) = decl_id
                && self
                    .macro_decl_ids
                    .get(index)
                    .and_then(|existing_id| existing_id.as_ref())
                    == Some(id)
            {
                continue;
            }
            if let Decl::MacroDecl {
                name: other,
                pattern: other_pattern,
                sealed: other_sealed,
                ..
            } = existing
            {
                if name == other && *other_sealed {
                    return Err(format!("Cannot override sealed macro '{}'", other));
                }
                if name == other && *other_sealed && pattern != other_pattern {
                    return Err(format!("Cannot overload sealed macro '{}'", other));
                }
                if name == other && pattern == other_pattern && !allow_override {
                    return Err(format!(
                        "Duplicate macro definition '{}'; add #[override] to replace it",
                        name
                    ));
                }
                if pattern == other_pattern && name != other && (*other_sealed || *sealed) {
                    if *other_sealed {
                        return Err(format!("Cannot overload sealed macro '{}'", other));
                    }
                    return Err(format!(
                        "Cannot seal '{}' because an identical macro signature already exists",
                        name
                    ));
                }
                if pattern == other_pattern
                    && name == other
                    && (*other_sealed || *sealed)
                    && !allow_override
                {
                    return Err(format!(
                        "Ambiguous duplicate sealed macro signature: {}",
                        signature
                    ));
                }
                if *sealed && pattern != other_pattern && name == other && *other_sealed {
                    return Err(format!("Cannot overload sealed macro '{}'", other));
                }
            }
        }

        if !sealed && !allow_override {
            let witnesses = macro_definition_witnesses(name, pattern);
            let capture_types = macro_capture_types(pattern);
            for (index, existing) in self.macro_patterns.iter().enumerate() {
                if decl_id.is_some()
                    && self
                        .macro_decl_ids
                        .get(index)
                        .and_then(|existing_id| existing_id.as_ref())
                        == decl_id
                {
                    continue;
                }
                let Decl::MacroDecl {
                    name: other_name,
                    pattern: other_pattern,
                    sealed: other_sealed,
                    attributes: other_attributes,
                    span: other_span,
                    ..
                } = existing
                else {
                    continue;
                };
                if *other_sealed
                    || other_attributes
                        .iter()
                        .any(|attribute| attribute.name == "override")
                    || Self::pattern_specificity(pattern)
                        != Self::pattern_specificity(other_pattern)
                {
                    continue;
                }

                let other_witnesses = macro_definition_witnesses(other_name, other_pattern);
                let witness = witnesses.iter().find_map(|left| {
                    other_witnesses
                        .iter()
                        .find_map(|right| macro_witness_intersection(left, right))
                });
                let Some(witness) = witness else {
                    continue;
                };

                let same_syntax_shape = witnesses == other_witnesses;
                let other_capture_types = macro_capture_types(other_pattern);
                let distinct_typed_signatures = same_syntax_shape
                    && capture_types.len() == other_capture_types.len()
                    && capture_types != other_capture_types
                    && capture_types.iter().chain(&other_capture_types).all(|ty| {
                        !matches!(
                            ty,
                            BaseType::Unknown | BaseType::Identifier | BaseType::GenericParam(_)
                        )
                    });
                if distinct_typed_signatures {
                    continue;
                }

                let current_location = decl_id
                    .map(|(path, _, _)| path.display().to_string())
                    .or_else(|| {
                        self.current_source_file
                            .as_ref()
                            .map(|path| path.display().to_string())
                    })
                    .unwrap_or_else(|| format!("file#{}", span.file.0));
                let other_location = self
                    .macro_decl_ids
                    .get(index)
                    .and_then(|id| id.as_ref())
                    .map(|(path, _, _)| path.display().to_string())
                    .unwrap_or_else(|| format!("file#{}", other_span.file.0));
                return Err(format!(
                    "Macro conflict: '{}' at {} bytes {}..{} overlaps '{}' at {} bytes {}..{}; witness token classes [{}] (horizon k={})",
                    name,
                    current_location,
                    span.lo,
                    span.hi,
                    other_name,
                    other_location,
                    other_span.lo,
                    other_span.hi,
                    format_macro_witness(&witness),
                    MACRO_CONFLICT_HORIZON
                ));
            }
        }
        Ok(())
    }

    /// True when the current token is an identifier that resolves to a
    /// registered macro (by name or custom keyword), so statement-level
    /// dispatch should treat it as a macro call rather than a declaration.
    pub(crate) fn is_macro_call_start(&self) -> bool {
        if let TokenKind::Identifier(name) = &self.peek().kind {
            return self.macro_call_signature(name).is_some();
        }
        false
    }

    /// True when an identifier-led macro (pattern starts with `[param : ident]`
    /// followed by more pattern items) is registered and the upcoming token is
    /// `ident { ... }`, so the construct may be a pattern-matched macro call
    /// rather than a block declaration or struct literal. No delimiter content
    /// is inspected here: the general pattern matcher performs the real
    /// match (with checkpoint restore) and standard constructs fall back
    /// cleanly when no macro signature matches.
    pub(crate) fn is_ident_led_macro_call_ahead(&self) -> bool {
        // The candidate macro-call body is either the current token (postfix
        // context, lhs already parsed) or the token right after a leading
        // identifier (statement context).
        let shape_ok = self.peek().kind == TokenKind::LBrace
            || (matches!(self.peek().kind, TokenKind::Identifier(_))
                && self.peek_ahead(1).map(|t| &t.kind) == Some(&TokenKind::LBrace));
        if !shape_ok {
            return false;
        }
        self.macro_patterns.iter().any(|d| {
            if let Decl::MacroDecl { pattern, .. } = d {
                matches!(
                    pattern.first(),
                    Some(MacroPatternItem::ParamGroup {
                        delimiter: MacroDelimiter::None,
                        params
                    }) if params.len() == 1
                        && matches!(params[0].type_node, BaseType::Identifier)
                ) && pattern.len() > 1
            } else {
                false
            }
        })
    }

    fn reset_macro_match_state(&mut self) {
        self.macro_match_steps = 0;
        self.macro_match_depth = 0;
        self.macro_match_limit_exceeded = false;
        self.macro_match_commit_depth = 0;
        self.macro_match_commit_labels.clear();
        self.macro_match_failure = None;
    }

    fn snapshot_macro_match_state(&self) -> MacroMatchState {
        MacroMatchState {
            steps: self.macro_match_steps,
            depth: self.macro_match_depth,
            limit_exceeded: self.macro_match_limit_exceeded,
            commit_depth: self.macro_match_commit_depth,
            commit_labels: self.macro_match_commit_labels.clone(),
            failure: self.macro_match_failure.clone(),
        }
    }

    fn restore_macro_match_state(&mut self, state: MacroMatchState) {
        self.macro_match_steps = state.steps;
        self.macro_match_depth = state.depth;
        self.macro_match_limit_exceeded = state.limit_exceeded;
        self.macro_match_commit_depth = state.commit_depth;
        self.macro_match_commit_labels = state.commit_labels;
        self.macro_match_failure = state.failure;
    }

    fn macro_match_step(&mut self) -> bool {
        if self.macro_match_steps >= MAX_MACRO_MATCH_BACKTRACKING {
            self.macro_match_limit_exceeded = true;
            return false;
        }
        self.macro_match_steps += 1;
        true
    }

    fn macro_pattern_failure(&mut self, item: &MacroPatternItem) {
        if self.macro_match_commit_depth == 0 {
            return;
        }
        let position = self.current;
        if self
            .macro_match_failure
            .as_ref()
            .is_some_and(|(furthest, _)| *furthest > position)
        {
            return;
        }
        let expected = match item {
            MacroPatternItem::ParamGroup { params, .. }
                if params
                    .iter()
                    .any(|param| matches!(param.type_node, BaseType::Block { .. })) =>
            {
                "block".to_string()
            }
            MacroPatternItem::BlockParam { .. } => "block".to_string(),
            MacroPatternItem::ParamGroup { .. } => "expression".to_string(),
            MacroPatternItem::Keyword(keyword) => {
                format!("literal token for '&{}'", macro_keyword_spelling(keyword))
            }
            MacroPatternItem::Operator(operator) => {
                format!("literal token for '&{}'", macro_operator_spelling(operator))
            }
            MacroPatternItem::UnknownTokens(tokens) => format!(
                "foreign token '{}'",
                tokens.first().map(String::as_str).unwrap_or("<unknown>")
            ),
            _ => "pattern item".to_string(),
        };
        let token = self.tokens.get(position).unwrap_or_else(|| self.peek());
        let branch = self
            .macro_match_commit_labels
            .last()
            .map(String::as_str)
            .unwrap_or("literal-led branch");
        self.macro_match_failure = Some((
            position,
            format!(
                "Macro pattern branch matched {} but expected {} at line {}, column {}",
                branch, expected, token.line, token.column
            ),
        ));
    }

    fn match_committed_pattern(
        &mut self,
        items: &[MacroPatternItem],
        bindings: &mut Vec<(String, Expr)>,
    ) -> bool {
        let committed_item = items.first().filter(|first| {
            matches!(
                first,
                MacroPatternItem::Keyword(_)
                    | MacroPatternItem::Operator(_)
                    | MacroPatternItem::UnknownTokens(_)
            ) && self.pattern_item_matches_at(first)
        });
        if let Some(item) = committed_item {
            if !self.macro_match_step() {
                return false;
            }
            let label = match item {
                MacroPatternItem::Keyword(keyword) => {
                    format!("'&{}'", macro_keyword_spelling(keyword))
                }
                MacroPatternItem::Operator(operator) => {
                    format!("'&{}'", macro_operator_spelling(operator))
                }
                MacroPatternItem::UnknownTokens(tokens) => format!(
                    "'{}'",
                    tokens.first().map(String::as_str).unwrap_or("<unknown>")
                ),
                _ => unreachable!(),
            };
            self.macro_match_commit_depth += 1;
            self.macro_match_commit_labels.push(label);
        }
        let matched = self.match_pattern_items(items, bindings);
        if committed_item.is_some() {
            self.macro_match_commit_depth -= 1;
            self.macro_match_commit_labels.pop();
        }
        matched
    }

    fn macro_match_limit_message() -> String {
        format!(
            "Macro pattern matching exceeded backtracking limit ({})",
            MAX_MACRO_MATCH_BACKTRACKING
        )
    }

    /// Attempts to match an identifier-led macro pattern at the call site.
    /// `lhs` is the already-parsed leading identifier expression, bound to the
    /// first `[param : ident]` pattern parameter. On success returns an
    /// `Expr::MacroCall` whose args align with the macro's flat parameter list
    /// (repetition captures are bound as `Expr::ArrayLiteral`). When several
    /// patterns match, the most specific wins; distinct non-sealed ties are
    /// reported as ambiguity errors.
    pub(crate) fn try_match_ident_led_macro(&mut self, lhs: &Expr) -> Result<Option<Expr>, String> {
        let parent_state = self.snapshot_macro_match_state();
        let nested = parent_state.depth > 0 || parent_state.commit_depth > 0;
        if nested {
            self.reset_macro_match_state();
        }
        let result = self.try_match_ident_led_macro_inner(lhs);
        if nested {
            self.restore_macro_match_state(parent_state);
        }
        result
    }

    fn try_match_ident_led_macro_inner(&mut self, lhs: &Expr) -> Result<Option<Expr>, String> {
        if !matches!(lhs, Expr::Identifier(_)) {
            return Ok(None);
        }
        let mut best: Option<MatchedMacro> = None;
        let mut tied: Vec<String> = Vec::new();
        let mut deepest_failure: Option<(usize, u32, String)> = None;
        for (name, params, pattern, sealed) in self.macro_pattern_candidates() {
            let Some(MacroPatternItem::ParamGroup {
                delimiter: MacroDelimiter::None,
                params: first_params,
            }) = pattern.first()
            else {
                continue;
            };
            if first_params.len() != 1 || !matches!(first_params[0].type_node, BaseType::Identifier)
            {
                continue;
            }
            let checkpoint = self.current;
            let mut bindings: Vec<(String, Expr)> =
                vec![(first_params[0].name.clone(), lhs.clone())];
            self.reset_macro_match_state();
            let matched = self.match_pattern_items(&pattern[1..], &mut bindings);
            if self.macro_match_limit_exceeded {
                self.current = checkpoint;
                return Err(Self::macro_match_limit_message());
            }
            let score = Self::pattern_specificity(&pattern);
            if let Some(failure) = self.macro_match_failure.clone()
                && deepest_failure
                    .as_ref()
                    .is_none_or(|(position, best_score, _)| {
                        failure.0 > *position || (failure.0 == *position && score >= *best_score)
                    })
            {
                deepest_failure = Some((failure.0, score, failure.1));
            }
            if matched {
                let end_pos = self.current;
                if self
                    .macro_match_failure
                    .as_ref()
                    .is_some_and(|(failure_pos, _)| *failure_pos > end_pos)
                {
                    self.current = checkpoint;
                    continue;
                }
                match &best {
                    None => {
                        best = Some(MatchedMacro {
                            score,
                            sealed,
                            name,
                            params,
                            bindings,
                            end_pos,
                        });
                    }
                    Some(best_m) => {
                        if score > best_m.score
                            || (score == best_m.score && sealed && !best_m.sealed)
                        {
                            best = Some(MatchedMacro {
                                score,
                                sealed,
                                name,
                                params,
                                bindings,
                                end_pos,
                            });
                            tied.clear();
                        } else if score == best_m.score && name != best_m.name {
                            tied.push(name.clone());
                        }
                    }
                }
            }
            self.current = checkpoint;
        }
        if !tied.is_empty() {
            let names = std::iter::once(best.as_ref().map(|b| b.name.clone()).unwrap_or_default())
                .chain(tied)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(format!(
                "Semantic Error: ambiguous macro call matches multiple patterns: {}",
                names
            ));
        }
        let Some(best) = best else {
            if let Some((_, _, message)) = deepest_failure {
                return Err(message);
            }
            return Ok(None);
        };
        if let Some((failure_position, failure_score, message)) = deepest_failure
            && failure_position > best.end_pos
            && best.score <= failure_score
        {
            return Err(message);
        }
        self.current = best.end_pos;
        Ok(Self::build_macro_call_expr(
            &best.name,
            &best.params,
            &best.bindings,
        ))
    }

    /// Attempts to match any registered macro pattern at statement level.
    /// The first pattern item may be a keyword (`&if`), an operator, or a
    /// parameter group — including an `ident`-typed leading parameter
    /// (`[map : ident] { ... }`). On success returns the macro call as an
    /// expression statement; on failure the parser position is restored so
    /// normal statement parsing (blocks, struct literals, control flow)
    /// proceeds unchanged. No macro name or keyword is hardcoded here.
    /// When several patterns match, the most specific wins; distinct
    /// non-sealed ties are reported as ambiguity errors.
    pub(crate) fn try_match_macro_statement(&mut self) -> Result<Option<Stmt>, String> {
        let Some(expr) = self.try_match_macro_call()? else {
            return Ok(None);
        };
        if self.peek().kind == TokenKind::SemiColon {
            self.advance();
        }
        Ok(Some(Stmt::ExpressionStmt(expr)))
    }

    pub(crate) fn try_match_macro_call(&mut self) -> Result<Option<Expr>, String> {
        let parent_state = self.snapshot_macro_match_state();
        let nested = parent_state.depth > 0 || parent_state.commit_depth > 0;
        if nested {
            self.reset_macro_match_state();
        }
        let result = self.try_match_macro_call_inner();
        if nested {
            self.restore_macro_match_state(parent_state);
        }
        result
    }

    fn try_match_macro_call_inner(&mut self) -> Result<Option<Expr>, String> {
        let mut best: Option<MatchedMacro> = None;
        let mut tied: Vec<String> = Vec::new();
        let mut deepest_failure: Option<(usize, u32, String)> = None;
        let candidates = self.macro_pattern_candidates();
        for index in self.macro_dispatch_candidates() {
            let Some((name, params, pattern, sealed)) = candidates.get(index).cloned() else {
                continue;
            };
            let Some(first) = pattern.first() else {
                continue;
            };
            // A pattern that is only a single bare `ident` capture is invoked
            // by macro name/command syntax, not by generic statement matching;
            // matching it here would hijack ordinary declarations like `T x`.
            if pattern.len() == 1
                && matches!(
                    first,
                    MacroPatternItem::ParamGroup {
                        delimiter: MacroDelimiter::None,
                        params,
                    } if params.len() == 1
                        && matches!(params[0].type_node, BaseType::Identifier)
                )
            {
                continue;
            }
            // Cheap pre-filter: skip candidates whose first item cannot
            // possibly match the current token.
            if !self.pattern_first_item_could_match(first) {
                continue;
            }
            let checkpoint = self.current;
            let mut bindings: Vec<(String, Expr)> = Vec::new();
            self.reset_macro_match_state();
            let matched = self.match_pattern_items(&pattern, &mut bindings);
            if self.macro_match_limit_exceeded {
                self.current = checkpoint;
                return Err(Self::macro_match_limit_message());
            }
            let score = Self::pattern_specificity(&pattern);
            if let Some(failure) = self.macro_match_failure.clone()
                && deepest_failure
                    .as_ref()
                    .is_none_or(|(position, best_score, _)| {
                        failure.0 > *position || (failure.0 == *position && score >= *best_score)
                    })
            {
                deepest_failure = Some((failure.0, score, failure.1));
            }
            if matched {
                let end_pos = self.current;
                if self
                    .macro_match_failure
                    .as_ref()
                    .is_some_and(|(failure_pos, _)| *failure_pos > end_pos)
                {
                    self.current = checkpoint;
                    continue;
                }
                match &best {
                    None => {
                        best = Some(MatchedMacro {
                            score,
                            sealed,
                            name,
                            params,
                            bindings,
                            end_pos,
                        });
                    }
                    Some(best_m) => {
                        if score > best_m.score
                            || (score == best_m.score && sealed && !best_m.sealed)
                        {
                            best = Some(MatchedMacro {
                                score,
                                sealed,
                                name,
                                params,
                                bindings,
                                end_pos,
                            });
                            tied.clear();
                        } else if score == best_m.score && name != best_m.name {
                            tied.push(name.clone());
                        }
                    }
                }
            }
            self.current = checkpoint;
        }
        if !tied.is_empty() {
            let names = std::iter::once(best.as_ref().map(|b| b.name.clone()).unwrap_or_default())
                .chain(tied)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(format!(
                "Semantic Error: ambiguous macro call matches multiple patterns: {}",
                names
            ));
        }
        let Some(best) = best else {
            if let Some((_, _, message)) = deepest_failure {
                return Err(message);
            }
            return Ok(None);
        };
        if let Some((failure_position, failure_score, message)) = deepest_failure
            && failure_position > best.end_pos
            && best.score <= failure_score
        {
            return Err(message);
        }
        self.current = best.end_pos;
        let Some(expr) = Self::build_macro_call_expr(&best.name, &best.params, &best.bindings)
        else {
            return Ok(None);
        };
        Ok(Some(expr))
    }

    /// Specificity score for a macro pattern: literal tokens and exact
    /// labels outrank typed captures, which outrank wildcards. Structural
    /// wrappers (groups, optionals, repetitions) contribute their inner
    /// score plus a small constant.
    fn pattern_specificity(items: &[MacroPatternItem]) -> u32 {
        items
            .iter()
            .map(|item| match item {
                MacroPatternItem::Keyword(_)
                | MacroPatternItem::UnknownTokens(_)
                | MacroPatternItem::Operator(_) => 8,
                MacroPatternItem::LabelParam(_) | MacroPatternItem::HashParam(_) => 8,
                MacroPatternItem::ParamGroup { params, .. } => {
                    if params.iter().all(|p| p.name == "_") {
                        1
                    } else {
                        4
                    }
                }
                MacroPatternItem::BlockParam { .. } => 4,
                MacroPatternItem::Group { items, .. } => 1 + Self::pattern_specificity(items),
                MacroPatternItem::Optional(items) => Self::pattern_specificity(items),
                MacroPatternItem::Repetition { items, .. } => 1 + Self::pattern_specificity(items),
                MacroPatternItem::Alternation(branches) => branches
                    .iter()
                    .map(|b| Self::pattern_specificity(b))
                    .max()
                    .unwrap_or(0),
                MacroPatternItem::TaggedAlternation { branches, .. } => branches
                    .iter()
                    .map(|branch| Self::pattern_specificity(branch))
                    .max()
                    .unwrap_or(0),
            })
            .sum()
    }

    /// Collects all registered macro declarations as
    /// `(name, params, pattern, sealed)` quadruples for pattern matching.
    fn macro_pattern_candidates(&self) -> Vec<(String, Vec<Param>, Vec<MacroPatternItem>, bool)> {
        self.macro_patterns
            .iter()
            .filter_map(|d| {
                if let Decl::MacroDecl {
                    name,
                    params,
                    pattern,
                    sealed,
                    ..
                } = d
                {
                    Some((name.clone(), params.clone(), pattern.clone(), *sealed))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Cheap token-level check whether the first pattern item of a macro
    /// could match the current token, used to skip candidates before
    /// attempting a full (consuming) pattern match.
    fn pattern_first_item_could_match(&self, item: &MacroPatternItem) -> bool {
        match item {
            MacroPatternItem::Keyword(kw) => self.keyword_matches_at(kw),
            MacroPatternItem::UnknownTokens(tokens) => tokens.first().is_some_and(|expected| {
                matches!(&self.peek().kind, TokenKind::Unknown { text, .. } if text == expected)
            }),
            MacroPatternItem::Operator(op) => self.operator_matches_at(op),
            MacroPatternItem::ParamGroup {
                delimiter: MacroDelimiter::None,
                params,
            } => {
                // Bare leading parameter group: only a single `ident`-typed
                // parameter binds cheaply to an identifier token; other bare
                // leading parameters are handled by name-based dispatch.
                params.len() == 1
                    && matches!(params[0].type_node, BaseType::Identifier)
                    && matches!(self.peek().kind, TokenKind::Identifier(_))
            }
            MacroPatternItem::ParamGroup { delimiter, .. } => {
                let open = match delimiter {
                    MacroDelimiter::Brace => TokenKind::LBrace,
                    MacroDelimiter::Bracket => TokenKind::LBracket,
                    MacroDelimiter::Paren => TokenKind::LParen,
                    MacroDelimiter::Angle => TokenKind::Less,
                    MacroDelimiter::Pipe => TokenKind::Pipe,
                    _ => return false,
                };
                self.peek().kind == open
            }
            MacroPatternItem::LabelParam(_) => {
                matches!(self.peek().kind, TokenKind::LabelName(_) | TokenKind::At)
            }
            MacroPatternItem::HashParam(_) => self.peek().kind == TokenKind::Hash,
            MacroPatternItem::BlockParam { kind, .. } => match kind {
                MacroBlockKind::HashBrace => matches!(
                    self.peek().kind,
                    TokenKind::TokenStream(_) | TokenKind::TemplateText(_) | TokenKind::LBrace
                ),
                MacroBlockKind::Backtick => matches!(
                    self.peek().kind,
                    TokenKind::TemplateText(_) | TokenKind::TokenStream(_)
                ),
            },
            MacroPatternItem::Group { delimiter, .. } => {
                let open = match delimiter {
                    MacroDelimiter::Brace => TokenKind::LBrace,
                    MacroDelimiter::Bracket => TokenKind::LBracket,
                    MacroDelimiter::Paren => TokenKind::LParen,
                    MacroDelimiter::Angle => TokenKind::Less,
                    MacroDelimiter::Pipe => TokenKind::Pipe,
                    _ => return false,
                };
                self.peek().kind == open
            }
            MacroPatternItem::TaggedAlternation { branches, .. } => branches
                .first()
                .and_then(|branch| branch.first())
                .is_some_and(|first| self.pattern_first_item_could_match(first)),
            MacroPatternItem::Optional(_) => true,
            MacroPatternItem::Repetition { items, min, .. } => {
                *min == 0
                    || items
                        .first()
                        .map(|first| self.pattern_first_item_could_match(first))
                        .unwrap_or(false)
            }
            MacroPatternItem::Alternation(branches) => branches.iter().any(|branch| {
                branch
                    .first()
                    .map(|first| self.pattern_first_item_could_match(first))
                    .unwrap_or(true)
            }),
        }
    }

    /// Builds an `Expr::MacroCall` from matched bindings, aligning args with
    /// the macro's flat parameter list. Returns `None` when a parameter was
    /// not bound by the pattern match.
    fn build_macro_call_expr(
        name: &str,
        params: &[Param],
        bindings: &[(String, Expr)],
    ) -> Option<Expr> {
        let mut args = Vec::new();
        for p in params {
            if let Some((_, expr)) = bindings.iter().find(|(n, _)| *n == p.name) {
                args.push(expr.clone());
            } else {
                return None;
            }
        }
        Some(Expr::MacroCall {
            callee: Box::new(Expr::Identifier(name.to_string())),
            args,
            span: crate::frontend::lexer::token::Span::DUMMY,
        })
    }

    /// Matches a sequence of macro pattern items against the upcoming tokens,
    /// recording parameter bindings as `(param_name, expr)` pairs.
    fn match_pattern_items(
        &mut self,
        items: &[MacroPatternItem],
        bindings: &mut Vec<(String, Expr)>,
    ) -> bool {
        if self.macro_match_depth >= MAX_MACRO_MATCH_BACKTRACKING {
            self.macro_match_limit_exceeded = true;
            return false;
        }
        self.macro_match_depth += 1;
        let matched = self.match_pattern_items_inner(items, bindings);
        self.macro_match_depth -= 1;
        matched
    }

    fn match_pattern_items_inner(
        &mut self,
        items: &[MacroPatternItem],
        bindings: &mut Vec<(String, Expr)>,
    ) -> bool {
        for (i, item) in items.iter().enumerate() {
            if matches!(
                item,
                MacroPatternItem::Optional(_)
                    | MacroPatternItem::Alternation(_)
                    | MacroPatternItem::TaggedAlternation { .. }
                    | MacroPatternItem::Repetition { .. }
            ) && !self.macro_match_step()
            {
                return false;
            }
            let rest = &items[i + 1..];
            let ok = match item {
                MacroPatternItem::ParamGroup { delimiter, params } => {
                    self.match_param_group(delimiter, params, bindings, rest)
                }
                MacroPatternItem::LabelParam(param) => self.match_label_param(param, bindings),
                MacroPatternItem::HashParam(param) => self.match_hash_param(param, bindings),
                MacroPatternItem::UnknownTokens(expected) => {
                    let matches = expected.iter().all(|expected| {
                        if matches!(&self.peek().kind, TokenKind::Unknown { text, .. } if text == expected) {
                            self.advance();
                            true
                        } else {
                            false
                        }
                    });
                    matches
                }
                MacroPatternItem::BlockParam { kind, param } => {
                    self.match_block_param(kind, param, bindings, rest)
                }
                MacroPatternItem::Operator(op) => self.match_operator(op),
                MacroPatternItem::Keyword(kw) => self.match_keyword(kw),
                MacroPatternItem::Repetition { items, min, .. } => {
                    self.match_repetition(items, *min, bindings)
                }
                MacroPatternItem::Optional(items) => {
                    let checkpoint = self.current;
                    let mut optional_bindings = Vec::new();
                    if self.match_committed_pattern(items, &mut optional_bindings) {
                        for name in collect_pattern_names(items) {
                            let value = optional_bindings
                                .iter()
                                .find(|(n, _)| *n == name)
                                .map(|(_, e)| e.clone());
                            bindings.push((name, option_expr(value)));
                        }
                    } else {
                        self.current = checkpoint;
                        for name in collect_pattern_names(items) {
                            bindings.push((name, option_expr(None)));
                        }
                    }
                    true
                }
                MacroPatternItem::Alternation(branches) => {
                    let checkpoint = self.current;
                    let mut matched = None;
                    for branch in branches {
                        self.current = checkpoint;
                        let mut branch_bindings = Vec::new();
                        if self.match_committed_pattern(branch, &mut branch_bindings) {
                            matched = Some(branch_bindings);
                            break;
                        }
                    }
                    if let Some(branch_bindings) = matched {
                        let all_names = branches
                            .iter()
                            .flat_map(|b| collect_pattern_names(b))
                            .collect::<std::collections::BTreeSet<_>>();
                        for name in all_names {
                            let value = branch_bindings
                                .iter()
                                .find(|(n, _)| *n == name)
                                .map(|(_, e)| e.clone());
                            bindings.push((name, option_expr(value)));
                        }
                        true
                    } else {
                        self.current = checkpoint;
                        false
                    }
                }
                MacroPatternItem::TaggedAlternation { tag, branches } => {
                    let checkpoint = self.current;
                    let mut matched = None;
                    for (branch_index, branch) in branches.iter().enumerate() {
                        self.current = checkpoint;
                        let mut branch_bindings = Vec::new();
                        if self.match_committed_pattern(branch, &mut branch_bindings) {
                            matched = Some((branch_index, branch_bindings));
                            break;
                        }
                    }
                    if let Some((branch_index, branch_bindings)) = matched {
                        bindings.push((tag.name.clone(), Expr::LiteralUInt(branch_index as u128)));
                        let all_names = branches
                            .iter()
                            .flat_map(|branch| collect_pattern_names(branch))
                            .collect::<std::collections::BTreeSet<_>>();
                        for name in all_names {
                            let value = branch_bindings
                                .iter()
                                .find(|(bound_name, _)| *bound_name == name)
                                .map(|(_, expr)| expr.clone())
                                .unwrap_or_else(|| option_expr(None));
                            bindings.push((name, value));
                        }
                        true
                    } else {
                        self.current = checkpoint;
                        false
                    }
                }
                MacroPatternItem::Group { delimiter, items } => {
                    self.match_group(delimiter, items, bindings)
                }
            };
            if !ok {
                self.macro_pattern_failure(item);
                return false;
            }
        }
        true
    }

    fn match_group(
        &mut self,
        delimiter: &MacroDelimiter,
        items: &[MacroPatternItem],
        bindings: &mut Vec<(String, Expr)>,
    ) -> bool {
        let (open, close) = match delimiter {
            MacroDelimiter::Brace => (TokenKind::LBrace, TokenKind::RBrace),
            MacroDelimiter::Bracket => (TokenKind::LBracket, TokenKind::RBracket),
            MacroDelimiter::Paren => (TokenKind::LParen, TokenKind::RParen),
            MacroDelimiter::Angle => (TokenKind::Less, TokenKind::Greater),
            MacroDelimiter::Pipe => (TokenKind::Pipe, TokenKind::Pipe),
            _ => return false,
        };
        if self.peek().kind != open {
            return false;
        }
        self.advance();
        if !self.match_pattern_items(items, bindings) {
            return false;
        }
        if self.peek().kind != close {
            return false;
        }
        self.advance();
        true
    }

    fn match_param_group(
        &mut self,
        delimiter: &MacroDelimiter,
        params: &[Param],
        bindings: &mut Vec<(String, Expr)>,
        rest: &[MacroPatternItem],
    ) -> bool {
        match delimiter {
            MacroDelimiter::None => {
                for p in params {
                    if !self.match_param_capture(p, bindings, rest) {
                        return false;
                    }
                }
                true
            }
            MacroDelimiter::Brace => self.match_delimited_params(
                TokenKind::LBrace,
                TokenKind::RBrace,
                params,
                bindings,
                rest,
            ),
            MacroDelimiter::Bracket => self.match_delimited_params(
                TokenKind::LBracket,
                TokenKind::RBracket,
                params,
                bindings,
                rest,
            ),
            MacroDelimiter::Paren => self.match_delimited_params(
                TokenKind::LParen,
                TokenKind::RParen,
                params,
                bindings,
                rest,
            ),
            MacroDelimiter::Angle => self.match_delimited_params(
                TokenKind::Less,
                TokenKind::Greater,
                params,
                bindings,
                rest,
            ),
            MacroDelimiter::Pipe => self.match_delimited_params(
                TokenKind::Pipe,
                TokenKind::Pipe,
                params,
                bindings,
                rest,
            ),
            _ => false,
        }
    }

    fn match_delimited_params(
        &mut self,
        open: TokenKind,
        close: TokenKind,
        params: &[Param],
        bindings: &mut Vec<(String, Expr)>,
        rest: &[MacroPatternItem],
    ) -> bool {
        if self.peek().kind != open {
            return false;
        }
        self.advance();
        for p in params {
            if !self.match_param_capture(p, bindings, rest) {
                return false;
            }
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            }
        }
        if self.peek().kind != close {
            return false;
        }
        self.advance();
        true
    }

    /// Captures a single parameter from the token stream. `ident`-typed
    /// parameters bind a plain identifier token; all other parameters capture
    /// one expression via the normal expression parser. `block`-typed
    /// parameters capture either a `{ ... }` braced block or — when the next
    /// pattern item is a keyword/operator terminator — an unbraced sequence of
    /// statements parsed until that terminator matches (e.g. `&else`, `&end`).
    fn match_param_capture(
        &mut self,
        p: &Param,
        bindings: &mut Vec<(String, Expr)>,
        rest: &[MacroPatternItem],
    ) -> bool {
        if matches!(p.type_node, BaseType::Identifier) {
            if let TokenKind::Identifier(name) = self.peek().kind.clone() {
                self.advance();
                bindings.push((p.name.clone(), Expr::Identifier(name)));
                return true;
            }
            return false;
        }
        if matches!(p.type_node, BaseType::Block { .. }) {
            if self.peek().kind == TokenKind::LBrace {
                self.advance();
                match self.parse_block("macro".to_string()) {
                    Ok(stmts) => {
                        if self.peek().kind == TokenKind::RBrace {
                            self.advance();
                            bindings.push((
                                p.name.clone(),
                                Expr::BlockExpr {
                                    statements: stmts,
                                    final_expr: None,
                                },
                            ));
                            return true;
                        }
                    }
                    Err(_) => {}
                }
                return false;
            }
            // Unbraced (keyword-delimited) block capture: parse statements
            // until the next pattern item — a keyword or operator terminator
            // such as `&else` or `&end` — matches at the current position, or
            // the enclosing delimiter closes. Without a terminator there is
            // no way to know where the block ends, so the match fails.
            let terminator = rest.first().filter(|item| {
                matches!(
                    item,
                    MacroPatternItem::Keyword(_) | MacroPatternItem::Operator(_)
                )
            });
            let Some(term) = terminator else {
                return false;
            };
            let mut stmts = Vec::new();
            loop {
                if self.is_at_end() {
                    break;
                }
                if matches!(
                    self.peek().kind,
                    TokenKind::RBrace | TokenKind::RBracket | TokenKind::RParen
                ) {
                    break;
                }
                if self.pattern_item_matches_at(term) {
                    break;
                }
                let start = self.current;
                match self.parse_statement(ScopeType::Block) {
                    Ok(Some(s)) => stmts.push(s),
                    Ok(None) => {
                        if self.current == start {
                            if self.is_at_end() {
                                break;
                            }
                            self.advance();
                        }
                    }
                    Err(_) => return false,
                }
            }
            bindings.push((
                p.name.clone(),
                Expr::BlockExpr {
                    statements: stmts,
                    final_expr: None,
                },
            ));
            return true;
        }
        match self.parse_expression() {
            Ok(expr) => {
                bindings.push((p.name.clone(), expr));
                true
            }
            Err(_) => false,
        }
    }

    fn match_label_param(&mut self, param: &Param, bindings: &mut Vec<(String, Expr)>) -> bool {
        let label = match self.peek().kind.clone() {
            TokenKind::LabelName(name) => {
                self.advance();
                name.trim_start_matches('@').to_string()
            }
            TokenKind::At => {
                self.advance();
                if let TokenKind::Identifier(name) = self.peek().kind.clone() {
                    self.advance();
                    name
                } else {
                    return false;
                }
            }
            _ => return false,
        };
        bindings.push((param.name.clone(), Expr::LiteralString(label)));
        true
    }

    fn match_hash_param(&mut self, param: &Param, bindings: &mut Vec<(String, Expr)>) -> bool {
        if self.peek().kind != TokenKind::Hash {
            return false;
        }
        self.advance();
        let TokenKind::Identifier(name) = self.peek().kind.clone() else {
            return false;
        };
        self.advance();
        bindings.push((param.name.clone(), Expr::LiteralString(name)));
        true
    }

    fn match_block_param(
        &mut self,
        kind: &MacroBlockKind,
        param: &Param,
        bindings: &mut Vec<(String, Expr)>,
        rest: &[MacroPatternItem],
    ) -> bool {
        if matches!(param.type_node, BaseType::Block { .. }) {
            return self.match_param_capture(param, bindings, rest);
        }
        let wants_token_stream = is_token_stream_type(&param.type_node);
        let span = self.peek().span;
        let captured: Option<(String, Option<crate::frontend::lexer::token::TokenStream>)> =
            match (*kind, self.peek().kind.clone()) {
                (MacroBlockKind::HashBrace, TokenKind::TokenStream(stream)) => {
                    self.advance();
                    let text = stream.as_str();
                    Some((text, Some(stream)))
                }
                (MacroBlockKind::HashBrace, TokenKind::TemplateText(text)) => {
                    self.advance();
                    Some((
                        text.clone(),
                        Some(crate::frontend::lexer::token::TokenStream::raw(span, text)),
                    ))
                }
                (MacroBlockKind::HashBrace, TokenKind::LBrace) => {
                    self.capture_brace_text().map(|text| {
                        let stream =
                            crate::frontend::lexer::token::TokenStream::raw(span, text.clone());
                        (text, Some(stream))
                    })
                }
                (MacroBlockKind::Backtick, TokenKind::TemplateText(text)) => {
                    self.advance();
                    Some((
                        text.clone(),
                        Some(crate::frontend::lexer::token::TokenStream::raw(span, text)),
                    ))
                }
                (MacroBlockKind::Backtick, TokenKind::TokenStream(stream)) => {
                    self.advance();
                    let text = stream.as_str();
                    Some((text, Some(stream)))
                }
                _ => None,
            };
        let Some((text, stream)) = captured else {
            return false;
        };
        let value = if wants_token_stream {
            Expr::TokenStream(stream.unwrap_or_else(|| {
                crate::frontend::lexer::token::TokenStream::raw(span, text.clone())
            }))
        } else {
            Expr::LiteralString(text)
        };
        bindings.push((param.name.clone(), value));
        true
    }

    fn capture_brace_text(&mut self) -> Option<String> {
        if self.peek().kind != TokenKind::LBrace {
            return None;
        }
        self.advance();
        let mut depth = 1usize;
        let mut parts = Vec::new();
        while !self.is_at_end() {
            let token = self.advance().clone();
            match &token.kind {
                TokenKind::LBrace => depth += 1,
                TokenKind::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(parts.join(" "));
                    }
                }
                _ => {}
            }
            parts.push(match &token.kind {
                TokenKind::Int(value) => value.to_string(),
                TokenKind::UInt(value) => value.to_string(),
                TokenKind::Float(value) => value.to_string(),
                TokenKind::String(value) => format!("{:?}", value),
                TokenKind::UString(value) => format!("u{:?}", value),
                TokenKind::Char(value) => format!("{:?}", value),
                TokenKind::UChar(value) => format!("u{:?}", value),
                TokenKind::Bool(value) => value.to_string(),
                TokenKind::TokenStream(stream) => stream.as_str(),
                _ => token.kind.as_str().to_string(),
            });
        }
        None
    }
    /// Non-consuming check whether a keyword/operator pattern item matches at
    /// the current token position. Used to detect block-capture terminators.
    fn pattern_item_matches_at(&self, item: &MacroPatternItem) -> bool {
        match item {
            MacroPatternItem::Keyword(kw) => self.keyword_matches_at(kw),
            MacroPatternItem::UnknownTokens(tokens) => tokens.first().is_some_and(|expected| {
                matches!(&self.peek().kind, TokenKind::Unknown { text, .. } if text == expected)
            }),
            MacroPatternItem::Operator(op) => self.operator_matches_at(op),
            _ => false,
        }
    }

    /// Matches a `...` repetition: repeatedly matches the inner items,
    /// separated by `,` or `;` (optional trailing separator), collecting each
    /// repeated parameter capture into a parallel `Expr::ArrayLiteral`.
    fn match_repetition(
        &mut self,
        items: &[MacroPatternItem],
        min: usize,
        bindings: &mut Vec<(String, Expr)>,
    ) -> bool {
        // Collect the parameter names this repetition can bind (for empty
        // repetitions we still bind empty arrays).
        let mut rep_param_names: Vec<String> = Vec::new();
        collect_pattern_param_names(items, &mut rep_param_names);
        let mut collected: Vec<(String, Vec<Expr>)> = Vec::new();
        loop {
            let iter_checkpoint = self.current;
            let mut iter_bindings: Vec<(String, Expr)> = Vec::new();
            if !self.match_pattern_items(items, &mut iter_bindings) {
                self.current = iter_checkpoint;
                break;
            }
            if self.current == iter_checkpoint {
                break;
            }
            for (name, expr) in iter_bindings {
                if let Some(entry) = collected.iter_mut().find(|(n, _)| *n == name) {
                    entry.1.push(expr);
                } else {
                    collected.push((name, vec![expr]));
                }
            }
            if matches!(self.peek().kind, TokenKind::Comma | TokenKind::SemiColon) {
                self.advance();
                continue;
            }
            break;
        }
        if collected
            .iter()
            .map(|(_, values)| values.len())
            .max()
            .unwrap_or(0)
            < min
        {
            return false;
        }
        for name in rep_param_names {
            let exprs = collected
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            bindings.push((name, Expr::ArrayLiteral(exprs)));
        }
        true
    }

    fn match_operator(&mut self, op: &MacroOperator) -> bool {
        if self.operator_matches_at(op) {
            self.advance();
            true
        } else {
            false
        }
    }

    /// Non-consuming check whether a macro operator matches the current token.
    fn operator_matches_at(&self, op: &MacroOperator) -> bool {
        let expected = match op {
            MacroOperator::Dollar => return false, // no dedicated token kind
            MacroOperator::At => TokenKind::At,
            MacroOperator::Question => TokenKind::Question,
            MacroOperator::Colon => TokenKind::Colon,
            MacroOperator::DoubleColon => TokenKind::DoubleColon,
            MacroOperator::Arrow => TokenKind::Arrow,
            MacroOperator::FatArrow => TokenKind::FatArrow,
            MacroOperator::Plus => TokenKind::Plus,
            MacroOperator::Minus => TokenKind::Minus,
            MacroOperator::Multiply => TokenKind::Multiply,
            MacroOperator::Divide => TokenKind::Divide,
            MacroOperator::Mod => TokenKind::Mod,
            MacroOperator::Dot => TokenKind::Dot,
            MacroOperator::DotDot => TokenKind::DotDot,
            MacroOperator::DotDotDot => TokenKind::DotDotDot,
            MacroOperator::Pipe => TokenKind::Pipe,
            MacroOperator::Bang => TokenKind::Not,
            MacroOperator::Eq => TokenKind::Eq,
            MacroOperator::NotEq => TokenKind::NotEq,
            MacroOperator::Less => TokenKind::Less,
            MacroOperator::Greater => TokenKind::Greater,
            MacroOperator::LessEq => TokenKind::LessEq,
            MacroOperator::GreaterEq => TokenKind::GreaterEq,
            MacroOperator::Ampersand => TokenKind::Ampersand,
            MacroOperator::Caret => TokenKind::Caret,
            MacroOperator::Tilde => TokenKind::Tilde,
            MacroOperator::Hash => TokenKind::Hash,
            MacroOperator::Assign => TokenKind::Assign,
            MacroOperator::Comma => TokenKind::Comma,
            MacroOperator::Underscore => TokenKind::Underscore,
            MacroOperator::SemiColon => TokenKind::SemiColon,
        };
        self.peek().kind == expected
    }

    fn match_keyword(&mut self, kw: &MacroKeyword) -> bool {
        if self.keyword_matches_at(kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    /// Non-consuming check whether a macro keyword matches the current token.
    /// Custom keywords (`&end`) match plain identifiers; reserved-word
    /// keywords (`&if`, `&else`) match their dedicated token kinds.
    fn keyword_matches_at(&self, kw: &MacroKeyword) -> bool {
        match kw {
            MacroKeyword::Custom(name) => {
                matches!(&self.peek().kind, TokenKind::Identifier(id) if id == name)
            }
            MacroKeyword::New => self.peek().kind == TokenKind::New,
            MacroKeyword::If => self.peek().kind == TokenKind::If,
            MacroKeyword::Else => self.peek().kind == TokenKind::Else,
            MacroKeyword::Match => self.peek().kind == TokenKind::Match,
            MacroKeyword::While => self.peek().kind == TokenKind::While,
            MacroKeyword::For => self.peek().kind == TokenKind::For,
            MacroKeyword::In => self.peek().kind == TokenKind::In,
            MacroKeyword::Loop => self.peek().kind == TokenKind::Loop,
            MacroKeyword::Do => self.peek().kind == TokenKind::Do,
            MacroKeyword::Return => self.peek().kind == TokenKind::Return,
            MacroKeyword::Define => self.peek().kind == TokenKind::Define,
            MacroKeyword::Break => self.peek().kind == TokenKind::Break,
            MacroKeyword::Continue => self.peek().kind == TokenKind::Continue,
            MacroKeyword::Fn => self.peek().kind == TokenKind::Fn,
            MacroKeyword::Import => self.peek().kind == TokenKind::Import,
            MacroKeyword::Extern => self.peek().kind == TokenKind::Extern,
            MacroKeyword::Type => self.peek().kind == TokenKind::TypeType,
            MacroKeyword::Handle => self.peek().kind == TokenKind::Handle,
            MacroKeyword::Share => self.peek().kind == TokenKind::Share,
        }
    }

    /// Resolves a call-site name to a macro signature using pattern-based
    /// lookup: matches the macro name (with/without `$`) or a custom keyword
    /// (`&measure`) declared in the macro pattern.
    pub(crate) fn macro_call_signature(&self, name: &str) -> Option<MacroCallSig> {
        let clean = name.trim_start_matches('$');
        for d in &self.macro_patterns {
            if let Decl::MacroDecl {
                name: mname,
                params,
                pattern,
                ..
            } = d
            {
                let mclean = mname.trim_start_matches('$');
                let name_matches = mname == name
                    || mclean == clean
                    || mname == &format!("${}", clean)
                    || mclean == name;
                let keyword_matches = pattern.iter().any(|item| {
                    matches!(
                        item,
                        MacroPatternItem::Keyword(MacroKeyword::Custom(k))
                            if k == name || k == clean
                    )
                });
                if name_matches || keyword_matches {
                    let requires_semi = pattern.iter().any(|item| {
                        matches!(item, MacroPatternItem::Operator(MacroOperator::SemiColon))
                    });
                    let has_block_param = params
                        .iter()
                        .any(|p| matches!(p.type_node, BaseType::Block { .. }));
                    return Some(MacroCallSig {
                        params: params.clone(),
                        requires_semi,
                        has_block_param,
                    });
                }
            }
        }
        None
    }
}

/// Collects parameter names bound by a sequence of pattern items (used to
/// bind empty arrays for repetitions with zero iterations).
fn collect_pattern_names(items: &[MacroPatternItem]) -> Vec<String> {
    let mut names = Vec::new();
    collect_pattern_param_names(items, &mut names);
    names
}

fn option_expr(value: Option<Expr>) -> Expr {
    let variant = Expr::Identifier(if value.is_some() { "Some" } else { "None" }.to_string());
    match value {
        Some(value) => Expr::Call {
            callee: Box::new(variant),
            generics: vec![],
            args: vec![value],
        },
        None => variant,
    }
}

fn collect_pattern_param_names(items: &[MacroPatternItem], out: &mut Vec<String>) {
    for item in items {
        match item {
            MacroPatternItem::ParamGroup { params, .. } => {
                for p in params {
                    if !out.contains(&p.name) {
                        out.push(p.name.clone());
                    }
                }
            }
            MacroPatternItem::Repetition { items, .. }
            | MacroPatternItem::Group { items, .. }
            | MacroPatternItem::Optional(items) => {
                collect_pattern_param_names(items, out);
            }
            MacroPatternItem::TaggedAlternation { tag, branches } => {
                out.push(tag.name.clone());
                for branch in branches {
                    collect_pattern_param_names(branch, out);
                }
            }
            MacroPatternItem::Alternation(branches) => {
                for branch in branches {
                    collect_pattern_param_names(branch, out);
                }
            }
            MacroPatternItem::LabelParam(p) | MacroPatternItem::HashParam(p) => {
                if !out.contains(&p.name) {
                    out.push(p.name.clone());
                }
            }
            MacroPatternItem::BlockParam { param, .. } => {
                if !out.contains(&param.name) {
                    out.push(param.name.clone());
                }
            }
            _ => {}
        }
    }
}
