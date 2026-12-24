use super::*;
use crate::frontend::parser::ast::*;
use std::collections::HashMap;

/// Control-flow signal produced while executing a macro body at compile time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroFlow {
    Normal,
    Break,
    Continue,
    /// `return in { ... }` — statements were already appended to the emit buffer.
    ReturnIn,
    /// `return <expr>` — compile-time value return (discarded in statement context).
    ReturnValue,
}

/// Signal used inside compile-time loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoopSignal {
    Normal,
    Break,
    Continue,
    ReturnIn,
    ReturnValue,
}

pub(crate) fn warn_unprefixed_template_locals(stmts: &[Stmt], params: &[Param]) {
    let has_hygiene_prefix = |name: &str| name.starts_with('$') || name.contains("_$");
    let parameter_names = params
        .iter()
        .map(|param| param.name.as_str())
        .collect::<std::collections::HashSet<_>>();
    fn scan(
        stmts: &[Stmt],
        parameter_names: &std::collections::HashSet<&str>,
        in_emitted_scope: bool,
        has_hygiene_prefix: &dyn Fn(&str) -> bool,
    ) {
        for stmt in stmts {
            let warn = |name: &str| {
                if in_emitted_scope && !parameter_names.contains(name) && !has_hygiene_prefix(name)
                {
                    eprintln!(
                        "Warning: macro template local '{}' inside `in {{ ... }}` or `return in {{ ... }}` should use a `$` prefix for hygiene",
                        name
                    );
                }
            };
            match stmt {
                Stmt::Declaration(Decl::VarDecl { name, .. })
                | Stmt::Declaration(Decl::ArrayDecl { name, .. }) => warn(name),
                Stmt::Declaration(Decl::DestructureDecl { assignments, .. }) => {
                    for (name, _, _) in assignments {
                        warn(name);
                    }
                }
                Stmt::Declaration(Decl::ObjectDestructureDecl { fields, .. }) => {
                    for (_, name) in fields {
                        warn(name);
                    }
                }
                Stmt::Splice(inner) => scan(inner, parameter_names, true, has_hygiene_prefix),
                Stmt::ReturnStmt(Some(Expr::BlockExpr { statements, .. })) => {
                    scan(statements, parameter_names, true, has_hygiene_prefix)
                }
                Stmt::Block(inner) | Stmt::ThisBlock(inner) => {
                    scan(inner, parameter_names, in_emitted_scope, has_hygiene_prefix)
                }
                Stmt::IfStmt {
                    then_block,
                    else_block,
                    ..
                } => {
                    scan(
                        then_block,
                        parameter_names,
                        in_emitted_scope,
                        has_hygiene_prefix,
                    );
                    if let Some(else_block) = else_block {
                        scan(
                            else_block,
                            parameter_names,
                            in_emitted_scope,
                            has_hygiene_prefix,
                        );
                    }
                }
                Stmt::ForIn {
                    item_decl, body, ..
                } => {
                    scan(
                        std::slice::from_ref(item_decl),
                        parameter_names,
                        in_emitted_scope,
                        has_hygiene_prefix,
                    );
                    scan(body, parameter_names, in_emitted_scope, has_hygiene_prefix);
                }
                Stmt::ForInStmt { item, body, .. } => {
                    scan(
                        std::slice::from_ref(item),
                        parameter_names,
                        in_emitted_scope,
                        has_hygiene_prefix,
                    );
                    if let EitherBlock::Inline(body) = body {
                        scan(body, parameter_names, in_emitted_scope, has_hygiene_prefix);
                    }
                }
                Stmt::ForStmt { body, .. }
                | Stmt::LoopStmt { body, .. }
                | Stmt::WhileStmt { body, .. }
                | Stmt::DoWhileStmt { body, .. } => {
                    if let EitherBlock::Inline(body) = body {
                        scan(body, parameter_names, in_emitted_scope, has_hygiene_prefix);
                    }
                }
                Stmt::TryCatchStmt { try_block, catches } => {
                    scan(
                        try_block,
                        parameter_names,
                        in_emitted_scope,
                        has_hygiene_prefix,
                    );
                    for catch in catches {
                        scan(
                            &catch.body,
                            parameter_names,
                            in_emitted_scope,
                            has_hygiene_prefix,
                        );
                    }
                }
                Stmt::SwitchStmt { cases, .. } => {
                    scan(cases, parameter_names, in_emitted_scope, has_hygiene_prefix)
                }
                Stmt::CaseStmt { body, .. } | Stmt::CompileValidation { body, .. } => {
                    scan(body, parameter_names, in_emitted_scope, has_hygiene_prefix)
                }
                Stmt::ExpressionStmt(Expr::InPlaceBlock { body })
                | Stmt::CallStmt(Expr::InPlaceBlock { body }) => {
                    scan(body, parameter_names, in_emitted_scope, has_hygiene_prefix)
                }
                _ => {}
            }
        }
    }
    scan(stmts, &parameter_names, false, &has_hygiene_prefix);
}

impl Interpreter {
    /// Execute a substituted macro body at compile time and return the
    /// statements that were explicitly injected via `in { ... }` /
    /// `return in { ... }`. Everything else in the body is evaluated purely
    /// at compile time and is never spliced into the caller.
    pub fn exec_macro_body(&mut self, body: &[Stmt]) -> Result<Vec<Stmt>, String> {
        let mut emit: Vec<Stmt> = Vec::new();
        let mut locals: Vec<HashMap<String, Expr>> = vec![HashMap::new()];
        self.env.push_scope();
        let flow = self.exec_macro_stmts(body, &mut emit, &mut locals, 0);
        self.env.pop_scope();
        flow?;
        Ok(emit)
    }

    fn macro_define(&mut self, name: &str, value: Expr, locals: &mut [HashMap<String, Expr>]) {
        let ty = self.get_expr_type(&value);
        self.env.define(name.to_string(), value.clone());
        if ty != "unknown" {
            self.env.define_type(name, ty);
        }
        if let Some(frame) = locals.last_mut() {
            frame.insert(name.to_string(), value);
        }
    }

    fn macro_assign(
        &mut self,
        name: &str,
        value: Expr,
        locals: &mut Vec<HashMap<String, Expr>>,
    ) -> Result<(), String> {
        self.env.assign(name, value.clone())?;
        for frame in locals.iter_mut().rev() {
            if frame.contains_key(name) {
                frame.insert(name.to_string(), value);
                return Ok(());
            }
        }
        Ok(())
    }

    fn current_locals_map(locals: &[HashMap<String, Expr>]) -> HashMap<String, Expr> {
        let mut map = HashMap::new();
        for frame in locals {
            for (k, v) in frame {
                map.insert(k.clone(), v.clone());
            }
        }
        map
    }

    fn expand_nested_inplace_stmts(
        &mut self,
        stmts: Vec<Stmt>,
        locals: &mut Vec<HashMap<String, Expr>>,
        depth: usize,
    ) -> Result<Vec<Stmt>, String> {
        let mut expanded = Vec::new();
        for mut stmt in stmts {
            match &mut stmt {
                Stmt::ExpressionStmt(Expr::InPlaceBlock { body })
                | Stmt::CallStmt(Expr::InPlaceBlock { body }) => {
                    let mut emitted = Vec::new();
                    match self.exec_macro_stmts(body, &mut emitted, locals, depth)? {
                        MacroFlow::Normal | MacroFlow::ReturnIn => {}
                        MacroFlow::ReturnValue => {
                            return Err(
                                "return is not valid inside an in-place macro block".to_string()
                            );
                        }
                        MacroFlow::Break | MacroFlow::Continue => {
                            return Err(
                                "loop control is not valid outside a macro loop".to_string()
                            );
                        }
                    }
                    expanded.extend(self.expand_nested_inplace_stmts(emitted, locals, depth)?);
                }
                Stmt::Splice(inner) => {
                    expanded.extend(self.expand_nested_inplace_stmts(
                        std::mem::take(inner),
                        locals,
                        depth,
                    )?);
                }
                Stmt::Block(inner) | Stmt::ThisBlock(inner) => {
                    *inner =
                        self.expand_nested_inplace_stmts(std::mem::take(inner), locals, depth)?;
                    expanded.push(stmt);
                }
                Stmt::IfStmt {
                    then_block,
                    else_block,
                    ..
                } => {
                    *then_block = self.expand_nested_inplace_stmts(
                        std::mem::take(then_block),
                        locals,
                        depth,
                    )?;
                    if let Some(else_block) = else_block {
                        *else_block = self.expand_nested_inplace_stmts(
                            std::mem::take(else_block),
                            locals,
                            depth,
                        )?;
                    }
                    expanded.push(stmt);
                }
                Stmt::ForIn { body, .. } => {
                    *body =
                        self.expand_nested_inplace_stmts(std::mem::take(body), locals, depth)?;
                    expanded.push(stmt);
                }
                Stmt::ForInStmt { body, .. }
                | Stmt::ForStmt { body, .. }
                | Stmt::LoopStmt { body, .. }
                | Stmt::WhileStmt { body, .. }
                | Stmt::DoWhileStmt { body, .. } => {
                    if let EitherBlock::Inline(body) = body {
                        *body =
                            self.expand_nested_inplace_stmts(std::mem::take(body), locals, depth)?;
                    }
                    expanded.push(stmt);
                }
                Stmt::ReturnStmt(Some(Expr::BlockExpr { statements, .. })) => {
                    let statements = std::mem::take(statements);
                    expanded.extend(self.expand_nested_inplace_stmts(statements, locals, depth)?);
                }
                _ => expanded.push(stmt),
            }
        }
        Ok(expanded)
    }

    /// Append statements to the emit buffer, substituting current compile-time
    /// local values and constant-folding what can be folded. Block-typed
    /// parameters that were substituted to `Expr::BlockExpr` are spliced
    /// directly (no trailing `;` required).
    fn emit_macro_stmts(
        &mut self,
        stmts: &[Stmt],
        emit: &mut Vec<Stmt>,
        locals: &mut Vec<HashMap<String, Expr>>,
        depth: usize,
    ) -> Result<(), String> {
        let subst = Self::current_locals_map(locals);
        for s in stmts {
            let mut sub = substitute_stmt(s, &subst);
            self.flatten_emitted_block_exprs(&mut sub);
            let expanded = self.expand_nested_inplace_stmts(vec![sub], locals, depth)?;
            for mut sub in expanded {
                self.fold_emitted_stmt(&mut sub)?;
                match sub {
                    Stmt::Splice(inner) => self.emit_macro_stmts(&inner, emit, locals, depth)?,
                    _ => emit.push(sub),
                }
            }
        }
        Ok(())
    }

    /// Splice statements that are bare block expressions (e.g. a `block`
    /// parameter referenced directly inside `in { body }`) into statement
    /// position.
    fn flatten_emitted_block_exprs(&self, stmt: &mut Stmt) {
        match stmt {
            Stmt::ExpressionStmt(Expr::BlockExpr { statements, .. })
            | Stmt::CallStmt(Expr::BlockExpr { statements, .. }) => {
                let inner = std::mem::take(statements);
                *stmt = Stmt::Splice(inner);
            }
            Stmt::Splice(inner) => {
                for s in inner.iter_mut() {
                    self.flatten_emitted_block_exprs(s);
                }
            }
            Stmt::Block(inner) | Stmt::ThisBlock(inner) => {
                for s in inner.iter_mut() {
                    self.flatten_emitted_block_exprs(s);
                }
            }
            Stmt::IfStmt {
                then_block,
                else_block,
                ..
            } => {
                for s in then_block.iter_mut() {
                    self.flatten_emitted_block_exprs(s);
                }
                if let Some(else_block) = else_block {
                    for s in else_block.iter_mut() {
                        self.flatten_emitted_block_exprs(s);
                    }
                }
            }
            Stmt::ForIn { body, .. } => {
                for s in body.iter_mut() {
                    self.flatten_emitted_block_exprs(s);
                }
            }
            Stmt::ForInStmt { body, .. }
            | Stmt::ForStmt { body, .. }
            | Stmt::LoopStmt { body, .. }
            | Stmt::WhileStmt { body, .. }
            | Stmt::DoWhileStmt { body, .. } => {
                if let EitherBlock::Inline(body) = body {
                    for s in body.iter_mut() {
                        self.flatten_emitted_block_exprs(s);
                    }
                }
            }
            Stmt::ExpressionStmt(Expr::InPlaceBlock { body })
            | Stmt::CallStmt(Expr::InPlaceBlock { body }) => {
                for s in body.iter_mut() {
                    self.flatten_emitted_block_exprs(s);
                }
            }
            Stmt::SwitchStmt { cases, .. } => {
                for s in cases.iter_mut() {
                    self.flatten_emitted_block_exprs(s);
                }
            }
            Stmt::CaseStmt { body, .. } | Stmt::CompileValidation { body, .. } => {
                for s in body.iter_mut() {
                    self.flatten_emitted_block_exprs(s);
                }
            }
            _ => {}
        }
    }

    /// Constant-fold expressions inside an emitted statement using the
    /// compile-time interpreter. Runtime calls (println, map.insert, ...)
    /// are left untouched.
    fn fold_emitted_stmt(&mut self, stmt: &mut Stmt) -> Result<(), String> {
        match stmt {
            Stmt::ExpressionStmt(e) | Stmt::CallStmt(e) => {
                self.fold_emitted_expr(e)?;
            }
            Stmt::ReturnStmt(Some(e)) => {
                self.fold_emitted_expr(e)?;
            }
            Stmt::ReassignStmt { value, .. } => {
                self.fold_emitted_expr(value)?;
            }
            Stmt::Declaration(Decl::VarDecl { value, .. })
            | Stmt::Declaration(Decl::ArrayDecl { value, .. }) => {
                self.fold_emitted_expr(value)?;
            }
            Stmt::IfStmt {
                condition,
                then_block,
                else_block,
            } => {
                self.fold_emitted_expr(condition)?;
                for s in then_block.iter_mut() {
                    self.fold_emitted_stmt(s)?;
                }
                if let Some(eb) = else_block {
                    for s in eb.iter_mut() {
                        self.fold_emitted_stmt(s)?;
                    }
                }
            }
            Stmt::Splice(inner) | Stmt::Block(inner) | Stmt::ThisBlock(inner) => {
                for s in inner.iter_mut() {
                    self.fold_emitted_stmt(s)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn fold_emitted_expr(&mut self, expr: &mut Expr) -> Result<(), String> {
        // A statement-position call to a known macro must remain intact so
        // `evaluate_ast` can expand it (including recursive self-calls).
        if let Expr::Call { callee, .. } = expr {
            let macro_name = match &**callee {
                Expr::Identifier(id) => Some(id.clone()),
                Expr::NamespaceAccess {
                    namespace,
                    property,
                } => match &**property {
                    Expr::Identifier(p) => Some(format!("{}::{}", namespace, p)),
                    _ => None,
                },
                _ => None,
            };
            if let Some(name) = &macro_name {
                let clean = name.trim_start_matches('$').to_string();
                let short = name.split("::").last().unwrap_or(&name).to_string();
                let resolved = self
                    .macro_aliases
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| name.clone());
                if self.macros.contains_key(&resolved)
                    || self.macros.contains_key(&clean)
                    || self.macros.contains_key(&short)
                {
                    return Ok(());
                }
            }
            if matches!(
                macro_name.as_deref(),
                Some("print") | Some("println") | Some("@c::fast_print") | Some("@c::fast_println")
            ) {
                if let Expr::Call { args, .. } = expr {
                    for arg in args {
                        self.fold_emitted_expr(arg)?;
                    }
                }
                return Ok(());
            }
        }
        // Try to evaluate the whole expression at compile time. If it folds to
        // something different (a literal/array), use the folded value.
        if let Ok(val) = self.eval_expr(&expr.clone()) {
            if val != *expr && is_literal(&val) {
                *expr = val;
                return Ok(());
            }
            if matches!(val, Expr::ArrayLiteral(_)) && val != *expr {
                *expr = val;
                return Ok(());
            }
        }
        match expr {
            Expr::IndexAccess { object, indices } => {
                self.fold_emitted_expr(object)?;
                for i in indices.iter_mut() {
                    self.fold_emitted_expr(i)?;
                }
            }
            Expr::BinaryOp { left, right, .. } => {
                self.fold_emitted_expr(left)?;
                self.fold_emitted_expr(right)?;
            }
            Expr::UnaryOp { operand, .. } => self.fold_emitted_expr(operand)?,
            Expr::Call { args, .. } => {
                for a in args.iter_mut() {
                    self.fold_emitted_expr(a)?;
                }
            }
            Expr::Instantiate { target, args } => {
                self.fold_emitted_expr(target)?;
                for a in args.iter_mut() {
                    self.fold_emitted_expr(a)?;
                }
            }
            Expr::ArrayLiteral(elems) => {
                for e in elems.iter_mut() {
                    self.fold_emitted_expr(e)?;
                }
            }
            Expr::ObjectLiteral(stmts) => {
                for s in stmts.iter_mut() {
                    self.fold_emitted_stmt(s)?;
                }
            }
            Expr::PropertyAccess { object, .. } => self.fold_emitted_expr(object)?,
            Expr::Cast { expr: inner, .. } => self.fold_emitted_expr(inner)?,
            _ => {}
        }
        Ok(())
    }

    fn exec_macro_stmts(
        &mut self,
        stmts: &[Stmt],
        emit: &mut Vec<Stmt>,
        locals: &mut Vec<HashMap<String, Expr>>,
        depth: usize,
    ) -> Result<MacroFlow, String> {
        for stmt in stmts {
            match self.exec_macro_stmt(stmt, emit, locals, depth)? {
                MacroFlow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(MacroFlow::Normal)
    }

    fn exec_macro_stmt(
        &mut self,
        stmt: &Stmt,
        emit: &mut Vec<Stmt>,
        locals: &mut Vec<HashMap<String, Expr>>,
        depth: usize,
    ) -> Result<MacroFlow, String> {
        match stmt {
            // `in { ... }` — inject statements, continue execution.
            Stmt::Splice(inner) => {
                self.emit_macro_stmts(inner, emit, locals, depth)?;
                Ok(MacroFlow::Normal)
            }
            // `return in { ... }` — inject statements. Inside a compile-time
            // loop this accumulates across iterations and execution of the
            // loop body continues; outside a loop it returns from the macro.
            Stmt::ReturnStmt(Some(Expr::BlockExpr { statements, .. })) => {
                self.emit_macro_stmts(statements, emit, locals, depth)?;
                if depth > 0 {
                    Ok(MacroFlow::Normal)
                } else {
                    Ok(MacroFlow::ReturnIn)
                }
            }
            Stmt::ReturnStmt(opt) => {
                if let Some(e) = opt {
                    let _ = self.eval_expr(e)?;
                }
                Ok(MacroFlow::ReturnValue)
            }
            Stmt::IfStmt {
                condition,
                then_block,
                else_block,
            } => {
                let cond_val = self.eval_expr(condition)?;
                let is_true = matches!(cond_val, Expr::LiteralBool(true));
                let branch = if is_true {
                    Some(then_block)
                } else {
                    else_block.as_ref()
                };
                if let Some(b) = branch {
                    return self.exec_macro_stmts(b, emit, locals, depth);
                }
                Ok(MacroFlow::Normal)
            }
            Stmt::ForInStmt {
                item,
                iterable,
                body,
            } => {
                let elements = self.eval_macro_iterable(iterable)?;
                let var_name = match &**item {
                    Stmt::Declaration(Decl::VarDecl { name, .. }) => Some(name.clone()),
                    Stmt::ExpressionStmt(Expr::Identifier(name)) => Some(name.clone()),
                    _ => None,
                };
                if let Some(var_name) = var_name {
                    for elem in elements {
                        self.macro_define(&var_name, elem, locals);
                        match self.exec_macro_either_block(body, emit, locals, depth + 1)? {
                            LoopSignal::Normal | LoopSignal::Continue | LoopSignal::ReturnIn => {}
                            LoopSignal::Break => break,
                            LoopSignal::ReturnValue => return Ok(MacroFlow::ReturnValue),
                        }
                    }
                }
                Ok(MacroFlow::Normal)
            }
            Stmt::ForStmt {
                init,
                condition,
                increment,
                body,
            } => {
                self.env.push_scope();
                locals.push(HashMap::new());
                if let Some(init_stmt) = init {
                    let _ = self.exec_macro_stmt(init_stmt, emit, locals, depth)?;
                }
                let mut iterations = 0usize;
                let mut signal = LoopSignal::Normal;
                while iterations < 100_000 {
                    iterations += 1;
                    if let Some(cond) = condition {
                        let cond_val = self.eval_expr(cond)?;
                        if !matches!(cond_val, Expr::LiteralBool(true)) {
                            break;
                        }
                    }
                    signal = self.exec_macro_either_block(body, emit, locals, depth + 1)?;
                    match signal {
                        LoopSignal::Break | LoopSignal::ReturnValue => break,
                        _ => {}
                    }
                    if let Some(inc) = increment {
                        let _ = self.exec_macro_stmt(inc, emit, locals, depth)?;
                    }
                }
                locals.pop();
                self.env.pop_scope();
                match signal {
                    LoopSignal::ReturnValue => Ok(MacroFlow::ReturnValue),
                    _ => Ok(MacroFlow::Normal),
                }
            }
            Stmt::WhileStmt { condition, body } => {
                let mut iterations = 0usize;
                let mut signal = LoopSignal::Normal;
                while iterations < 100_000 {
                    iterations += 1;
                    let cond_val = self.eval_expr(condition)?;
                    if !matches!(cond_val, Expr::LiteralBool(true)) {
                        break;
                    }
                    signal = self.exec_macro_either_block(body, emit, locals, depth + 1)?;
                    if matches!(signal, LoopSignal::Break | LoopSignal::ReturnValue) {
                        break;
                    }
                }
                match signal {
                    LoopSignal::ReturnValue => Ok(MacroFlow::ReturnValue),
                    _ => Ok(MacroFlow::Normal),
                }
            }
            Stmt::LoopStmt { count, body } => {
                let limit = match count {
                    Some(c) => match self.eval_expr(c)? {
                        Expr::LiteralInt(n) if n > 0 => n as usize,
                        _ => 0,
                    },
                    None => 100_000,
                };
                let mut signal = LoopSignal::Normal;
                for _ in 0..limit {
                    signal = self.exec_macro_either_block(body, emit, locals, depth + 1)?;
                    if matches!(signal, LoopSignal::Break | LoopSignal::ReturnValue) {
                        break;
                    }
                }
                match signal {
                    LoopSignal::ReturnValue => Ok(MacroFlow::ReturnValue),
                    _ => Ok(MacroFlow::Normal),
                }
            }
            Stmt::DoWhileStmt { body, condition } => {
                let mut iterations = 0usize;
                let mut signal: LoopSignal;
                loop {
                    signal = self.exec_macro_either_block(body, emit, locals, depth + 1)?;
                    if matches!(signal, LoopSignal::Break | LoopSignal::ReturnValue) {
                        break;
                    }
                    iterations += 1;
                    if iterations >= 100_000 {
                        break;
                    }
                    let cond_val = self.eval_expr(condition)?;
                    if !matches!(cond_val, Expr::LiteralBool(true)) {
                        break;
                    }
                }
                match signal {
                    LoopSignal::ReturnValue => Ok(MacroFlow::ReturnValue),
                    _ => Ok(MacroFlow::Normal),
                }
            }
            Stmt::Declaration(Decl::VarDecl { name, value, .. })
            | Stmt::Declaration(Decl::ArrayDecl { name, value, .. }) => {
                let val = self.eval_expr(value)?;
                self.macro_define(name, val, locals);
                Ok(MacroFlow::Normal)
            }
            Stmt::ReassignStmt { target, value, op } => {
                if op == "=" {
                    if let Expr::Identifier(name) = target {
                        let val = self.eval_expr(value)?;
                        self.macro_assign(name, val, locals)?;
                        return Ok(MacroFlow::Normal);
                    }
                }
                // Delegate compound/index reassignments to the general evaluator.
                let _ = self.eval_stmt(stmt)?;
                Ok(MacroFlow::Normal)
            }
            Stmt::ExpressionStmt(e) | Stmt::CallStmt(e) => {
                if let Expr::InPlaceBlock { body } = e {
                    return self.exec_macro_stmts(body, emit, locals, depth);
                }
                if let Expr::PostfixUpdate { left, operator } = e {
                    if let Expr::Identifier(name) = &**left {
                        if let Ok(cur) = self.env.get(name) {
                            let next = match (operator.as_str(), &cur) {
                                ("++", Expr::LiteralInt(n)) => Expr::LiteralInt(n + 1),
                                ("--", Expr::LiteralInt(n)) => Expr::LiteralInt(n - 1),
                                ("++", Expr::LiteralFloat(n)) => Expr::LiteralFloat(n + 1.0),
                                ("--", Expr::LiteralFloat(n)) => Expr::LiteralFloat(n - 1.0),
                                _ => cur,
                            };
                            self.macro_assign(name, next, locals)?;
                        }
                        return Ok(MacroFlow::Normal);
                    }
                }
                // Compile-time side effects only; never emitted.
                let _ = self.eval_expr(e)?;
                Ok(MacroFlow::Normal)
            }
            Stmt::SwitchStmt {
                condition, cases, ..
            } => {
                let cond_val = self.eval_expr(condition)?;
                for case in cases {
                    if let Stmt::CaseStmt { option, body, .. } = case {
                        let is_default = matches!(option, Expr::Identifier(id) if id == "void");
                        let arm_matches = if is_default {
                            true
                        } else {
                            let option_val = self.eval_expr(option)?;
                            option_val == cond_val
                        };
                        if arm_matches {
                            return self.exec_macro_stmts(body, emit, locals, depth);
                        }
                    }
                }
                Ok(MacroFlow::Normal)
            }
            Stmt::BreakStmt => Ok(MacroFlow::Break),
            Stmt::ContinueStmt => Ok(MacroFlow::Continue),
            Stmt::Block(inner) | Stmt::ThisBlock(inner) => {
                self.exec_macro_stmts(inner, emit, locals, depth)
            }
            _ => Ok(MacroFlow::Normal),
        }
    }

    fn exec_macro_either_block(
        &mut self,
        body: &EitherBlock,
        emit: &mut Vec<Stmt>,
        locals: &mut Vec<HashMap<String, Expr>>,
        depth: usize,
    ) -> Result<LoopSignal, String> {
        match body {
            EitherBlock::Inline(stmts) => {
                match self.exec_macro_stmts(stmts, emit, locals, depth)? {
                    MacroFlow::Normal => Ok(LoopSignal::Normal),
                    MacroFlow::Break => Ok(LoopSignal::Break),
                    MacroFlow::Continue => Ok(LoopSignal::Continue),
                    MacroFlow::ReturnIn => Ok(LoopSignal::ReturnIn),
                    MacroFlow::ReturnValue => Ok(LoopSignal::ReturnValue),
                }
            }
            EitherBlock::External(expr) => {
                self.eval_expr(expr)?;
                Ok(LoopSignal::Normal)
            }
        }
    }

    /// Evaluate an iterable expression at compile time into a list of elements.
    /// Supports array literals, compile-time arrays, and `range(...)` calls
    /// (including the `0..n` syntax lowered by the std::range infix macro).
    fn eval_macro_iterable(&mut self, expr: &Expr) -> Result<Vec<Expr>, String> {
        let mut e = expr.clone();
        self.fold_expr(&mut e)?;
        let val = self.eval_expr(&e).unwrap_or_else(|_| e.clone());
        match val {
            Expr::ArrayLiteral(elems) => Ok(elems),
            Expr::Identifier(name) => match self.env.get_ref(&name) {
                Some(Expr::ArrayLiteral(elems)) => Ok(elems.clone()),
                _ => Ok(Vec::new()),
            },
            Expr::Call { callee, args, .. } => {
                let is_range = matches!(&*callee, Expr::Identifier(id) if id == "range")
                    || matches!(
                        &*callee,
                        Expr::NamespaceAccess { property, .. }
                            if matches!(&**property, Expr::Identifier(id) if id == "range")
                    );
                if is_range {
                    return self.eval_range_call(&args);
                }
                Ok(Vec::new())
            }
            _ => Ok(Vec::new()),
        }
    }

    fn eval_range_call(&mut self, args: &[Expr]) -> Result<Vec<Expr>, String> {
        fn as_int(e: &Expr) -> Option<i128> {
            match e {
                Expr::LiteralInt(n) => Some(*n),
                Expr::LiteralChar(c) => Some(*c as i128),
                _ => None,
            }
        }
        fn as_char(e: &Expr) -> Option<char> {
            match e {
                Expr::LiteralChar(c) => Some(*c),
                _ => None,
            }
        }
        let start = args.first().and_then(as_int).unwrap_or(0);
        let end = args.get(1).and_then(as_int).unwrap_or(0);
        let step = args.get(2).and_then(as_int).unwrap_or(1);
        let mut out = Vec::new();
        if step <= 0 || end <= start {
            return Ok(out);
        }
        let is_char = args.first().map(as_char).flatten().is_some();
        let mut cur = start;
        while cur < end {
            if is_char {
                if let Some(c) = char::from_u32(cur as u32) {
                    out.push(Expr::LiteralChar(c));
                }
            } else {
                out.push(Expr::LiteralInt(cur));
            }
            cur += step;
        }
        Ok(out)
    }
}
