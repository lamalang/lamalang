use crate::frontend::parser::ast::{
    BaseType, Decl, EitherBlock, EnumVariantPayload, Expr, ForeignChunk, ForeignKind,
    HandleMethods, Stmt,
};
use crate::middle_end::interpreter::error::{ControlFlow, InterpreterError};
use crate::middle_end::interpreter::fast_type::FastType;
use crate::middle_end::interpreter::ffi::{FfiRegistry, FfiSignature, FfiType};
use crate::middle_end::interpreter::program::{ProgramTables, base_type_name, fn_value};
use crate::middle_end::interpreter::value::{EnvFrame, Frame, FunctionValue, RefTarget, Value};
use crate::middle_end::semantic::handle_resolver::op_to_handle;
use indexmap::IndexMap;
use std::cell::RefCell;
use std::rc::Rc;

static INTERPRETER_TIME_START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

pub struct ValueInterpreter {
    pub tables: Rc<ProgramTables>,
    pub root: EnvFrame,
    /// Return type of the function currently executing; `return` of a
    /// `share`-typed wrapper applies counted-copy semantics.
    current_return_type: Option<BaseType>,
    drop_depth: usize,
    expr_depth: usize,
    copy_depth: usize,
    stmt_depth: usize,
    handle_depth: usize,
    active_handles: Vec<String>,
    pending_goto: Option<String>,
    lvalue_context_depth: usize,
    /// Stack of namespaces of the functions currently executing; unqualified
    /// calls resolve `namespace::name` before the global table.
    call_namespaces: Vec<Option<String>>,
    ffi: FfiRegistry,
    /// Program ASTs retained so `thread::spawn` can run a lama closure on a
    /// fresh interpreter instance inside a real OS thread.
    main_ast: Vec<Stmt>,
    module_asts: Vec<(String, Vec<Stmt>)>,
    /// Join handles for interpreter-spawned threads; the `void*` handle the
    /// `Thread` wrapper stores is a 1-based index into this vec.
    threads: Vec<std::thread::JoinHandle<()>>,
}

/// `FunctionValue` is `!Send` only via `closure_env`. `native_thread_spawn`
/// rejects closures that reference captured locals and clears the proven
/// unused environment before wrapping, so no live `Rc` state crosses threads.
struct SendFunction(FunctionValue);
unsafe impl Send for SendFunction {}

impl ValueInterpreter {
    pub fn new(main: &[Stmt], modules: &[(String, Vec<Stmt>)]) -> Self {
        Self {
            tables: ProgramTables::collect(main, modules),
            root: Rc::new(RefCell::new(Frame::default())),
            current_return_type: None,
            drop_depth: 0,
            expr_depth: 0,
            copy_depth: 0,
            stmt_depth: 0,
            handle_depth: 0,
            active_handles: Vec::new(),
            pending_goto: None,
            lvalue_context_depth: 0,
            call_namespaces: Vec::new(),
            ffi: FfiRegistry::new(),
            main_ast: main.to_vec(),
            module_asts: modules.to_vec(),
            threads: Vec::new(),
        }
    }

    pub fn run(&mut self) -> Result<Value, InterpreterError> {
        // Drop handles and `del` chains recurse through the full eval
        // machinery once per owned node/field (e.g. `list::drop` ->
        // `del this.next` -> node `drop` -> ...). In debug builds each
        // nested level costs ~100 KiB of stack, so even short linked
        // lists overflow the default 8 MiB thread stack. The interpreter
        // state is `Rc`-based (`!Send`), but a scoped worker thread gives
        // it a dedicated large stack; the `&mut` handoff is joined before
        // this function returns, so no concurrent access is possible.
        struct SendPtr<'a>(&'a mut ValueInterpreter);
        unsafe impl Send for SendPtr<'_> {}
        impl SendPtr<'_> {
            fn run(self) -> Result<Value, InterpreterError> {
                self.0.run_inner()
            }
        }
        struct SendOut(Result<Value, InterpreterError>);
        unsafe impl Send for SendOut {}
        let this = SendPtr(self);
        std::thread::scope(|scope| {
            let worker = std::thread::Builder::new()
                .stack_size(256 * 1024 * 1024)
                .spawn_scoped(scope, move || SendOut(this.run()))
                .expect("failed to spawn interpreter worker thread");
            worker
                .join()
                .unwrap_or_else(|payload| std::panic::resume_unwind(payload))
                .0
        })
    }

    fn run_inner(&mut self) -> Result<Value, InterpreterError> {
        for declaration in self.tables.global_declarations.clone() {
            match self.eval_stmt(&Stmt::Declaration(declaration), self.root.clone())? {
                ControlFlow::Normal(_) => {}
                ControlFlow::Return(_) => {
                    return Err(InterpreterError::new(
                        "return cannot escape a global initializer",
                    ));
                }
                ControlFlow::Break | ControlFlow::Continue => {
                    return Err(InterpreterError::new(
                        "loop control cannot escape a global initializer",
                    ));
                }
                ControlFlow::Throw(value) => {
                    return Err(InterpreterError::new(format!(
                        "uncaught exception in global initializer: {value}"
                    )));
                }
            }
        }
        if let Some(main) = self.tables.function("main", 0) {
            return match self.call_function(main, Vec::new())? {
                ControlFlow::Normal(value) | ControlFlow::Return(value) => Ok(value),
                ControlFlow::Throw(value) => Err(InterpreterError::new(format!(
                    "uncaught exception: {value}"
                ))),
                ControlFlow::Break | ControlFlow::Continue => {
                    Err(InterpreterError::new("loop control escaped main"))
                }
            };
        }
        Err(InterpreterError::new(
            "interpreter backend could not find main()",
        ))
    }

    fn call_function(
        &mut self,
        function: FunctionValue,
        args: Vec<Value>,
    ) -> Result<ControlFlow, InterpreterError> {
        self.invoke_function(function, None, args)
    }

    /// Invokes a function or method. `this_value` is bound as `this` for
    /// method/handle dispatch; plain functions pass `None`.
    fn invoke_function(
        &mut self,
        function: FunctionValue,
        this_value: Option<Value>,
        args: Vec<Value>,
    ) -> Result<ControlFlow, InterpreterError> {
        let frame = function
            .closure_env
            .as_ref()
            .map(Frame::child)
            .unwrap_or_else(|| Frame::child(&self.root));
        let receiver_type_name = this_value.as_ref().and_then(|value| match value.deref() {
            Value::Struct { type_name, .. }
            | Value::Enum {
                enum_name: type_name,
                ..
            } => Some(type_name.clone()),
            Value::Type(type_node) => Some(type_node.as_str()),
            _ => None,
        });
        let receiver_type_arguments = this_value
            .as_ref()
            .and_then(|value| match value.deref() {
                Value::Struct { type_name, .. }
                | Value::Enum {
                    enum_name: type_name,
                    ..
                } => Some(match BaseType::from_str(&type_name) {
                    BaseType::Blueprint { generics, .. }
                    | BaseType::Struct { generics, .. }
                    | BaseType::Enum { generics, .. } => generics,
                    _ => Vec::new(),
                }),
                Value::Type(type_node) => Some(match type_node {
                    BaseType::Blueprint { generics, .. }
                    | BaseType::Struct { generics, .. }
                    | BaseType::Enum { generics, .. } => generics,
                    _ => Vec::new(),
                }),
                _ => None,
            })
            .unwrap_or_default();
        for (generic, actual) in function.generics.iter().zip(receiver_type_arguments.iter()) {
            if let BaseType::GenericParam(name) = generic {
                Frame::define(&frame, name, Value::Type(actual.clone()));
                if let Some((_, name)) = name.rsplit_once("::") {
                    Frame::define(&frame, name, Value::Type(actual.clone()));
                }
            }
        }
        // Fill omitted trailing generic arguments from declared type defaults
        // so default-parameter expressions such as `Tag.default()` can bind
        // the generic parameter `Tag`.
        if let Some(ref rtn) = receiver_type_name {
            let base = base_type_name(rtn);
            let defaults: Vec<(String, BaseType)> = match self.tables.structs.get(base) {
                Some(Decl::StructDecl { generic_defaults, .. }) => generic_defaults.clone(),
                _ => match self.tables.blueprints.get(base) {
                    Some(Decl::BlueprintDecl { generic_defaults, .. }) => generic_defaults.clone(),
                    _ => Vec::new(),
                },
            };
            for (index, generic) in function.generics.iter().enumerate() {
                if index < receiver_type_arguments.len() {
                    continue;
                }
                let param_name = match generic {
                    BaseType::GenericParam(name) => Some(name.as_str()),
                    BaseType::Blueprint { name, .. } => Some(name.as_str()),
                    _ => None,
                };
                if let Some(param_name) = param_name
                    && let Some((_, default)) = defaults.iter().find(|(name, _)| name == param_name)
                {
                    Frame::define(&frame, param_name, Value::Type(default.clone()));
                }
            }
        }
        if let Some(this_value) = this_value {
            Frame::define(&frame, "this", this_value);
        }
        let saved_return_type = self
            .current_return_type
            .replace(function.return_type.clone());
        for (index, param) in function.params.iter().enumerate() {
            let value = if param.is_variadic {
                Value::Array(Rc::new(RefCell::new(
                    args.iter().skip(index).cloned().collect(),
                )))
            } else if let Some(value) = args.get(index) {
                value.clone()
            } else if let Some(default_value) = param.default_value.as_ref() {
                self.eval_expr(default_value, frame.clone())?
            } else {
                Value::Undefined
            };
            // Argument values arrive already owned for structs/enums: call
            // sites copy lvalue composites, while arrays are copied here so
            // FFI/extern buffer pass-through (`auto`/pointer parameters) can
            // still share storage with the caller. Scalar args are coerced to
            // the declared parameter type (e.g. `char` -> `int`).
            let value = if matches!(value, Value::Array(_))
                && !param.is_variadic
                && !Self::param_shares_array_storage(&param.type_node)
            {
                self.share_copy_deep(value, &frame)?
            } else {
                value
            };
            Frame::define_typed(
                &frame,
                &param.name,
                self.coerce_to_type(value, &param.type_node),
                param.type_node.clone(),
            );
        }
        self.call_namespaces.push(function.namespace.clone());
        let result = if function.labels.is_empty() {
            self.eval_block(&function.body, frame)
        } else {
            self.run_label_state_machine(&function, frame)
        };
        self.call_namespaces.pop();
        self.current_return_type = saved_return_type;
        result
    }

    fn run_label_state_machine(
        &mut self,
        function: &FunctionValue,
        frame: EnvFrame,
    ) -> Result<ControlFlow, InterpreterError> {
        let labels = function
            .labels
            .iter()
            .filter_map(|decl| match decl {
                Decl::LabelDecl {
                    name,
                    max_runs,
                    body,
                } => Some((
                    name.trim_start_matches('@').to_string(),
                    max_runs.as_deref().cloned(),
                    body.clone(),
                )),
                _ => None,
            })
            .collect::<Vec<_>>();
        if labels.is_empty() {
            return self.eval_block(&function.body, frame);
        }

        let mut run_counts = vec![0usize; labels.len()];
        let result = (|| {
            let mut state = 0usize;
            for _ in 0..100_000 {
                let Some((name, max_runs, body)) = labels.get(state) else {
                    return Err(InterpreterError::new(format!(
                        "label state {state} is not defined in function '{}'",
                        function.name
                    )));
                };

                if let Some(max_runs) = max_runs {
                    let limit = self
                        .eval_expr(max_runs, frame.clone())
                        .ok()
                        .and_then(|value| Self::value_to_usize(&value))
                        .ok_or_else(|| {
                            InterpreterError::new(format!(
                                "label '{name}' has an invalid run limit"
                            ))
                        })?;
                    run_counts[state] = run_counts[state].saturating_add(1);
                    if run_counts[state] > limit {
                        return Err(InterpreterError::panic(
                            format!("Label limit exceeded for '@{name}' (at :0:0)"),
                            5,
                        ));
                    }
                }

                self.pending_goto = None;
                let label_frame = Frame::child(&frame);
                let flow = self.eval_block(body, label_frame)?;
                if let Some(target) = self.pending_goto.take() {
                    state = labels
                        .iter()
                        .position(|(label, _, _)| label == &target)
                        .ok_or_else(|| {
                            InterpreterError::new(format!(
                                "goto target '@{target}' is not defined in function '{}'",
                                function.name
                            ))
                        })?;
                    continue;
                }
                match flow {
                    ControlFlow::Return(value) => return Ok(ControlFlow::Return(value)),
                    ControlFlow::Throw(value) => return Ok(ControlFlow::Throw(value)),
                    ControlFlow::Continue if state + 1 < labels.len() => state += 1,
                    ControlFlow::Continue => {
                        return Ok(ControlFlow::Return(
                            self.eval_default(&function.return_type, frame.clone())?,
                        ));
                    }
                    ControlFlow::Break | ControlFlow::Normal(_) => {
                        return self.run_label_leave(function, &frame);
                    }
                }
            }
            Err(InterpreterError::new(format!(
                "label state machine in '{}' exceeded its transition limit",
                function.name
            )))
        })();
        self.pending_goto = None;
        let returned = match &result {
            Ok(ControlFlow::Return(value)) => Some(value),
            _ => None,
        };
        let drops = self.run_scope_drops(&frame, returned);
        match (result, drops) {
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(error),
            (Ok(value), Ok(())) => Ok(value),
        }
    }

    fn run_label_leave(
        &mut self,
        function: &FunctionValue,
        frame: &EnvFrame,
    ) -> Result<ControlFlow, InterpreterError> {
        let leave_handler = function
            .handle_block
            .iter()
            .find(|decl| matches!(decl, Decl::FnDecl { name, .. } if name == "leave"))
            .and_then(fn_value);
        if let Some(mut leave_handler) = leave_handler {
            leave_handler.closure_env = Some(frame.clone());
            let receiver = Frame::get(frame, "this");
            let flow = self.invoke_function(leave_handler, receiver, Vec::new())?;
            return match flow {
                ControlFlow::Normal(_) => Ok(ControlFlow::Return(
                    self.eval_default(&function.return_type, frame.clone())?,
                )),
                other => Ok(other),
            };
        }
        Ok(ControlFlow::Return(
            self.eval_default(&function.return_type, frame.clone())?,
        ))
    }

    /// Coerces a scalar argument/local to its declared type, matching the
    /// implicit conversions the C99/C++ backends get for free (e.g. `char`
    /// arguments bound to `int` parameters, `int` literals to `float`).
    /// Non-scalar or already-matching values pass through unchanged.
    fn coerce_to_type(&self, value: Value, type_node: &BaseType) -> Value {
        let char_code = |c: char| c as u32 as i128;
        match (value, type_node) {
            (Value::Char(c), BaseType::Int(_) | BaseType::ISize) => Value::Int(char_code(c)),
            (Value::Char(c), BaseType::UInt(_) | BaseType::USize) => {
                Value::UInt(char_code(c) as u128)
            }
            (Value::Char(c), BaseType::Float(_)) => Value::Float(c as u32 as f64),
            (Value::Int(v), BaseType::UInt(_) | BaseType::USize) if v >= 0 => {
                Value::UInt(v as u128)
            }
            (Value::UInt(v), BaseType::Int(_) | BaseType::ISize) => Value::Int(v as i128),
            (Value::Int(v), BaseType::Float(_)) => Value::Float(v as f64),
            (Value::UInt(v), BaseType::Float(_)) => Value::Float(v as f64),
            (Value::Float(v), BaseType::Int(_)) => Value::Int(v as i128),
            (Value::Int(v), BaseType::Char) => char::from_u32(v as u32)
                .map(Value::Char)
                .unwrap_or(Value::Int(v)),
            // `char[] as ustr`: the buffer holds UTF-8 bytes; decode them
            // into code points (invalid/truncated sequences become U+FFFD,
            // matching the C99/C++ runtimes). The interpreter stores `ustr`
            // as a UTF-8 `Str`, so lossy decoding normalizes correctly.
            (Value::Array(items), BaseType::UStr) => {
                let mut bytes: Vec<u8> = Vec::new();
                for item in items.borrow().iter() {
                    let byte = match item.deref() {
                        Value::Char(c) => c as u32 as u8,
                        Value::Int(v) => v.clamp(0, 255) as u8,
                        Value::UInt(v) => v.min(255) as u8,
                        _ => 0,
                    };
                    if byte == 0 {
                        break;
                    }
                    bytes.push(byte);
                }
                Value::Str(String::from_utf8_lossy(&bytes).into_owned())
            }
            // `char[]`/`uchar[]` -> `str`/`ustr`: string arrays decay to the
            // scalar string representation, stopping at the first NUL.
            (ref value @ Value::Array(ref items), BaseType::Str)
                if value.is_string_array() =>
            {
                let mut out = String::new();
                for item in items.borrow().iter() {
                    match item.deref() {
                        Value::Char('\0') | Value::Int(0) => break,
                        Value::Char(c) => out.push(c),
                        Value::Str(fragment) => out.push_str(&fragment),
                        _ => {}
                    }
                }
                Value::Str(out)
            }
            (other, _) => other,
        }
    }

    /// True when `type_node` names a struct/blueprint with a `share`
    /// directive (reference-counted copy semantics).
    fn is_share_typed(&self, type_node: &BaseType) -> bool {
        let name = match type_node {
            BaseType::Struct { name, .. }
            | BaseType::Blueprint { name, .. }
            | BaseType::Enum { name, .. } => name.as_str(),
            _ => return false,
        };
        self.tables.share_directive(name).is_some()
    }

    fn eval_block(
        &mut self,
        body: &[Stmt],
        frame: EnvFrame,
    ) -> Result<ControlFlow, InterpreterError> {
        let result = self.eval_block_contents(body, frame.clone());
        // Every lexical scope exit runs `drop` handles for share-carrying
        // locals in reverse declaration order. A `return`ed local is
        // protected: the caller now owns the (copied) value.
        let returned = match &result {
            Ok(ControlFlow::Return(value)) => Some(value),
            _ => None,
        };
        if let Err(drop_error) = self.run_scope_drops(&frame, returned)
            && result.is_ok()
        {
            return Err(drop_error);
        }
        result
    }

    fn eval_block_contents(
        &mut self,
        body: &[Stmt],
        frame: EnvFrame,
    ) -> Result<ControlFlow, InterpreterError> {
        let mut result = Ok(ControlFlow::Normal(Value::Void));
        for statement in body {
            match self.eval_stmt(statement, frame.clone()) {
                Ok(ControlFlow::Normal(_)) if self.pending_goto.is_some() => break,
                Ok(ControlFlow::Normal(_)) => {}
                Ok(flow) => {
                    result = Ok(flow);
                    break;
                }
                Err(error) => {
                    result = Err(error);
                    break;
                }
            }
        }
        result
    }

    /// Runs the `drop` handle of every local in `frame` whose type declares
    /// one, in reverse declaration order. `this` is skipped: the receiver is
    /// owned by the caller's scope, not this frame.
    fn run_scope_drops(
        &mut self,
        frame: &EnvFrame,
        protected: Option<&Value>,
    ) -> Result<(), InterpreterError> {
        let slots: Vec<(String, Rc<RefCell<Value>>)> = {
            let borrowed = frame.borrow();
            borrowed
                .values
                .iter()
                .rev()
                .map(|(name, slot)| (name.clone(), slot.clone()))
                .collect()
        };
        for (name, slot) in slots {
            if name == "this" {
                continue;
            }
            let value = slot.borrow().clone();
            if protected.is_some_and(|returned| Self::same_owned_value(&value, returned)) {
                continue;
            }
            self.drop_value_deep(&value)?;
            *slot.borrow_mut() = Value::Undefined;
        }
        Ok(())
    }

    fn same_owned_value(left: &Value, right: &Value) -> bool {
        match (left.deref(), right.deref()) {
            (
                Value::Struct {
                    type_name: left_type,
                    fields: left,
                },
                Value::Struct {
                    type_name: right_type,
                    fields: right,
                },
            ) => {
                if Rc::ptr_eq(&left, &right) || left_type != right_type {
                    return Rc::ptr_eq(&left, &right);
                }
                let left = left.borrow();
                let right = right.borrow();
                left.iter().any(|(name, value)| {
                    matches!(
                        (value.deref(), right.get(name).map(Value::deref)),
                        (Value::UInt(a), Some(Value::UInt(b))) if a != 0 && a == b
                    )
                })
            }
            (Value::Array(left), Value::Array(right)) => Rc::ptr_eq(&left, &right),
            _ => false,
        }
    }

    fn eval_stmt(
        &mut self,
        statement: &Stmt,
        frame: EnvFrame,
    ) -> Result<ControlFlow, InterpreterError> {
        self.stmt_depth += 1;
        if self.stmt_depth > 500 {
            panic!("eval_stmt recursion too deep: {statement:?}");
        }
        let result = self.eval_stmt_inner(statement, frame);
        self.stmt_depth -= 1;
        result
    }

    fn eval_stmt_inner(
        &mut self,
        statement: &Stmt,
        frame: EnvFrame,
    ) -> Result<ControlFlow, InterpreterError> {
        match statement {
            Stmt::Splice(items) => self.eval_block_contents(items, frame),
            Stmt::Block(items) | Stmt::ThisBlock(items) => {
                self.eval_block(items, Frame::child(&frame))
            }
            Stmt::Declaration(Decl::FnDecl { .. }) => Ok(ControlFlow::Normal(Value::Void)),
            Stmt::Declaration(Decl::BlockDecl {
                name,
                return_type,
                statements,
                ..
            }) => {
                Frame::define(
                    &frame,
                    name,
                    Value::Function(FunctionValue {
                        name: name.clone(),
                        namespace: self.call_namespaces.last().cloned().flatten(),
                        generics: Vec::new(),
                        params: Vec::new(),
                        body: statements.clone(),
                        labels: Vec::new(),
                        handle_block: Vec::new(),
                        closure_env: Some(frame.clone()),
                        return_type: return_type.clone().unwrap_or(BaseType::Void),
                    }),
                );
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::Declaration(Decl::VarDecl {
                name,
                type_node,
                assign_op,
                value,
                ..
            }) => {
                // `T x;` / `T x = T.default()` materialize the type's
                // default value; `Default(None)` takes the declared type.
                if matches!(value, Expr::Default(_)) {
                    let default_ty = match value {
                        Expr::Default(Some(ty)) => ty.clone(),
                        _ => type_node.clone(),
                    };
                    let val = self.eval_default(&default_ty, frame.clone())?;
                    Frame::define_typed(&frame, name, val, type_node.clone());
                    return Ok(ControlFlow::Normal(Value::Void));
                }
                if matches!(value, Expr::ArrayLiteral(elements) if elements.is_empty())
                    && !matches!(type_node, BaseType::Array { .. })
                {
                    let val = self.eval_default(type_node, frame.clone())?;
                    Frame::define_typed(&frame, name, val, type_node.clone());
                    return Ok(ControlFlow::Normal(Value::Void));
                }
                let mut val = match value {
                    Expr::ObjectLiteral(fields) => {
                        self.eval_object_literal(fields, &type_node.as_str(), frame.clone())?
                    }
                    _ => self.eval_expr(value, frame.clone())?,
                };
                if matches!(
                    type_node,
                    BaseType::Enum { .. } | BaseType::Blueprint { .. }
                ) && let Value::Enum { enum_name, .. } = &mut val
                {
                    *enum_name = type_node.as_str();
                }
                // Scalar boundary coercions (`char[]` -> `str`, numeric
                // widening) match the call-parameter path below.
                val = self.coerce_to_type(val, type_node);
                // Declaration assign-ops dispatch `*_assign` handles:
                // `T x -> v` runs `arrow_assign`, `T x = v` runs
                // `equal_assign` when the rhs is not already the declared
                // struct type (e.g. `AssignBox b = 50`).
                let declared_base = base_type_name(&type_node.as_str()).to_string();
                let assign_handle = match assign_op.as_str() {
                    "->" => Some("arrow_assign"),
                    "=" if !matches!(
                        val.deref(),
                        Value::Struct { ref type_name, .. }
                            if base_type_name(type_name) == declared_base
                    ) =>
                    {
                        Some("equal_assign")
                    }
                    _ => None,
                };
                let mut assign_handled = false;
                if let Some(handle_name) = assign_handle
                    && self.tables.method(&declared_base, handle_name, 1).is_some()
                {
                    let mut instance = self.eval_default(type_node, frame.clone())?;
                    let arg = if Self::is_lvalue_expr(value) && Self::is_composite_value(&val) {
                        self.share_copy_deep(val.clone(), &frame)?
                    } else {
                        val.clone()
                    };
                    if let Some(result) = self.try_handle_call(&instance, handle_name, vec![arg])?
                        && !matches!(result, Value::Void)
                    {
                        instance = result;
                    }
                    val = instance;
                    assign_handled = true;
                }
                if !assign_handled {
                    // `share`-typed declarations: `new T(...)` / `&x` wrap the
                    // pointee into the RC control block (`__fl_share_from_*`
                    // equivalent); copying an existing wrapper lvalue runs the
                    // share directive (counted copy / unique steal); rvalues
                    // (calls, literals) already carry a counted reference and
                    // are moved into the slot.
                    if self.is_share_typed(type_node) {
                        let wrapper_name = base_type_name(&type_node.as_str()).to_string();
                        let is_lvalue_copy = matches!(
                            value,
                            Expr::Identifier(_)
                                | Expr::PropertyAccess { .. }
                                | Expr::IndexAccess { .. }
                                | Expr::This
                        ) || matches!(
                            value,
                            Expr::UnaryOp { operator, .. } if operator == "*"
                        );
                        let val_is_wrapper = matches!(
                            val.deref(),
                            Value::Struct { ref type_name, .. }
                                if base_type_name(type_name) == wrapper_name
                        );
                        if is_lvalue_copy && val_is_wrapper {
                            val = self.share_copy_value(val, &frame)?;
                        } else if !val_is_wrapper
                            && (matches!(value, Expr::New { .. } | Expr::Instantiate { .. })
                                || matches!(val, Value::Ref { .. })
                                || matches!(val.deref(), Value::Struct { .. }))
                        {
                            val = self.wrap_share_value(val, value, type_node, frame.clone())?;
                        }
                    }
                    // `T* p = new T(...)` stores a mutable reference to the
                    // freshly allocated pointee.
                    if matches!(type_node, BaseType::RawPointer(_))
                        && matches!(value, Expr::New { .. })
                        && !matches!(val, Value::Ref { .. })
                    {
                        val = Value::Ref {
                            target: RefTarget::Slot(Rc::new(RefCell::new(val))),
                            mutable: true,
                        };
                    }
                    if matches!(type_node, BaseType::Address(_)) {
                        val = match val {
                            Value::Ref { target, .. } => Value::Ref {
                                target,
                                mutable: false,
                            },
                            other => {
                                let target = self
                                    .try_lvalue_target(value, frame.clone())
                                    .unwrap_or(RefTarget::Slot(Rc::new(RefCell::new(other))));
                                Value::Ref {
                                    target,
                                    mutable: false,
                                }
                            }
                        };
                    }
                }
                // Non-`share` composite declarations copy lvalue sources
                // deeply so nested wrappers own fresh field maps; rvalues
                // and `share`-typed slots were already handled above.
                if !assign_handled
                    && !self.is_share_typed(type_node)
                    && Self::is_lvalue_expr(value)
                    && Self::is_composite_value(&val)
                {
                    val = self.share_copy_deep(val, &frame)?;
                }
                Frame::define_typed(&frame, name, val, type_node.clone());
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::Declaration(Decl::ArrayDecl {
                name,
                type_node,
                length,
                value,
                ..
            }) => {
                let value = self.eval_array_decl_value(type_node, length, value, frame.clone())?;
                Frame::define(&frame, name, value);
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::Declaration(Decl::DestructureDecl {
                type_node,
                assignments,
                ..
            }) => {
                for (name, name_type, expr) in assignments {
                    // `int32 a, b, c;` binds each name to its type default.
                    let value = if matches!(expr, Expr::Default(_)) {
                        let default_ty = name_type.clone().unwrap_or_else(|| type_node.clone());
                        let explicit = match expr {
                            Expr::Default(Some(ty)) => Some(ty.clone()),
                            _ => None,
                        };
                        self.eval_default(&explicit.unwrap_or(default_ty), frame.clone())?
                    } else {
                        self.eval_owned(expr, frame.clone())?
                    };
                    Frame::define(&frame, name, value);
                }
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::Declaration(Decl::ObjectDestructureDecl { fields, rhs, .. }) => {
                // `Point { x, y, .. } = expr` binds the named fields of the
                // evaluated struct; `T name;` patterns take the field
                // default when the struct lacks it.
                let object = self.eval_owned(rhs, frame.clone())?.deref();
                let Value::Struct {
                    fields: object_fields,
                    ..
                } = object
                else {
                    return Err(InterpreterError::new(
                        "object destructure requires a struct value",
                    ));
                };
                for (index, (field_type, name)) in fields.iter().enumerate() {
                    if name == "_" {
                        continue;
                    }
                    let value = object_fields
                        .borrow()
                        .get_index(index)
                        .map(|(_, value)| value.clone())
                        .unwrap_or(Value::Undefined);
                    let value = if matches!(value, Value::Undefined) {
                        self.eval_default(field_type, frame.clone())?
                    } else {
                        value
                    };
                    Frame::define(&frame, name, value);
                }
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::ReturnStmt(expr) => {
                let mut value = expr
                    .as_ref()
                    .map(|e| self.eval_expr(e, frame.clone()))
                    .transpose()?
                    .unwrap_or(Value::Void);
                // Generic return types (`-> T`) resolve through the frame's
                // generic bindings so `Option<T>`-typed returns restore the
                // concrete `Option<int32>` name on enum/struct values.
                let return_type = self.current_return_type.clone().map(|rt| {
                    let name = rt.as_str();
                    if !name.contains('<')
                        && !name.contains("::")
                        && let Some(bound) = Frame::get(&frame, &name)
                        && let Value::Type(actual) = bound.deref()
                    {
                        return actual;
                    }
                    rt
                });
                // `-> str`/`-> ustr` returns decay `char[]` buffers to the
                // scalar string representation like the native backends.
                if let Some(rt) = return_type.as_ref()
                    && matches!(rt, BaseType::Str | BaseType::UStr)
                {
                    value = self.coerce_to_type(value, rt);
                }
                if matches!(
                    return_type.as_ref(),
                    Some(
                        BaseType::Enum { .. }
                            | BaseType::Blueprint { .. }
                            | BaseType::Struct { .. }
                    )
                ) && let Value::Enum { enum_name, .. } = &mut value
                {
                    *enum_name = return_type
                        .as_ref()
                        .map(BaseType::as_str)
                        .unwrap_or_else(|| enum_name.clone());
                }
                if let Value::Struct { type_name, .. } = &mut value
                    && let Some(rt) = return_type.as_ref()
                    && base_type_name(type_name) == base_type_name(&rt.as_str())
                {
                    *type_name = rt.as_str();
                }
                if let Some(BaseType::Tuple(fields)) = return_type.as_ref() {
                    let values = match value.deref() {
                        Value::Array(values) => Some(values.borrow().clone()),
                        Value::Tuple(values) => Some(values),
                        _ => None,
                    };
                    if let Some(values) = values
                        && values.len() == fields.len()
                    {
                        let tuple_fields = fields
                            .iter()
                            .enumerate()
                            .map(|(index, (name, _))| {
                                (
                                    name.clone().unwrap_or_else(|| format!("_{index}")),
                                    values[index].clone(),
                                )
                            })
                            .collect::<IndexMap<_, _>>();
                        let type_name = self
                            .current_return_type
                            .as_ref()
                            .and_then(BaseType::tuple_struct_name)
                            .unwrap_or_else(|| "tuple".to_string());
                        value = Value::Struct {
                            type_name,
                            fields: Rc::new(RefCell::new(tuple_fields)),
                        };
                    }
                }
                // Returning an lvalue composite hands the caller a deep
                // copy (nested `share` wrappers get their own field maps
                // and `owners` bumps); rvalues already carry their own
                // reference and move.
                if let Some(e) = expr.as_ref()
                    && Self::is_lvalue_expr(e)
                    && Self::is_composite_value(&value)
                {
                    value = self.share_copy_deep(value, &frame)?;
                }
                Ok(ControlFlow::Return(value))
            }
            Stmt::BreakStmt => Ok(ControlFlow::Break),
            Stmt::ContinueStmt => Ok(ControlFlow::Continue),
            Stmt::LeaveStmt => Ok(ControlFlow::Break),
            Stmt::GotoStmt(target) => {
                let name = match target {
                    Expr::Label(name) | Expr::Identifier(name) => name.clone(),
                    Expr::LiteralString(name) | Expr::LiteralUString(name) => name.clone(),
                    _ => self.eval_expr(target, frame)?.as_string(),
                };
                self.pending_goto = Some(name.trim_start_matches('@').to_string());
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::CallStmt(expr) | Stmt::ExpressionStmt(expr) => {
                Ok(ControlFlow::Normal(self.eval_expr(expr, frame)?))
            }
            Stmt::PanicStmt {
                value: expr,
                file,
                line,
                column,
            } => {
                let value = self.eval_expr(expr, frame)?;
                let (message, code) = self.resolve_panic_payload(&value)?;
                let message = format!("{} (at {}:{}:{})", message, file, line, column);
                Err(InterpreterError::panic(message, code))
            }
            Stmt::DelStmt { target, .. } => {
                // `del x` runs the pointee's `drop` handle (when the type
                // declares one) and releases the storage — the interpreter
                // equivalent of the C backends' `free` + handle drop.
                match target {
                    Expr::Identifier(name) => {
                        if let Some(slot) = Frame::get_slot(&frame, name) {
                            let value = slot.borrow().clone();
                            self.del_value(&value)?;
                            *slot.borrow_mut() = Value::Undefined;
                        }
                    }
                    _ => {
                        let value = self.eval_expr(target, frame.clone())?;
                        self.del_value(&value)?;
                    }
                }
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::IfStmt {
                condition,
                then_block,
                else_block,
            } => {
                if self.eval_expr(condition, frame.clone())?.truthy() {
                    self.eval_block(then_block, Frame::child(&frame))
                } else if let Some(block) = else_block {
                    self.eval_block(block, Frame::child(&frame))
                } else {
                    Ok(ControlFlow::Normal(Value::Void))
                }
            }
            Stmt::ReassignStmt {
                target: Expr::Identifier(name),
                op,
                value,
            } => {
                // `a = a` on a share wrapper is a no-op: skipping it avoids
                // a phantom `owners` bump (RC types) and a steal-then-
                // restore round-trip (unique).
                if op == "=" && matches!(value, Expr::Identifier(v) if v == name) {
                    return Ok(ControlFlow::Normal(Value::Void));
                }
                let rhs = self.eval_owned(value, frame.clone())?;
                // Operator handles on struct/enum targets dispatch before
                // any primitive path: `x -> v` -> `arrow`, `x = v` ->
                // `equal`, `x += v` -> `add_reassign`, etc. A `Void` result
                // means the handle mutated `this` in place.
                let current = Frame::get(&frame, name).unwrap_or(Value::Undefined);
                let handle_name = op_to_handle(op);
                let handle_name = handle_name.as_str();
                if !handle_name.is_empty()
                    && matches!(current.deref(), Value::Struct { .. } | Value::Enum { .. })
                    && let Some(result) =
                        self.try_handle_call(&current, handle_name, vec![rhs.clone()])?
                {
                    let assigned = if matches!(result, Value::Void) {
                        current
                    } else {
                        result
                    };
                    if !Frame::assign(&frame, name, assigned) {
                        return Err(InterpreterError::new(format!(
                            "undefined variable '{name}'"
                        )));
                    }
                    return Ok(ControlFlow::Normal(Value::Void));
                }
                let assigned = if op == "=" {
                    // `eval_owned` already deep-copied lvalue composites;
                    // rvalues carry their own counted reference and move.
                    // The old handle drops before the new one is stored,
                    // matching the C++ copy-assignment ordering.
                    if let Some(old) = Frame::get(&frame, name) {
                        self.drop_single_value(old)?;
                    }
                    rhs
                } else {
                    self.binary(op.trim_end_matches('='), current, rhs)?
                };
                if !Frame::assign(&frame, name, assigned) {
                    return Err(InterpreterError::new(format!(
                        "undefined variable '{name}'"
                    )));
                }
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::ReassignStmt {
                target: Expr::UnaryOp { operator, operand },
                op,
                value,
            } if operator == "*" => {
                let rhs = self.eval_owned(value, frame.clone())?;
                let pointer = self.eval_expr(operand, frame.clone())?;
                let pointer = if matches!(pointer, Value::Ref { .. }) {
                    pointer
                } else {
                    self.lvalue_context_depth += 1;
                    let result = self.try_handle_call(&pointer, "deref", Vec::new());
                    self.lvalue_context_depth -= 1;
                    result?.ok_or_else(|| {
                        InterpreterError::new(
                            "dereference assignment requires a mutable reference or deref handle",
                        )
                    })?
                };
                let Value::Ref { target, mutable } = pointer else {
                    return Err(InterpreterError::new(
                        "deref handle did not return a reference value for assignment",
                    ));
                };
                if !mutable {
                    return Err(InterpreterError::new(
                        "cannot mutate through immutable reference 'T&'",
                    ));
                }
                let assigned = if op == "=" {
                    rhs
                } else {
                    let current = target.read().map_err(InterpreterError::new)?;
                    self.binary(op.trim_end_matches('='), current, rhs)?
                };
                // The overwritten pointee value drops before the new one
                // is stored (deep: nested wrappers are released too).
                let old = target.read().map_err(InterpreterError::new)?;
                self.drop_single_value(old)?;
                target.write(assigned).map_err(InterpreterError::new)?;
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::ReassignStmt {
                target: Expr::IndexAccess { object, indices },
                op,
                value,
            } => {
                let rhs = self.eval_owned(value, frame.clone())?;
                let obj_val = self.eval_expr(object, frame.clone())?;
                if matches!(obj_val, Value::Ref { mutable: false, .. }) {
                    return Err(InterpreterError::new(
                        "cannot mutate element through immutable reference 'T&'",
                    ));
                }
                let idx_expr = indices
                    .first()
                    .ok_or_else(|| InterpreterError::new("index assignment requires an index"))?;
                let idx_val = self.eval_expr(idx_expr, frame)?;
                let idx = Self::value_to_usize(&idx_val)
                    .ok_or_else(|| InterpreterError::new("array index must be an integer"))?;
                let Value::Array(items) = obj_val.deref() else {
                    return Err(InterpreterError::new(
                        "index assignment requires an array value",
                    ));
                };
                let assigned = if op == "=" {
                    rhs
                } else {
                    let current = items.borrow().get(idx).cloned().unwrap_or(Value::Undefined);
                    self.binary(op.trim_end_matches('='), current, rhs)?
                };
                let mut borrowed = items.borrow_mut();
                let Some(slot) = borrowed.get_mut(idx) else {
                    return Err(InterpreterError::new(format!(
                        "array index {idx} out of bounds"
                    )));
                };
                let old = std::mem::replace(slot, assigned);
                drop(borrowed);
                self.drop_single_value(old)?;
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::ReassignStmt {
                target: Expr::PropertyAccess { object, property },
                op,
                value,
            } => {
                let rhs = self.eval_owned(value, frame.clone())?;
                let (object_value, mutable) = match &**object {
                    Expr::UnaryOp { operator, operand } if operator == "*" => {
                        let pointer = self.eval_expr(operand, frame.clone())?;
                        // `(*wrapper).field = v` — the operand may be a
                        // share/pointer wrapper whose `ptr` field holds the
                        // reference, or a bare `Ref`.
                        let pointer = match &pointer {
                            Value::Struct { fields, .. } => {
                                match fields.borrow().get("ptr").cloned() {
                                    Some(ptr @ Value::Ref { .. }) => ptr,
                                    _ => pointer.clone(),
                                }
                            }
                            _ => pointer.clone(),
                        };
                        match pointer {
                            Value::Ref { target, mutable } => {
                                (target.read().map_err(InterpreterError::new)?, mutable)
                            }
                            _ => {
                                return Err(InterpreterError::new(
                                    "property assignment requires a reference value",
                                ));
                            }
                        }
                    }
                    _ => {
                        let object_value = self.eval_expr(object, frame.clone())?;
                        let mutable = !matches!(object_value, Value::Ref { mutable: false, .. });
                        (object_value, mutable)
                    }
                };
                if !mutable {
                    return Err(InterpreterError::new(
                        "cannot mutate field through immutable reference 'T&'",
                    ));
                }
                let Value::Struct { fields, .. } = object_value.deref() else {
                    return Err(InterpreterError::new(
                        "property assignment requires a struct value",
                    ));
                };
                let assigned = if op == "=" {
                    // `eval_owned` already deep-copied lvalue composites;
                    // rvalues carry their own counted reference.
                    let old = fields
                        .borrow()
                        .get(property)
                        .cloned()
                        .unwrap_or(Value::Undefined);
                    self.drop_single_value(old.clone())?;
                    // `str` fields decay `char[]` buffers on assignment,
                    // matching the declaration/parameter boundaries.
                    if matches!(old.deref(), Value::Str(_))
                        && matches!(rhs.deref(), Value::Array(_))
                    {
                        self.coerce_to_type(rhs, &BaseType::Str)
                    } else {
                        rhs
                    }
                } else {
                    let current = fields
                        .borrow()
                        .get(property)
                        .cloned()
                        .unwrap_or(Value::Undefined);
                    self.binary(op.trim_end_matches('='), current, rhs)?
                };
                fields.borrow_mut().insert(property.clone(), assigned);
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::ReassignStmt { target, op, value } => {
                let target_ref = self.try_lvalue_target(target, frame.clone());
                let target_value = if target_ref.is_none() {
                    Some(self.eval_expr(target, frame.clone())?)
                } else {
                    None
                };
                let rhs = self.eval_owned(value, frame.clone())?;
                if let Some(current) = target_value {
                    let handle_name = op_to_handle(op).as_str().to_string();
                    if op != "="
                        && !handle_name.is_empty()
                        && matches!(current.deref(), Value::Struct { .. } | Value::Enum { .. })
                        && self
                            .try_handle_call(&current, &handle_name, vec![rhs])?
                            .is_some()
                    {
                        self.drop_single_value(current)?;
                        return Ok(ControlFlow::Normal(Value::Void));
                    }
                    return Err(InterpreterError::new(format!(
                        "unsupported interpreter assignment target: {target:?}"
                    )));
                }
                let target_ref = target_ref.expect("lvalue target was checked above");
                let current = target_ref.read().map_err(InterpreterError::new)?;
                let handle_name = op_to_handle(op).as_str().to_string();
                if op != "="
                    && !handle_name.is_empty()
                    && let Some(result) =
                        self.try_handle_call(&current, &handle_name, vec![rhs.clone()])?
                    && matches!(current.deref(), Value::Struct { .. } | Value::Enum { .. })
                {
                    if !matches!(result, Value::Void) {
                        target_ref.write(result).map_err(InterpreterError::new)?;
                    }
                    return Ok(ControlFlow::Normal(Value::Void));
                }
                let assigned = if op == "=" {
                    rhs
                } else {
                    self.binary(op.trim_end_matches('='), current.clone(), rhs)?
                };
                self.drop_single_value(current)?;
                target_ref.write(assigned).map_err(InterpreterError::new)?;
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::ForStmt {
                init,
                condition,
                increment,
                body,
            } => {
                // C-style `for (init; cond; inc) -> { ... }`: init/cond/
                // inc share one child scope with the body.
                let loop_frame = Frame::child(&frame);
                if let Some(init) = init {
                    self.eval_stmt(init, loop_frame.clone())?;
                }
                loop {
                    if let Some(condition) = condition
                        && !self.eval_expr(condition, loop_frame.clone())?.truthy()
                    {
                        break;
                    }
                    match self.eval_either(body, loop_frame.clone())? {
                        ControlFlow::Break => break,
                        ControlFlow::Continue | ControlFlow::Normal(_) => {}
                        flow => return Ok(flow),
                    }
                    if let Some(increment) = increment {
                        self.eval_stmt(increment, loop_frame.clone())?;
                    }
                }
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::DoWhileStmt { body, condition } => {
                loop {
                    match self.eval_either(body, frame.clone())? {
                        ControlFlow::Break => break,
                        ControlFlow::Continue | ControlFlow::Normal(_) => {}
                        flow => return Ok(flow),
                    }
                    if !self.eval_expr(condition, frame.clone())?.truthy() {
                        break;
                    }
                }
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::WhileStmt { condition, body } => self.eval_while(condition, body, frame),
            Stmt::LoopStmt { count, body } => {
                let limit = count
                    .as_ref()
                    .map(|expr| self.eval_expr(expr, frame.clone()))
                    .transpose()?
                    .and_then(|v| match v {
                        Value::Int(n) => usize::try_from(n).ok(),
                        Value::UInt(n) => usize::try_from(n).ok(),
                        _ => None,
                    });
                let mut done = 0usize;
                loop {
                    if limit.is_some_and(|limit| done >= limit) {
                        break;
                    }
                    done += 1;
                    match self.eval_either(body, frame.clone())? {
                        ControlFlow::Break => break,
                        ControlFlow::Continue | ControlFlow::Normal(_) => {}
                        flow => return Ok(flow),
                    }
                }
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::ForInStmt {
                item,
                iterable,
                body,
            } => {
                let iterable_value = self.eval_expr(iterable, frame.clone())?;
                let copy_elements = Self::is_lvalue_expr(iterable)
                    && matches!(iterable_value.deref(), Value::Array(_));
                for value in self.for_in_values(iterable_value)? {
                    let value = if copy_elements {
                        self.share_copy_deep(value, &frame)?
                    } else {
                        value
                    };
                    self.bind_loop_item(item, value, frame.clone())?;
                    match self.eval_either(body, frame.clone())? {
                        ControlFlow::Break => break,
                        ControlFlow::Continue | ControlFlow::Normal(_) => {}
                        flow => return Ok(flow),
                    }
                }
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::ForIn {
                item_decl,
                iterable,
                body,
            } => {
                let iterable_value = self.eval_expr(iterable, frame.clone())?;
                let copy_elements = Self::is_lvalue_expr(iterable)
                    && matches!(iterable_value.deref(), Value::Array(_));
                for value in self.for_in_values(iterable_value)? {
                    let value = if copy_elements {
                        self.share_copy_deep(value, &frame)?
                    } else {
                        value
                    };
                    self.bind_loop_item(item_decl, value, frame.clone())?;
                    match self.eval_block(body, Frame::child(&frame))? {
                        ControlFlow::Break => break,
                        ControlFlow::Continue | ControlFlow::Normal(_) => {}
                        flow => return Ok(flow),
                    }
                }
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::SwitchStmt {
                condition, cases, ..
            } => {
                // `match`/`switch`: the first case whose pattern matches the
                // subject runs; `_` (parsed as `Identifier("void")`) is the
                // default arm.
                let subject = self.eval_expr(condition, frame.clone())?;
                // Pattern bindings copy payload storage when the subject
                // is an lvalue (it stays alive after the arm runs);
                // rvalue subjects move into the bindings.
                let copy_bindings =
                    Self::is_lvalue_expr(condition) && Self::is_composite_value(&subject);
                for case in cases {
                    let Stmt::CaseStmt { option, body, .. } = case else {
                        continue;
                    };
                    let is_default = matches!(option, Expr::Identifier(n) if n == "void");
                    let case_frame = Frame::child(&frame);
                    let matched = if is_default {
                        true
                    } else {
                        self.match_pattern(option, &subject, &case_frame, copy_bindings)?
                    };
                    if !matched {
                        continue;
                    }
                    match self.eval_block(body, case_frame)? {
                        ControlFlow::Normal(_) => return Ok(ControlFlow::Normal(Value::Void)),
                        flow => return Ok(flow),
                    }
                }
                Ok(ControlFlow::Normal(Value::Void))
            }
            Stmt::CompileValidation { .. } => Err(InterpreterError::new(
                "unexpanded compile-validation block reached runtime",
            )),
            _ => Ok(ControlFlow::Normal(Value::Void)),
        }
    }

    fn eval_while(
        &mut self,
        condition: &Expr,
        body: &EitherBlock,
        frame: EnvFrame,
    ) -> Result<ControlFlow, InterpreterError> {
        while self.eval_expr(condition, frame.clone())?.truthy() {
            match self.eval_either(body, frame.clone())? {
                ControlFlow::Break => break,
                ControlFlow::Continue | ControlFlow::Normal(_) => {}
                flow => return Ok(flow),
            }
        }
        Ok(ControlFlow::Normal(Value::Void))
    }

    fn eval_either(
        &mut self,
        body: &EitherBlock,
        frame: EnvFrame,
    ) -> Result<ControlFlow, InterpreterError> {
        match body {
            EitherBlock::Inline(items) => self.eval_block(items, Frame::child(&frame)),
            EitherBlock::External(expr) => {
                self.eval_expr(expr, frame)?;
                Ok(ControlFlow::Normal(Value::Void))
            }
        }
    }

    /// Collects the iteration values of a for-in iterable: arrays and
    /// strings iterate their elements; anything else must implement the
    /// `iter`/`is_done_iter`/`next` handle protocol.
    fn for_in_values(&mut self, iterable: Value) -> Result<Vec<Value>, InterpreterError> {
        match iterable.deref() {
            Value::Array(values) => Ok(values.borrow().clone()),
            Value::Str(value) => Ok(value.chars().map(Value::Char).collect()),
            _ => {
                // Two protocols: `iter()` returning an iterator object, or
                // the iterable itself implementing `is_done_iter`/`next`.
                let iterator = match self.try_handle_call(&iterable, "iter", Vec::new())? {
                    Some(value) => value,
                    None => iterable.clone(),
                };
                let mut values = Vec::new();
                loop {
                    let done = self
                        .try_handle_call(&iterator, "is_done_iter", Vec::new())?
                        .map(|v| v.truthy())
                        .unwrap_or(false);
                    if done {
                        break;
                    }
                    match self.try_handle_call(&iterator, "next", Vec::new())? {
                        Some(value) => values.push(value),
                        None => break,
                    }
                }
                if values.is_empty()
                    && self
                        .try_handle_call(&iterable, "is_done_iter", Vec::new())?
                        .is_none()
                {
                    return Err(InterpreterError::new(
                        "for-in requires an array, string, or a type implementing 'handle fn iter()'",
                    ));
                }
                Ok(values)
            }
        }
    }

    /// Matches a `case` pattern against the switch/match subject. Enum
    /// variant patterns (`Some(x)`, `None`) bind payload names into
    /// `frame`; literal patterns compare by value. Returns whether the
    /// pattern matched.
    fn match_pattern(
        &mut self,
        pattern: &Expr,
        subject: &Value,
        frame: &EnvFrame,
        copy_bindings: bool,
    ) -> Result<bool, InterpreterError> {
        match pattern {
            Expr::BinaryOp {
                left,
                operator,
                right,
            } if operator == "|" => {
                if self.match_pattern(left, subject, frame, copy_bindings)? {
                    Ok(true)
                } else {
                    self.match_pattern(right, subject, frame, copy_bindings)
                }
            }
            Expr::NamespaceAccess {
                namespace,
                property,
            } => {
                let variant_name = property.as_str();
                match subject.deref() {
                    Value::Enum {
                        enum_name, variant, ..
                    } => Ok(base_type_name(&enum_name) == base_type_name(namespace)
                        && variant == variant_name),
                    Value::Struct { type_name, .. } => Ok(base_type_name(&type_name)
                        == variant_name
                        && self.tables.enums.get(namespace).is_some_and(|decl| {
                            matches!(decl, Decl::EnumDecl { variants, .. }
                                    if variants.iter().any(|variant| variant.name == variant_name))
                        })),
                    _ => Ok(false),
                }
            }
            // `Variant` / `Variant(payload...)` enum patterns.
            Expr::Identifier(name) => {
                if let Value::Enum { variant, .. } = subject.deref() {
                    return Ok(variant == *name);
                }
                let pattern_value = self.eval_expr(pattern, frame.clone())?;
                Ok(subject.deref() == pattern_value.deref())
            }
            Expr::Call { callee, args, .. } => {
                let variant_name = match &**callee {
                    Expr::NamespaceAccess { property, .. } => property.as_str(),
                    _ => callee.as_str(),
                };
                let Value::Enum {
                    enum_name,
                    variant,
                    payload,
                } = subject.deref()
                else {
                    return Ok(false);
                };
                if variant != variant_name {
                    return Ok(false);
                }
                let _ = enum_name;
                for (index, arg) in args.iter().enumerate() {
                    if let Expr::Identifier(bind_name) = arg
                        && let Some(value) = payload.get(index)
                    {
                        let bound = if copy_bindings {
                            self.share_copy_deep(value.clone(), frame)?
                        } else {
                            value.clone()
                        };
                        Frame::define(frame, bind_name, bound);
                    }
                }
                Ok(true)
            }
            Expr::Instantiate { target, args } => {
                let Expr::NamespaceAccess {
                    namespace,
                    property,
                } = &**target
                else {
                    return Ok(false);
                };
                let variant_name = property.as_str();
                let Value::Struct { type_name, fields } = subject.deref() else {
                    return Ok(false);
                };
                if base_type_name(&type_name) != variant_name
                    || !self
                        .tables
                        .enums
                        .get(base_type_name(namespace))
                        .is_some_and(|decl| {
                            matches!(decl, Decl::EnumDecl { variants, .. }
                                if variants.iter().any(|variant| variant.name == variant_name))
                        })
                {
                    return Ok(false);
                }
                if let Some(Expr::ObjectLiteral(pattern_fields)) = args.first() {
                    for statement in pattern_fields {
                        match statement {
                            Stmt::ExpressionStmt(Expr::Identifier(name))
                                if name != "_" && name != "void" =>
                            {
                                let Some(value) = fields.borrow().get(name).cloned() else {
                                    return Ok(false);
                                };
                                let value = if copy_bindings {
                                    self.share_copy_deep(value, frame)?
                                } else {
                                    value
                                };
                                Frame::define(frame, name, value);
                            }
                            Stmt::ReassignStmt {
                                target: Expr::Identifier(name),
                                op,
                                value,
                            } if op == "=" => {
                                let Some(subject_field) = fields.borrow().get(name).cloned() else {
                                    return Ok(false);
                                };
                                let expected = self.eval_expr(value, frame.clone())?;
                                if !matches!(
                                    self.binary("==", subject_field, expected)?,
                                    Value::Bool(true)
                                ) {
                                    return Ok(false);
                                }
                            }
                            Stmt::ExpressionStmt(Expr::Identifier(name))
                                if name == "_" || name == "void" => {}
                            _ => return Ok(false),
                        }
                    }
                }
                Ok(true)
            }
            _ => {
                let pattern_value = self.eval_expr(pattern, frame.clone())?;
                match self.binary("==", subject.clone(), pattern_value)? {
                    Value::Bool(b) => Ok(b),
                    _ => Ok(false),
                }
            }
        }
    }

    /// Finds `(enum_name, variant)` when `name` is a declared enum variant
    /// (`Some`, `None`, ...), used to construct `Value::Enum` for
    /// `Variant(args)` calls and bare `Variant` references.
    fn enum_variant(&self, name: &str) -> Option<(String, String)> {
        for (enum_name, decl) in &self.tables.enums {
            if let Decl::EnumDecl { variants, .. } = decl
                && variants.iter().any(|v| v.name == name)
            {
                return Some((enum_name.clone(), name.to_string()));
            }
        }
        None
    }

    fn enum_variant_at(
        &mut self,
        type_name: &str,
        index: usize,
    ) -> Result<Option<Value>, InterpreterError> {
        let enum_name = base_type_name(type_name).to_string();
        let Some(Decl::EnumDecl { variants, .. }) = self.tables.enums.get(&enum_name).cloned()
        else {
            return Ok(None);
        };
        let mut next_discriminant = 0i128;
        for variant in variants {
            let discriminant = if let Some(expr) = variant.discriminant.as_ref() {
                let value = self.eval_expr(expr, self.root.clone())?;
                Self::value_to_isize(&value).ok_or_else(|| {
                    InterpreterError::new(format!(
                        "enum variant '{}' has a non-integer discriminant",
                        variant.name
                    ))
                })? as i128
            } else {
                next_discriminant
            };
            if usize::try_from(discriminant).ok() == Some(index) {
                return Ok(Some(Value::Enum {
                    enum_name: type_name.to_string(),
                    variant: variant.name,
                    payload: Vec::new(),
                }));
            }
            next_discriminant = discriminant.saturating_add(1);
        }
        Ok(None)
    }

    fn enum_variant_for_tag(
        &self,
        type_name: &str,
        tag: &str,
    ) -> Option<(String, EnumVariantPayload)> {
        let enum_name = base_type_name(type_name);
        let Decl::EnumDecl { variants, .. } = self.tables.enums.get(enum_name)? else {
            return None;
        };
        let variant = variants
            .iter()
            .find(|variant| {
                matches!(
                    variant.discriminant.as_ref(),
                    Some(Expr::LiteralString(value) | Expr::LiteralUString(value)) if value == tag
                )
            })
            .or_else(|| variants.iter().find(|variant| variant.is_default))?;
        Some((variant.name.clone(), variant.payload.clone()))
    }

    fn enum_variant_payload(
        &self,
        type_name: &str,
        variant_name: &str,
    ) -> Option<EnumVariantPayload> {
        let enum_name = base_type_name(type_name);
        let Decl::EnumDecl { variants, .. } = self.tables.enums.get(enum_name)? else {
            return None;
        };
        variants
            .iter()
            .find(|variant| variant.name == variant_name)
            .map(|variant| variant.payload.clone())
    }

    fn enum_discriminant(
        &mut self,
        type_name: &str,
        variant_name: &str,
    ) -> Result<Option<Value>, InterpreterError> {
        let enum_name = base_type_name(type_name).to_string();
        let Some(Decl::EnumDecl { variants, .. }) = self.tables.enums.get(&enum_name).cloned()
        else {
            return Ok(None);
        };
        let Some((index, variant)) = variants
            .iter()
            .enumerate()
            .find(|(_, variant)| variant.name == variant_name)
        else {
            return Ok(None);
        };
        match variant.discriminant.as_ref() {
            Some(expr) => self.eval_expr(expr, self.root.clone()).map(Some),
            None => Ok(Some(Value::Int(index as i128))),
        }
    }

    fn bind_loop_item(
        &mut self,
        item: &Stmt,
        value: Value,
        frame: EnvFrame,
    ) -> Result<(), InterpreterError> {
        match item {
            Stmt::Declaration(Decl::VarDecl { name, .. }) => Frame::define(&frame, name, value),
            // `for x in ...` (untyped binding) parses as an expression item.
            Stmt::ExpressionStmt(Expr::Identifier(name))
            | Stmt::CallStmt(Expr::Identifier(name)) => Frame::define(&frame, name, value),
            Stmt::Declaration(Decl::DestructureDecl { assignments, .. })
                if assignments.len() == 1 =>
            {
                Frame::define(&frame, &assignments[0].0, value)
            }
            _ => return Err(InterpreterError::new("unsupported for-in binding")),
        }
        Ok(())
    }

    fn eval_expr(&mut self, expr: &Expr, frame: EnvFrame) -> Result<Value, InterpreterError> {
        self.expr_depth += 1;
        if self.expr_depth > 200 {
            self.expr_depth -= 1;
            return Err(InterpreterError::new(
                "expression recursion limit exceeded (more than 200 nested expressions)",
            ));
        }
        let result = self.eval_expr_inner(expr, frame);
        self.expr_depth -= 1;
        result
    }

    fn eval_block_expr(
        &mut self,
        statements: &[Stmt],
        final_expr: Option<&Expr>,
        parent: EnvFrame,
    ) -> Result<Value, InterpreterError> {
        let frame = Frame::child(&parent);
        let result = (|| {
            let mut tail_value = Value::Void;
            for (index, statement) in statements.iter().enumerate() {
                match self.eval_stmt(statement, frame.clone())? {
                    ControlFlow::Normal(value) => {
                        if index + 1 == statements.len()
                            && matches!(statement, Stmt::ExpressionStmt(_))
                        {
                            tail_value = value;
                        }
                    }
                    ControlFlow::Return(_) => {
                        return Err(InterpreterError::new(
                            "return cannot escape from a block expression",
                        ));
                    }
                    ControlFlow::Break => {
                        return Err(InterpreterError::new(
                            "break cannot escape from a block expression",
                        ));
                    }
                    ControlFlow::Continue => {
                        return Err(InterpreterError::new(
                            "continue cannot escape from a block expression",
                        ));
                    }
                    ControlFlow::Throw(value) => {
                        return Err(InterpreterError::new(format!(
                            "uncaught exception: {value}"
                        )));
                    }
                }
            }
            if let Some(final_expr) = final_expr {
                self.eval_expr(final_expr, frame.clone())
            } else {
                Ok(tail_value)
            }
        })();
        let drops = self.run_scope_drops(&frame, None);
        match (result, drops) {
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(error),
            (Ok(value), Ok(())) => Ok(value),
        }
    }

    fn eval_expr_inner(&mut self, expr: &Expr, frame: EnvFrame) -> Result<Value, InterpreterError> {
        match expr {
            Expr::LiteralInt(value) => Ok(Value::Int(*value)),
            Expr::LiteralUInt(value) => Ok(Value::UInt(*value)),
            Expr::LiteralFloat(value) => Ok(Value::Float(*value)),
            Expr::LiteralBool(value) => Ok(Value::Bool(*value)),
            Expr::LiteralChar(value) => Ok(Value::Char(*value)),
            Expr::LiteralUChar(value) => Ok(Value::Char(char::from_u32(*value).unwrap_or('\0'))),
            Expr::LiteralString(value) | Expr::LiteralUString(value) => {
                Ok(Value::Str(value.clone()))
            }
            Expr::LiteralVoid => Ok(Value::Void),
            Expr::LiteralUndefined => Ok(Value::Undefined),
            Expr::ArrayLiteral(values) => {
                let mut items = Vec::new();
                for element in values {
                    if let Expr::Spread { operand, .. } = element {
                        match self.eval_expr(operand, frame.clone())?.deref() {
                            Value::Array(spread) => {
                                items.extend(spread.borrow().iter().cloned());
                            }
                            Value::Str(spread) => {
                                items.extend(spread.chars().map(Value::Char));
                            }
                            other => items.push(other),
                        }
                    } else {
                        items.push(self.store_container_value(element, frame.clone())?);
                    }
                }
                Ok(Value::Array(Rc::new(RefCell::new(items))))
            }
            Expr::ObjectLiteral(fields) => self.eval_object_literal(fields, "", frame),
            Expr::Identifier(name) => {
                if let Some(value) = Frame::get(&frame, name) {
                    return Ok(value);
                }
                if let Some(value) = self.tables.constants.get(name).cloned() {
                    return self.eval_expr(&value, self.root.clone());
                }
                let function_target = self
                    .tables
                    .function_aliases
                    .get(name)
                    .map(String::as_str)
                    .unwrap_or(name);
                let function_value = self.tables.function(function_target, 0).or_else(|| {
                    let candidates = self.tables.functions_named(function_target);
                    (candidates.len() == 1).then(|| candidates[0].clone())
                });
                let v = function_value
                    .map(Value::Function)
                    .or_else(|| {
                        // Bare enum variant (`None`) constructs a payload-less
                        // `Value::Enum`.
                        self.enum_variant(name)
                            .map(|(enum_name, variant)| Value::Enum {
                                enum_name,
                                variant,
                                payload: Vec::new(),
                            })
                    })
                    .or_else(|| {
                        // Bare type names (`int32`, `Record`) evaluate to a
                        // `type<T>` descriptor so `typeof(x) == T` comparisons
                        // and `type t = typeof(x)` aliases work at runtime.
                        let clean = base_type_name(name);
                        if Self::is_primitive_type_name(clean)
                            || self.tables.structs.contains_key(clean)
                            || self.tables.blueprints.contains_key(clean)
                            || self.tables.enums.contains_key(clean)
                        {
                            Some(Value::Type(BaseType::from_str(clean)))
                        } else {
                            None
                        }
                    })
                    .ok_or_else(|| InterpreterError::new(format!("undefined name '{name}'")))?;
                Ok(v)
            }
            Expr::NamespaceAccess {
                namespace,
                property,
            } => Ok(Value::Enum {
                enum_name: namespace.clone(),
                variant: property.as_str(),
                payload: Vec::new(),
            }),
            Expr::PropertyAccess { object, property } => {
                let object_is_ustr = Self::expr_is_ustr_type(object, &frame);
                let object_value = self.eval_expr(object, frame)?;
                match object_value.deref() {
                    Value::Struct { fields, .. } => Ok(fields
                        .borrow()
                        .get(property)
                        .cloned()
                        .unwrap_or(Value::Undefined)),
                    Value::Array(values) if property == "len" => {
                        Ok(Value::Int(values.borrow().len() as i128))
                    }
                    Value::Str(value) if property == "len" => {
                        // `str` follows C byte semantics: `.len` is the number
                        // of UTF-8 bytes. `ustr` / `u8string` follows Rust
                        // Unicode semantics: `.len` counts Unicode scalar
                        // values.
                        let length = if object_is_ustr {
                            value.chars().count()
                        } else {
                            value.len()
                        };
                        Ok(Value::Int(length as i128))
                    }
                    // `typeof(x).<prop>` — runtime type reflection. The
                    // `Value::Type` payload carries the operand's
                    // `BaseType`; properties mirror `impl type<T>`.
                    Value::Type(base) => self.eval_type_property(&base, property),
                    _ => Err(InterpreterError::new(format!(
                        "unknown property '{property}'"
                    ))),
                }
            }
            Expr::This => Frame::get(&frame, "this")
                .ok_or_else(|| InterpreterError::new("'this' used outside a method")),
            Expr::Label(name) => Ok(Value::Str(name.clone())),
            Expr::Default(Some(type_node)) => self.eval_default(type_node, frame),
            Expr::Default(None) => Err(InterpreterError::new(
                "default value requires a type annotation in this context",
            )),
            Expr::BinaryOp {
                left,
                operator,
                right,
            } => {
                let left_value = self.eval_expr(left, frame.clone())?;
                // `&&`/`||` short-circuit only for primitive `bool`.
                // Other operand types must resolve through a user handle.
                if matches!(operator.as_str(), "&&" | "||" | "and" | "or") {
                    let handle_name = match operator.as_str() {
                        "&&" | "and" => "and",
                        _ => "or",
                    };
                    if self.value_has_handle(&left_value, handle_name) {
                        let right_value = self.eval_owned(right, frame)?;
                        return self.binary(operator, left_value, right_value);
                    }
                    match Self::nullable_bool(&left_value) {
                        Some(false) if matches!(operator.as_str(), "&&" | "and") => {
                            return Ok(Value::Bool(false));
                        }
                        Some(true) if matches!(operator.as_str(), "||" | "or") => {
                            return Ok(Value::Bool(true));
                        }
                        Some(_) => {}
                        None => {
                            return Err(InterpreterError::new(format!(
                                "operator '{operator}' requires bool operands or a type implementing the corresponding handle (got {})",
                                Self::value_kind_name(&left_value.deref()),
                            )));
                        }
                    }
                }
                // The right operand is the handle's by-value argument;
                // the left stays an alias so `this` mutations propagate.
                let right_value = self.eval_owned(right, frame)?;
                self.binary(operator, left_value, right_value)
            }
            Expr::IndexAccess { object, indices } => {
                let object_value = self.eval_expr(object, frame.clone())?;
                let mut idx_values = Vec::with_capacity(indices.len());
                for idx_expr in indices {
                    idx_values.push(self.eval_expr(idx_expr, frame.clone())?);
                }
                let idx_val = idx_values
                    .first()
                    .cloned()
                    .ok_or_else(|| InterpreterError::new("index access requires an index"))?;
                match object_value {
                    Value::Ref {
                        target: RefTarget::ArrayElem { array, index },
                        ..
                    } => {
                        let offset = Self::value_to_isize(&idx_val).ok_or_else(|| {
                            InterpreterError::new("pointer index must be an integer")
                        })?;
                        let target_idx = index
                            .checked_add_signed(offset)
                            .ok_or_else(|| InterpreterError::new("pointer index out of bounds"))?;
                        array
                            .borrow()
                            .get(target_idx)
                            .cloned()
                            .ok_or_else(|| InterpreterError::new("pointer index out of bounds"))
                    }
                    other => match other.deref() {
                        Value::Array(_) => self
                            .try_handle_call(&other, "index_access", idx_values.clone())?
                            .ok_or_else(|| {
                                InterpreterError::new("array has no index_access result")
                            }),
                        Value::Str(_) => self
                            .try_handle_call(&other, "index_access", idx_values.clone())?
                            .ok_or_else(|| {
                                InterpreterError::new("string has no index_access result")
                            }),
                        deref_value => {
                            // Handle-first: structs/enums implementing
                            // `index_access` dispatch to user code with
                            // every index (`mat[r, c]` -> `index_access(r,c)`).
                            if let Some(result) = self.try_handle_call(
                                &deref_value,
                                "index_access",
                                idx_values.clone(),
                            )? {
                                return Ok(result);
                            }
                            Err(InterpreterError::new(format!(
                                "index access requires an array, pointer, string, or a type implementing 'handle fn index_access()'; got {deref_value:?} while indexing {object:?}"
                            )))
                        }
                    },
                }
            }
            Expr::UnaryOp { operator, operand } => match operator.as_str() {
                "&" => self.eval_address_of(operand, frame),
                "*" => {
                    let value = self.eval_expr(operand, frame)?;
                    if self.lvalue_context_depth > 0 {
                        if matches!(value, Value::Ref { .. }) {
                            return Ok(value);
                        }
                        if let Some(reference) =
                            self.try_handle_call(&value, "deref", Vec::new())?
                        {
                            return Ok(reference);
                        }
                        return Err(InterpreterError::new(
                            "deref handle did not provide an assignable reference",
                        ));
                    }
                    match value {
                        Value::Ref { target, .. } => target.read().map_err(InterpreterError::new),
                        other => {
                            if let Some(value) =
                                self.try_handle_call(&other, "deref", Vec::new())?
                            {
                                return Ok(value.deref());
                            }
                            if let Value::Struct { fields, .. } = other.deref()
                                && let Some(Value::Ref { target, .. }) =
                                    fields.borrow().get("ptr").cloned()
                            {
                                return target.read().map_err(InterpreterError::new);
                            }
                            Err(InterpreterError::new(
                                "cannot dereference this value; expected a reference, a type implementing 'handle fn deref()', or a struct with a reference-valued 'ptr' field",
                            ))
                        }
                    }
                }
                _ => {
                    let value = self.eval_expr(operand, frame)?;
                    // Handle-first: structs/enums with `not`/`negate`
                    // handles dispatch to user code; primitives keep their
                    // built-in semantics; anything else is a type error.
                    let handle_name = match operator.as_str() {
                        "!" => Some("not"),
                        "-" => Some("negate"),
                        _ => None,
                    };
                    if let Some(handle_name) = handle_name
                        && let Some(result) = self.try_handle_unary(handle_name, &value)?
                    {
                        return Ok(result);
                    }
                    match operator.as_str() {
                        "-" => match value.deref() {
                            Value::Int(n) => Ok(Value::Int(-n)),
                            Value::Float(n) => Ok(Value::Float(-n)),
                            _ => Err(InterpreterError::new(
                                "unary '-' requires a numeric value or a type implementing 'handle fn negate()'",
                            )),
                        },
                        "!" => match Self::nullable_bool(&value) {
                            Some(b) => Ok(Value::Bool(!b)),
                            None => Err(InterpreterError::new(format!(
                                "operator '!' requires a bool or a type implementing 'handle fn not()' (got {})",
                                Self::value_kind_name(&value)
                            ))),
                        },
                        _ => Err(InterpreterError::new(format!(
                            "unsupported unary operator '{operator}'"
                        ))),
                    }
                }
            },
            Expr::IfExpr {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition_value = self.eval_expr(condition, frame.clone())?;
                let selected = if condition_value.truthy() {
                    then_branch
                } else {
                    else_branch
                };
                self.eval_expr(selected, frame)
            }
            Expr::BlockExpr {
                statements,
                final_expr,
            } => self.eval_block_expr(statements, final_expr.as_deref(), frame),
            Expr::InPlaceBlock { body } => match self.eval_block(body, Frame::child(&frame))? {
                ControlFlow::Normal(value) => Ok(value),
                ControlFlow::Return(_) => Err(InterpreterError::new(
                    "return cannot escape from an in-place expression",
                )),
                ControlFlow::Break => Err(InterpreterError::new(
                    "break cannot escape from an in-place expression",
                )),
                ControlFlow::Continue => Err(InterpreterError::new(
                    "continue cannot escape from an in-place expression",
                )),
                ControlFlow::Throw(value) => Err(InterpreterError::new(format!(
                    "uncaught exception: {value}"
                ))),
            },
            Expr::ForeignBlock { kind, chunks } => match kind {
                ForeignKind::Safe | ForeignKind::Raw => {
                    let mut output = String::new();
                    for chunk in chunks {
                        match chunk {
                            ForeignChunk::Static(text) => output.push_str(text),
                            ForeignChunk::Interpolation(expr) => {
                                // A headered `char[]` converted for interpolation
                                // keeps embedded NUL bytes (`Value::Int(0)` in a
                                // literal buffer) instead of dropping them.
                                if let Expr::HandleCall {
                                    object,
                                    handle_name,
                                    args,
                                } = expr.as_ref()
                                    && handle_name == "display"
                                    && args.is_empty()
                                {
                                    let value = self.eval_expr(object, frame.clone())?;
                                    if value.is_string_array()
                                        && let Value::Array(items) = value.deref()
                                    {
                                        let mut text = String::new();
                                        for item in items.borrow().iter() {
                                            match item.deref() {
                                                Value::Char(c) => text.push(c),
                                                Value::Str(fragment) => text.push_str(&fragment),
                                                Value::Int(0) | Value::UInt(0) => text.push('\0'),
                                                other => text.push_str(&other.as_string()),
                                            }
                                        }
                                        output.push_str(&text);
                                        continue;
                                    }
                                }
                                let value = self.eval_expr(expr, frame.clone())?;
                                output.push_str(&self.printable_string(&value)?);
                            }
                            ForeignChunk::Statements(statements) => {
                                self.eval_block_expr(statements, None, frame.clone())?;
                            }
                        }
                    }
                    Ok(Value::Str(output))
                }
                ForeignKind::Html | ForeignKind::Json => Err(InterpreterError::unsupported(
                    format!("interpreter does not support foreign block kind `{kind:?}`"),
                )),
            },
            Expr::Call { callee, args, .. } => {
                if let Expr::NamespaceAccess {
                    namespace,
                    property,
                } = &**callee
                    && namespace == "@sys"
                    && matches!(&**property, Expr::Identifier(name) if name == "exit")
                {
                    let code = match args.first() {
                        Some(arg) => {
                            let value = self.eval_expr(arg, frame.clone())?;
                            match value.deref() {
                                Value::Int(v) => v as i32,
                                Value::UInt(v) => v as i32,
                                Value::Bool(b) => b as i32,
                                Value::Float(v) => v as i32,
                                _ => 0,
                            }
                        }
                        None => 0,
                    };
                    return Err(InterpreterError::exit(code));
                }
                // `@sys::name(...)` lowers to the `fast_name` C runtime helper
                // on native backends; route it through the same clib/io.h FFI
                // boundary here.
                if let Expr::NamespaceAccess {
                    namespace,
                    property,
                } = &**callee
                    && namespace == "@sys"
                    && let Expr::Identifier(member) = &**property
                {
                    let signature = match member.as_str() {
                        "alloc" => FfiSignature {
                            args: vec![FfiType::U64],
                            result: FfiType::Opaque,
                        },
                        "free" => FfiSignature {
                            args: vec![FfiType::Opaque],
                            result: FfiType::Void,
                        },
                        "open" => FfiSignature {
                            args: vec![FfiType::String, FfiType::I64, FfiType::I64],
                            result: FfiType::I64,
                        },
                        "close" => FfiSignature {
                            args: vec![FfiType::I64],
                            result: FfiType::I64,
                        },
                        "read" | "write" => FfiSignature {
                            args: vec![
                                FfiType::I64,
                                FfiType::Opaque,
                                FfiType::U64,
                            ],
                            result: FfiType::U64,
                        },
                        _ => {
                            return Err(InterpreterError::unsupported(format!(
                                "interpreter does not support @sys::{member}"
                            )));
                        }
                    };
                    let values = self.eval_call_args(args, frame.clone(), true)?;
                    let library = Self::resolve_ffi_library(Some("clib/io.h"))?;
                    return self.ffi.call(
                        library,
                        format!("fast_{member}").as_bytes(),
                        &signature,
                        &values,
                    );
                }
                if let Expr::IndexAccess { object, indices } = &**callee
                    && let Some(index_expr) = indices.first()
                {
                    let type_value = self.eval_expr(object, frame.clone())?;
                    if let Value::Type(type_node) = type_value.deref() {
                        let enum_type_name = type_node.as_str();
                        if self
                            .tables
                            .enums
                            .contains_key(base_type_name(&enum_type_name))
                        {
                            let index = self.eval_expr(index_expr, frame.clone())?;
                            let index = index.deref();
                            let index = if matches!(index, Value::Array(_))
                                && index.is_string_array()
                            {
                                Value::Str(index.as_string())
                            } else {
                                index
                            };
                            let selected = match index {
                                Value::Str(tag) => self.enum_variant_for_tag(&enum_type_name, &tag),
                                Value::Int(_) | Value::UInt(_) => {
                                    let index = Self::value_to_usize(&index).ok_or_else(|| {
                                        InterpreterError::new(
                                            "enum type index must be a non-negative integer",
                                        )
                                    })?;
                                    self.enum_variant_at(&enum_type_name, index)?.and_then(
                                        |value| match value {
                                            Value::Enum { variant, .. } => self
                                                .enum_variant_payload(&enum_type_name, &variant)
                                                .map(|payload| (variant, payload)),
                                            _ => None,
                                        },
                                    )
                                }
                                _ => None,
                            };
                            if let Some((variant, payload_kind)) = selected {
                                let values = self.eval_call_args(args, frame.clone(), true)?;
                                let payload = match payload_kind {
                                    EnumVariantPayload::None => {
                                        if !values.is_empty() {
                                            return Err(InterpreterError::new(format!(
                                                "unit enum variant '{variant}' does not accept payload arguments"
                                            )));
                                        }
                                        Vec::new()
                                    }
                                    EnumVariantPayload::Tuple(types) => {
                                        if values.len() != types.len() {
                                            return Err(InterpreterError::new(format!(
                                                "enum variant '{variant}' expects {} payload arguments, got {}",
                                                types.len(),
                                                values.len()
                                            )));
                                        }
                                        values
                                    }
                                    EnumVariantPayload::Struct(params) => {
                                        if values.len() != params.len() {
                                            return Err(InterpreterError::new(format!(
                                                "enum variant '{variant}' expects {} payload fields, got {}",
                                                params.len(),
                                                values.len()
                                            )));
                                        }
                                        let fields = params
                                            .into_iter()
                                            .zip(values)
                                            .map(|(param, value)| (param.name, value))
                                            .collect();
                                        vec![Value::Struct {
                                            type_name: variant.clone(),
                                            fields: Rc::new(RefCell::new(fields)),
                                        }]
                                    }
                                };
                                return Ok(Value::Enum {
                                    enum_name: enum_type_name,
                                    variant,
                                    payload,
                                });
                            }
                        }
                    }
                }
                // `obj.method(args)` — instance method dispatch. The object
                // value's type name resolves `Type::method` in the tables.
                if let Expr::PropertyAccess { object, property } = &**callee {
                    let object_value = self.eval_expr(object, frame.clone())?;
                    let values = self.eval_call_args(args, frame.clone(), true)?;
                    return self.call_method_value(&object_value, property, values);
                }
                // `f(args)` where `f` is a frame-bound function value
                // (lambda, function parameter, or local) invokes directly.
                if let Expr::Identifier(callee_name) = &**callee
                    && let Some(callee_value) = Frame::get(&frame, callee_name)
                {
                    let callee_deref = callee_value.deref();
                    // Callable wrappers (`mutRef<fn...>`, types with a
                    // `handle fn call()`) dispatch through the `call`
                    // handle with the stored arguments.
                    if matches!(callee_deref, Value::Struct { .. } | Value::Enum { .. }) {
                        let values = self.eval_call_args(args, frame.clone(), true)?;
                        if let Some(result) = self.try_handle_call(&callee_deref, "call", values)? {
                            return Ok(result);
                        }
                    }
                    if matches!(callee_deref, Value::Function(_) | Value::NativeFn(_)) {
                        // Native callees never drop parameters, so their
                        // arguments stay un-copied; `Value::Function`
                        // (lambda/parameter) binds by value.
                        let owned = matches!(callee_deref, Value::Function(_));
                        let values = self.eval_call_args(args, frame.clone(), owned)?;
                        match callee_deref {
                            Value::Function(function) => {
                                return match self.invoke_function(function, None, values)? {
                                    ControlFlow::Normal(value) | ControlFlow::Return(value) => {
                                        Ok(value)
                                    }
                                    ControlFlow::Throw(value) => Err(InterpreterError::new(
                                        format!("uncaught exception: {value}"),
                                    )),
                                    ControlFlow::Break | ControlFlow::Continue => {
                                        Err(InterpreterError::new("loop control escaped function"))
                                    }
                                };
                            }
                            Value::NativeFn(native) => {
                                return self.call_named(&native, values, frame.clone());
                            }
                            _ => unreachable!(),
                        }
                    }
                }
                // `Variant(args)` enum constructor (`Some(x)`, `None`).
                if let Expr::Identifier(variant_name) = &**callee
                    && self.tables.function(variant_name, args.len()).is_none()
                    && Frame::get(&frame, variant_name).is_none()
                    && let Some((enum_name, variant)) = self.enum_variant(variant_name)
                {
                    let mut payload = Vec::new();
                    for arg in args {
                        payload.push(self.store_container_value(arg, frame.clone())?);
                    }
                    return Ok(Value::Enum {
                        enum_name,
                        variant,
                        payload,
                    });
                }
                // `Type(args)` struct/blueprint constructor (`Pair(6, 7)`).
                if let Expr::Identifier(type_name) = &**callee {
                    let clean = base_type_name(type_name);
                    if self.tables.function(type_name, args.len()).is_none()
                        && Frame::get(&frame, type_name).is_none()
                        && self.enum_variant(type_name).is_none()
                        && (self.tables.structs.contains_key(clean)
                            || self.tables.blueprints.contains_key(clean))
                    {
                        return self.construct_struct(type_name, args, frame);
                    }
                }
                // `Enum::Variant(args)` qualified enum constructor.
                if let Expr::NamespaceAccess {
                    namespace,
                    property,
                } = &**callee
                    && let Expr::Identifier(variant_name) = &**property
                    && self
                        .tables
                        .enums
                        .get(base_type_name(namespace))
                        .is_some_and(|decl| matches!(decl, Decl::EnumDecl { variants, .. } if variants.iter().any(|variant| variant.name == *variant_name)))
                {
                    let mut payload = Vec::new();
                    for arg in args {
                        payload.push(self.store_container_value(arg, frame.clone())?);
                    }
                    return Ok(Value::Enum {
                        enum_name: namespace.clone(),
                        variant: variant_name.clone(),
                        payload,
                    });
                }
                let name = match &**callee {
                    Expr::Identifier(name) => name.clone(),
                    Expr::NamespaceAccess {
                        namespace,
                        property,
                    } => format!("{namespace}::{}", property.as_str()),
                    _ => {
                        // Arbitrary callee expressions (`(*f)(x)`,
                        // `r_add(15, 25)` where `r_add` holds a function
                        // reference): evaluate the callee — a
                        // `Value::Function`/`NativeFn` invokes directly.
                        let callee_value = self.eval_expr(callee, frame.clone())?;
                        let owned = matches!(callee_value.deref(), Value::Function(_));
                        let values = self.eval_call_args(args, frame.clone(), owned)?;
                        return match callee_value.deref() {
                            Value::Function(function) => {
                                match self.invoke_function(function, None, values)? {
                                    ControlFlow::Normal(value) | ControlFlow::Return(value) => {
                                        Ok(value)
                                    }
                                    ControlFlow::Throw(value) => Err(InterpreterError::new(
                                        format!("uncaught exception: {value}"),
                                    )),
                                    ControlFlow::Break | ControlFlow::Continue => {
                                        Err(InterpreterError::new("loop control escaped function"))
                                    }
                                }
                            }
                            Value::NativeFn(native) => {
                                self.call_named(&native, values, frame.clone())
                            }
                            other => Err(InterpreterError::new(format!(
                                "value of type '{}' is not callable",
                                Self::value_kind_name(&other)
                            ))),
                        };
                    }
                };
                // Native intrinsics and `extern` declarations never drop
                // parameters; user/module functions bind arguments by
                // value. Externs additionally need shared array storage so
                // FFI write-backs (e.g. `net::read` into a `char[]`) reach
                // the caller's buffer instead of a deep copy.
                let is_extern = self
                    .tables
                    .extern_functions
                    .contains_key(&name)
                    || name
                        .rsplit_once("::")
                        .is_some_and(|(_, local)| {
                            self.tables.extern_functions.contains_key(local)
                        });
                let owned =
                    crate::middle_end::interpreter::resolve_native_intrinsic(&name).is_none()
                        && !is_extern;
                let values = self.eval_call_args(args, frame.clone(), owned)?;
                self.call_named(&name, values, frame)
            }
            Expr::HandleCall {
                object,
                handle_name,
                args,
            } => {
                let object_value = self.eval_expr(object, frame.clone())?;
                let values = self.eval_call_args(args, frame.clone(), true)?;
                self.call_handle_value(&object_value, handle_name, values)
            }
            Expr::Lambda {
                params,
                return_type,
                body,
                ..
            } => Ok(Value::Function(FunctionValue {
                name: "<lambda>".to_string(),
                namespace: self.call_namespaces.last().cloned().flatten(),
                generics: Vec::new(),
                params: params.clone(),
                body: body.clone(),
                labels: Vec::new(),
                handle_block: Vec::new(),
                closure_env: Some(frame),
                return_type: return_type.clone().unwrap_or(BaseType::Unknown),
            })),
            Expr::Cast { expr, target_type } => {
                let mut value = self.eval_expr(expr, frame.clone())?;
                let source_type = match value.deref() {
                    Value::Struct { type_name, .. }
                    | Value::Enum {
                        enum_name: type_name,
                        ..
                    } => Some(type_name),
                    _ => None,
                };
                if let Some(source_type) = source_type
                    && let Some(mut function) = self.pick_method(&source_type, "cast", &[])
                {
                    let generic_frame = Frame::child(&frame);
                    for generic in &function.generics {
                        if let BaseType::GenericParam(name) = generic {
                            Frame::define(&generic_frame, name, Value::Type(target_type.clone()));
                            if let Some((_, name)) = name.rsplit_once("::") {
                                Frame::define(
                                    &generic_frame,
                                    name,
                                    Value::Type(target_type.clone()),
                                );
                            }
                        }
                    }
                    function.closure_env = Some(generic_frame);
                    return match self.invoke_function(function, Some(value), Vec::new())? {
                        ControlFlow::Normal(value) | ControlFlow::Return(value) => Ok(value),
                        ControlFlow::Throw(value) => Err(InterpreterError::new(format!(
                            "uncaught exception in cast handle: {value}"
                        ))),
                        ControlFlow::Break | ControlFlow::Continue => {
                            Err(InterpreterError::new("loop control escaped a cast handle"))
                        }
                    };
                }
                if self.is_share_typed(target_type)
                    && !matches!(
                        value.deref(),
                        Value::Struct { ref type_name, .. }
                            if base_type_name(type_name) == base_type_name(&target_type.as_str())
                    )
                {
                    value = self.wrap_share_value(value, expr, target_type, frame)?;
                }
                if matches!(
                    target_type,
                    BaseType::Int(_)
                        | BaseType::UInt(_)
                        | BaseType::ISize
                        | BaseType::USize
                        | BaseType::Float(_)
                ) && let Value::Enum {
                    enum_name, variant, ..
                } = value.deref()
                    && let Some(discriminant) = self.enum_discriminant(&enum_name, &variant)?
                {
                    return Ok(self.coerce_to_type(discriminant, target_type));
                }
                Ok(self.coerce_to_type(value, target_type))
            }
            Expr::TokenStream(stream) => Ok(Value::TokenStream(stream.clone())),
            Expr::Instantiate { target, args } => {
                let type_name = target.as_str();
                self.construct_struct(&type_name, args, frame)
            }
            Expr::New { type_node, target } => {
                // `new T[elems]` / `new T[](n)` — heap array allocation.
                // Pointer-typed declarations wrap the result in a `Ref`.
                if matches!(type_node, BaseType::Array { .. })
                    || matches!(&**target, Expr::ArrayLiteral(_))
                {
                    let items = match &**target {
                        Expr::ArrayLiteral(elements) => elements
                            .iter()
                            .map(|element| self.eval_expr(element, frame.clone()))
                            .collect::<Result<Vec<_>, _>>()?,
                        _ => {
                            let len = if let BaseType::Array { size, .. } = type_node {
                                (**size)
                                    .as_ref()
                                    .map(|size_expr| self.eval_expr(size_expr, frame.clone()))
                                    .transpose()?
                                    .and_then(|value| Self::value_to_usize(&value))
                                    .unwrap_or(0)
                            } else {
                                0
                            };
                            vec![Value::Undefined; len]
                        }
                    };
                    return Ok(Value::Array(Rc::new(RefCell::new(items))));
                }
                let empty_args: &[Expr] = &[];
                let (type_name, args) = match &**target {
                    Expr::Instantiate {
                        target: inner,
                        args,
                    } => (inner.as_str(), args.as_slice()),
                    Expr::Call { callee, args, .. } => (callee.as_str(), args.as_slice()),
                    other => (other.as_str(), empty_args),
                };
                let clean = base_type_name(&type_name);
                // `new int32(41)` on a primitive yields the pointee value;
                // `share`-typed declarations wrap it into the RC control
                // block and raw-pointer declarations turn it into a `Ref`.
                let known_composite = self.tables.structs.contains_key(clean)
                    || self.tables.blueprints.contains_key(clean)
                    || self.tables.enums.contains_key(clean);
                if !known_composite || Self::is_primitive_type_name(clean) {
                    return match args.first() {
                        Some(arg) => self.eval_expr(arg, frame),
                        None => self.eval_default(type_node, frame),
                    };
                }
                self.construct_struct(&type_name, args, frame)
            }
            Expr::PrefixUpdate { operator, right } => {
                self.eval_update_expr(right, operator, true, frame)
            }
            Expr::PostfixUpdate { left, operator } => {
                self.eval_update_expr(left, operator, false, frame)
            }
            _ => {
                let span = match expr {
                    Expr::MacroCall { span, .. } => format!(" at {span:?}"),
                    _ => " (source span unavailable: this Expr variant does not retain one)".into(),
                };
                Err(InterpreterError::unsupported(format!(
                    "unsupported interpreter expression variant {expr:?}{span}"
                )))
            }
        }
    }

    /// `++`/`--` on an lvalue. Implemented by rewriting to the matching
    /// compound reassign statement so operator handles (`+=`/`-=`) and
    /// every lvalue form (identifier, index, property, `*ptr`) reuse the
    /// existing `ReassignStmt` machinery. Prefix yields the new value,
    /// postfix the old.
    fn eval_update_expr(
        &mut self,
        target: &Expr,
        operator: &str,
        prefix: bool,
        frame: Rc<RefCell<Frame>>,
    ) -> Result<Value, InterpreterError> {
        if !Self::is_lvalue_expr(target) {
            return Err(InterpreterError::new(format!(
                "cannot apply {operator} to a non-assignable expression"
            )));
        }
        let old = self.eval_expr(target, frame.clone())?;
        let op = if operator == "++" { "+=" } else { "-=" };
        let stmt = Stmt::ReassignStmt {
            target: target.clone(),
            op: op.to_string(),
            value: Expr::LiteralInt(1),
        };
        self.eval_stmt(&stmt, frame.clone())?;
        if prefix {
            self.eval_expr(target, frame)
        } else {
            Ok(old)
        }
    }

    fn construct_struct(
        &mut self,
        type_name: &str,
        args: &[Expr],
        frame: EnvFrame,
    ) -> Result<Value, InterpreterError> {
        let declared_name = type_name
            .rsplit("::")
            .next()
            .unwrap_or(type_name)
            .trim_end_matches("()");
        let mut generic_bindings = std::collections::HashMap::new();
        let mut current_frame = Some(frame.clone());
        while let Some(current) = current_frame {
            let borrowed = current.borrow();
            for (name, value) in &borrowed.values {
                if let Value::Type(type_node) = &*value.borrow() {
                    generic_bindings
                        .entry(name.clone())
                        .or_insert_with(|| type_node.clone());
                }
            }
            current_frame = borrowed.parent.clone();
        }
        let resolved_name = BaseType::from_str(declared_name)
            .substitute_generics(&generic_bindings)
            .as_str();
        let clean_name = base_type_name(&resolved_name);
        let mut fields = IndexMap::new();
        if let Some(Decl::StructDecl {
            layout_fields,
            public_block,
            private_block,
            protected_block,
            ..
        }) = self.tables.structs.get(clean_name).cloned()
        {
            for field_decl in layout_fields
                .iter()
                .chain(public_block.iter())
                .chain(private_block.iter())
                .chain(protected_block.iter())
            {
                if let Decl::VarDecl {
                    name,
                    type_node,
                    value,
                    ..
                } = field_decl
                {
                    // `T field;` carries `Default(None)` — materialize the
                    // declared field type's default.
                    let field_value = if matches!(value, Expr::Default(_)) {
                        let default_ty = match value {
                            Expr::Default(Some(ty)) => ty.clone(),
                            _ => type_node.clone(),
                        };
                        self.eval_default(&default_ty, frame.clone())?
                    } else {
                        self.eval_expr(value, frame.clone())?
                    };
                    fields.insert(name.clone(), field_value);
                } else if let Decl::ArrayDecl {
                    name,
                    type_node,
                    length,
                    value,
                    ..
                } = field_decl
                {
                    let field_value =
                        self.eval_array_decl_value(type_node, length, value, frame.clone())?;
                    fields.insert(name.clone(), field_value);
                }
            }
        } else if let Some(blueprint_fields) = self.tables.blueprint_fields(clean_name) {
            for (name, type_node, default_value) in blueprint_fields {
                let value = match default_value {
                    Some(expr) => self.eval_expr(&expr, frame.clone())?,
                    None => self.eval_default(&type_node, frame.clone())?,
                };
                fields.insert(name, value);
            }
        }
        let has_initializer = self
            .tables
            .method(&resolved_name, "init", args.len())
            .is_some();
        if !has_initializer {
            let mut positional_index = 0;
            for arg in args {
                if let Expr::ObjectLiteral(statements) = arg {
                    let named_values = self.eval_object_literal(statements, "", frame.clone())?;
                    if let Value::Struct {
                        fields: named_fields,
                        ..
                    } = named_values
                    {
                        for (name, value) in named_fields.borrow().iter() {
                            fields.insert(name.clone(), value.clone());
                        }
                    }
                } else {
                    let value = self.store_container_value(arg, frame.clone())?;
                    // `Point(other_point)` — a same-type struct argument copies
                    // field-wise rather than binding positionally.
                    if let Value::Struct {
                        type_name: arg_type,
                        fields: arg_fields,
                    } = value.deref()
                        && base_type_name(&arg_type) == clean_name
                    {
                        for (field_name, field_value) in arg_fields.borrow().iter() {
                            fields.insert(field_name.clone(), field_value.clone());
                        }
                        continue;
                    }
                    if let Some((name, _)) = fields.get_index(positional_index) {
                        let name = name.clone();
                        fields.insert(name, value);
                        positional_index += 1;
                    }
                }
            }
        }
        let instance = Value::Struct {
            type_name: resolved_name.clone(),
            fields: Rc::new(RefCell::new(fields)),
        };
        if has_initializer {
            let args = self.eval_call_args(args, frame, true)?;
            let initialized = self.call_method_value(&instance, "init", args)?;
            if matches!(initialized.deref(), Value::Struct { .. }) {
                return Ok(initialized);
            }
        }
        Ok(instance)
    }

    fn eval_array_decl_value(
        &mut self,
        type_node: &BaseType,
        length: &Expr,
        value: &Expr,
        frame: EnvFrame,
    ) -> Result<Value, InterpreterError> {
        if !matches!(value, Expr::Default(None)) {
            let result = self.eval_expr(value, frame.clone())?;
            if Self::is_lvalue_expr(value) && Self::is_composite_value(&result) {
                return self.share_copy_deep(result, &frame);
            }
            return Ok(result);
        }
        let length = if matches!(length, Expr::Default(None)) {
            0
        } else {
            let length = self.eval_expr(length, frame.clone())?;
            Self::value_to_usize(&length).ok_or_else(|| {
                InterpreterError::new("array length must be a non-negative integer")
            })?
        };
        let mut values = Vec::with_capacity(length);
        for _ in 0..length {
            values.push(self.eval_default(type_node, frame.clone())?);
        }
        Ok(Value::Array(Rc::new(RefCell::new(values))))
    }

    fn eval_object_literal(
        &mut self,
        statements: &[Stmt],
        type_name: &str,
        frame: EnvFrame,
    ) -> Result<Value, InterpreterError> {
        let mut fields = IndexMap::new();
        for statement in statements {
            match statement {
                Stmt::ReassignStmt {
                    target: Expr::Identifier(name),
                    op,
                    value,
                } if op == "=" => {
                    fields.insert(name.clone(), self.eval_expr(value, frame.clone())?);
                }
                Stmt::Declaration(Decl::VarDecl { name, value, .. }) => {
                    fields.insert(name.clone(), self.eval_expr(value, frame.clone())?);
                }
                Stmt::ExpressionStmt(Expr::Spread { operand, .. }) => {
                    let value = self.eval_expr(operand, frame.clone())?.deref();
                    let Value::Struct {
                        fields: spread_fields,
                        ..
                    } = value
                    else {
                        return Err(InterpreterError::new(
                            "struct literal spread requires a struct value",
                        ));
                    };
                    for (name, value) in spread_fields.borrow().iter() {
                        fields.insert(name.clone(), value.clone());
                    }
                }
                other => {
                    return Err(InterpreterError::new(format!(
                        "unsupported object-literal field statement: {other:?}"
                    )));
                }
            }
        }
        Ok(Value::Struct {
            type_name: type_name.to_string(),
            fields: Rc::new(RefCell::new(fields)),
        })
    }

    /// Resolves a panic operand to `(message, exit_code)`. `Error` and
    /// other Panicable types go through their `panic()` handle, which must
    /// return an `Error` value carrying `message` and `code`; strings use
    /// their contents with exit code `1`.
    fn resolve_panic_payload(&mut self, value: &Value) -> Result<(String, i32), InterpreterError> {
        let deref = value.deref();
        match &deref {
            Value::Struct { .. } | Value::Enum { .. } => {
                if let Some(err) = self.try_handle_call(&deref, "panic", Vec::new())? {
                    let err = err.deref();
                    if let Value::Struct { fields, .. } = &err {
                        let borrowed = fields.borrow();
                        let message = borrowed
                            .get("message")
                            .map(|v| v.as_string())
                            .unwrap_or_default();
                        let code = borrowed
                            .get("code")
                            .map(|v| match v.deref() {
                                Value::Int(n) => n as i32,
                                Value::UInt(n) => n as i32,
                                Value::Bool(b) => b as i32,
                                _ => 1,
                            })
                            .unwrap_or(1);
                        return Ok((message, code));
                    }
                    return Ok((err.as_string(), 1));
                }
                let message = self.printable_string(&deref)?;
                Ok((message, 1))
            }
            Value::Str(s) => Ok((s.clone(), 1)),
            _ => Ok((deref.as_string(), 1)),
        }
    }

    /// String form of a value for `print`/`println`: struct/enum values
    /// dispatch their `display`/`as_str` handle first (matching the C
    /// backends' printable protocol); everything else uses `as_string`.
    fn printable_string(&mut self, value: &Value) -> Result<String, InterpreterError> {
        let deref = value.deref();
        let has_display_handle = matches!(deref, Value::Struct { .. } | Value::Enum { .. })
            || matches!(deref, Value::Array(_)) && !deref.is_string_array();
        if has_display_handle {
            let result = self.try_handle_call(&deref, "display", Vec::new())?;
            if let Some(result) = result {
                return Ok(result.as_string());
            }
        }
        Ok(deref.as_string())
    }

    /// `typeof(x)` / `@compile::sizeof(x)` reached runtime: produce a
    /// `Value::Type` descriptor (or size) from the operand's runtime value.
    /// Primitive widths are approximated — the interpreter does not track
    /// declared integer widths — but named struct/enum/blueprint types are
    /// exact.
    fn value_base_type(&self, value: &Value) -> BaseType {
        match value.deref() {
            Value::Int(_) => BaseType::from_str("int64"),
            Value::UInt(_) => BaseType::from_str("uint64"),
            Value::Float(_) => BaseType::from_str("float64"),
            Value::Bool(_) => BaseType::from_str("bool"),
            Value::Char(_) => BaseType::from_str("char"),
            Value::Str(_) => BaseType::from_str("str"),
            Value::Array(_) => BaseType::from_str("array"),
            Value::Tuple(_) => BaseType::from_str("tuple"),
            Value::Struct { ref type_name, .. } => BaseType::from_str(type_name),
            Value::Enum { ref enum_name, .. } => BaseType::from_str(enum_name),
            Value::Ref { .. } => BaseType::from_str("void*"),
            Value::Function(_) | Value::NativeFn(_) => BaseType::from_str("void()"),
            Value::Iterator { .. } => BaseType::from_str("iterator"),
            Value::Type(base) => base,
            _ => BaseType::Unknown,
        }
    }

    /// Property access on a `type<T>` value (`typeof(x).printable()`,
    /// `.size()`, `.name()`, ...). Mirrors `impl type<T>` reflection.
    fn eval_type_property(
        &self,
        base: &BaseType,
        property: &str,
    ) -> Result<Value, InterpreterError> {
        let type_name = base.as_str();
        let ft = FastType::from_name(&type_name);
        let has = |handle: &str| {
            self.tables.has_handle(&type_name, handle)
                || self.tables.method(&type_name, handle, 0).is_some()
        };
        match property {
            "printable" => Ok(Value::Bool(
                ft.printable() || has("display") || has("as_str"),
            )),
            "primitive" => Ok(Value::Bool(ft.is_primitive())),
            "pointer" => Ok(Value::Bool(ft.is_pointer())),
            "array" => Ok(Value::Bool(ft.is_array())),
            "size" => Ok(Value::UInt(base.size() as u128)),
            "name" | "as_str" => Ok(Value::Str(type_name.clone())),
            "kind" => Ok(Value::Str(type_name.clone())),
            "copyable" => Ok(Value::Bool(ft.copyable() || has("copy"))),
            "castable" => Ok(Value::Bool(ft.castable())),
            "panicable" => Ok(Value::Bool(ft.panicable() || has("panic"))),
            "shareable" => Ok(Value::Bool(ft.shareable() || has("share"))),
            "defaultable" => Ok(Value::Bool(ft.defaultable() || has("default"))),
            "on_heap" => Ok(Value::Bool(ft.on_heap())),
            "on_stack" => Ok(Value::Bool(ft.on_stack())),
            "constant" => Ok(Value::Bool(ft.is_constant())),
            "comptime" => Ok(Value::Bool(true)),
            "runtime" => Ok(Value::Bool(false)),
            "undefined" => Ok(Value::Bool(ft.is_undefined())),
            other => Err(InterpreterError::new(format!(
                "unknown type property '{other}'"
            ))),
        }
    }

    fn ffi_type(ty: &BaseType) -> FfiType {
        match ty {
            BaseType::Bool => FfiType::Bool,
            BaseType::Float(_) => FfiType::F64,
            BaseType::Int(_) | BaseType::ISize => FfiType::I64,
            BaseType::UInt(_) | BaseType::USize => FfiType::U64,
            BaseType::Str | BaseType::UStr => FfiType::String,
            BaseType::Void => FfiType::Void,
            BaseType::RawPointer(_) | BaseType::Address(_) | BaseType::Auto => FfiType::Opaque,
            BaseType::Array { .. } => FfiType::Opaque,
            _ => FfiType::Struct,
        }
    }

    fn resolve_ffi_library(header: Option<&str>) -> Result<String, InterpreterError> {
        let Some(header) = header else {
            return Ok(String::new());
        };
        [
            std::path::PathBuf::from(header),
            std::path::PathBuf::from("src/std").join(header),
        ]
        .into_iter()
        .find(|path| path.exists())
        .map(|path| path.to_string_lossy().into_owned())
        .or_else(|| {
            // System headers are compile-time declarations; their symbols
            // are resolved from the host process/runtime by FfiRegistry.
            (std::path::Path::new(header)
                .extension()
                .and_then(|ext| ext.to_str())
                == Some("h"))
            .then(String::new)
        })
        .ok_or_else(|| {
            InterpreterError::unsupported(format!(
                "interpreter cannot resolve extern C header '{header}'"
            ))
        })
    }

    /// `fast_thread_spawn(action)`: run the lama closure on a fresh
    /// interpreter inside a real OS thread (the C++ template path cannot
    /// accept a VM function value). Returns a 1-based handle index.
    fn native_thread_spawn(&mut self, args: &[Value]) -> Result<Value, InterpreterError> {
        let Some(Value::Function(mut function)) = args.first().map(Value::deref) else {
            return Err(InterpreterError::unsupported(
                "interpreter thread::spawn requires a function value",
            ));
        };
        // Captured environments are `Rc`-based and cannot cross threads.
        // Reject closures that actually reference captured locals instead of
        // silently dropping their values. Capture-free closures may keep an
        // unused frame reference, which is cleared below after the check.
        if self.closure_captures_locals(&function) {
            return Err(InterpreterError::new(
                "interpreter cannot send a closure that captures local variables across threads yet",
            ));
        }
        function.closure_env = None;
        let function = SendFunction(function);
        let main_ast = self.main_ast.clone();
        let module_asts = self.module_asts.clone();
        let handle = std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(move || Self::run_spawned_thread(function, main_ast, module_asts))
            .map_err(|error| {
                InterpreterError::new(format!("failed to spawn interpreter thread: {error}"))
            })?;
        self.threads.push(handle);
        Ok(Value::UInt(self.threads.len() as u128))
    }

    /// `fast_thread_join(handle)`: waits for a spawned interpreter thread.
    fn native_thread_join(&mut self, args: &[Value]) -> Result<Value, InterpreterError> {
        let index = args
            .first()
            .and_then(|value| match value.deref() {
                Value::UInt(n) => usize::try_from(n).ok(),
                Value::Int(n) => usize::try_from(n).ok(),
                _ => None,
            })
            .ok_or_else(|| InterpreterError::new("thread join requires a handle"))?;
        if index == 0 || index > self.threads.len() {
            return Err(InterpreterError::new("invalid interpreter thread handle"));
        }
        let handle = self.threads.remove(index - 1);
        match handle.join() {
            Ok(()) => Ok(Value::Int(0)),
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }

    /// Entry point for `thread::spawn`: runs the closure on a fresh
    /// interpreter with its own AST tables and root frame.
    fn run_spawned_thread(
        function: SendFunction,
        main_ast: Vec<Stmt>,
        module_asts: Vec<(String, Vec<Stmt>)>,
    ) {
        let mut vm = ValueInterpreter::new(&main_ast, &module_asts);
        let result = vm.call_function(function.0, Vec::new());
        if let Err(error) = result {
            eprintln!("interpreter thread failed: {}", error.message);
        }
    }

    fn call_named(
        &mut self,
        name: &str,
        args: Vec<Value>,
        frame: EnvFrame,
    ) -> Result<Value, InterpreterError> {
        // Compile-time intrinsics that remain meaningful at runtime:
        // `typeof` yields a `type<T>` descriptor, `sizeof` its byte size.
        let intrinsic_name = name
            .strip_prefix("@compile::")
            .unwrap_or(name)
            .trim_start_matches('$');
        match intrinsic_name {
            "typeof" => {
                let base = args
                    .first()
                    .map(|value| self.value_base_type(value))
                    .unwrap_or(BaseType::Unknown);
                return Ok(Value::Type(base));
            }
            "sizeof" => {
                let base = args
                    .first()
                    .map(|value| self.value_base_type(value))
                    .unwrap_or(BaseType::Unknown);
                return Ok(Value::UInt(base.size() as u128));
            }
            _ => {}
        }
        if name.starts_with("@compile::")
            && crate::middle_end::interpreter::resolve_native_intrinsic(name).is_none()
        {
            return Err(InterpreterError::unsupported(format!(
                "unexpanded compile-time call '{name}' reached runtime"
            )));
        }
        match crate::middle_end::interpreter::resolve_native_intrinsic(name) {
            Some(
                crate::middle_end::interpreter::NativeIntrinsic::Print
                | crate::middle_end::interpreter::NativeIntrinsic::Println
                | crate::middle_end::interpreter::NativeIntrinsic::Eprint
                | crate::middle_end::interpreter::NativeIntrinsic::Eprintln,
            ) => {
                let mut parts = Vec::with_capacity(args.len());
                for arg in &args {
                    parts.push(self.printable_string(arg)?);
                }
                let text = parts.join("");
                match crate::middle_end::interpreter::resolve_native_intrinsic(name) {
                    Some(crate::middle_end::interpreter::NativeIntrinsic::Println) => {
                        println!("{text}");
                    }
                    Some(crate::middle_end::interpreter::NativeIntrinsic::Eprint) => {
                        crate::middle_end::interpreter::write_stderr_colored(&text, false);
                    }
                    Some(crate::middle_end::interpreter::NativeIntrinsic::Eprintln) => {
                        crate::middle_end::interpreter::write_stderr_colored(&text, true);
                    }
                    _ => {
                        print!("{text}");
                    }
                }
                return Ok(Value::Void);
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::StringLength) => {
                return Ok(Value::Int(
                    args.first()
                        .map(|value| value.as_string().chars().count() as i128)
                        .unwrap_or(0),
                ));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::ArrayLength) => {
                return Ok(Value::Int(match args.first().map(Value::deref) {
                    Some(Value::Array(values)) => values.borrow().len() as i128,
                    _ => 0,
                }));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::MathAbs) => {
                return match args.first().map(Value::deref) {
                    Some(Value::Int(value)) => Ok(Value::Int(value.abs())),
                    Some(Value::Float(value)) => Ok(Value::Float(value.abs())),
                    _ => Err(InterpreterError::new("abs expects a numeric value")),
                };
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::MathSqrt) => {
                return match args.first().map(Value::deref) {
                    Some(Value::Float(value)) => Ok(Value::Float(value.sqrt())),
                    Some(Value::Int(value)) => Ok(Value::Float((value as f64).sqrt())),
                    _ => Err(InterpreterError::new("sqrt expects a numeric value")),
                };
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::MathPow) => {
                let base = args
                    .first()
                    .map(Value::as_string)
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(0.0);
                let exponent = args
                    .get(1)
                    .map(Value::as_string)
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(0.0);
                return Ok(Value::Float(base.powf(exponent)));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::MathSin) => {
                let value = args
                    .first()
                    .map(Value::as_string)
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(0.0);
                return Ok(Value::Float(value.sin()));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::MathCos) => {
                let value = args
                    .first()
                    .map(Value::as_string)
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(0.0);
                return Ok(Value::Float(value.cos()));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::MathTan) => {
                let value = args
                    .first()
                    .map(Value::as_string)
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(0.0);
                return Ok(Value::Float(value.tan()));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::MathFloor) => {
                let value = args
                    .first()
                    .map(Value::as_string)
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(0.0);
                return Ok(Value::Float(value.floor()));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::MathCeil) => {
                let value = args
                    .first()
                    .map(Value::as_string)
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(0.0);
                return Ok(Value::Float(value.ceil()));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::FsRead) => {
                let path = args.first().map(Value::as_string).unwrap_or_default();
                return std::fs::read_to_string(path)
                    .map(Value::Str)
                    .map_err(|error| InterpreterError::new(error.to_string()));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::FsWrite) => {
                let path = args.first().map(Value::as_string).unwrap_or_default();
                let content = args.get(1).map(Value::as_string).unwrap_or_default();
                return std::fs::write(path, content)
                    .map(|_| Value::Void)
                    .map_err(|error| InterpreterError::new(error.to_string()));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::FsAppend) => {
                use std::io::Write;
                let path = args.first().map(Value::as_string).unwrap_or_default();
                let content = args.get(1).map(Value::as_string).unwrap_or_default();
                let mut file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .map_err(|error| InterpreterError::new(error.to_string()))?;
                file.write_all(content.as_bytes())
                    .map(|_| Value::Void)
                    .map_err(|error| InterpreterError::new(error.to_string()))?;
                return Ok(Value::Void);
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::FsExists) => {
                return Ok(Value::Bool(
                    std::path::Path::new(&args.first().map(Value::as_string).unwrap_or_default())
                        .exists(),
                ));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::FsRemove) => {
                let path = args.first().map(Value::as_string).unwrap_or_default();
                let result = if std::path::Path::new(&path).is_dir() {
                    std::fs::remove_dir_all(path)
                } else {
                    std::fs::remove_file(path)
                };
                return result
                    .map(|_| Value::Void)
                    .map_err(|error| InterpreterError::new(error.to_string()));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::FsMkdir) => {
                let path = args.first().map(Value::as_string).unwrap_or_default();
                return std::fs::create_dir_all(path)
                    .map(|_| Value::Void)
                    .map_err(|error| InterpreterError::new(error.to_string()));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::FsListDir) => {
                let path = args
                    .first()
                    .map(Value::as_string)
                    .unwrap_or_else(|| ".".into());
                let entries = std::fs::read_dir(path)
                    .map_err(|error| InterpreterError::new(error.to_string()))?
                    .filter_map(Result::ok)
                    .map(|entry| Value::Str(entry.file_name().to_string_lossy().into_owned()))
                    .collect();
                return Ok(Value::Array(Rc::new(RefCell::new(entries))));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::TimeMonotonicNs) => {
                return Ok(Value::UInt(
                    INTERPRETER_TIME_START
                        .get_or_init(std::time::Instant::now)
                        .elapsed()
                        .as_nanos(),
                ));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::TimeSleepMs) => {
                let ms = args
                    .first()
                    .map(Value::as_string)
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(0)
                    .max(0) as u64;
                std::thread::sleep(std::time::Duration::from_millis(ms));
                return Ok(Value::Void);
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::Input) => {
                use std::io::BufRead;
                let mut input = String::new();
                std::io::stdin()
                    .lock()
                    .read_line(&mut input)
                    .map_err(|error| InterpreterError::new(error.to_string()))?;
                return Ok(Value::Str(input.trim_end_matches(['\r', '\n']).to_string()));
            }
            Some(crate::middle_end::interpreter::NativeIntrinsic::TomlParse) => {
                let source = args.first().map(Value::as_string).unwrap_or_default();
                let document = source
                    .parse::<toml::Value>()
                    .map_err(|error| InterpreterError::new(error.to_string()))?;
                return Ok(Value::TomlDoc(document));
            }
            Some(
                crate::middle_end::interpreter::NativeIntrinsic::TomlGetString
                | crate::middle_end::interpreter::NativeIntrinsic::TomlGetInt
                | crate::middle_end::interpreter::NativeIntrinsic::TomlGetBool
                | crate::middle_end::interpreter::NativeIntrinsic::TomlGetArray,
            ) => {
                let doc = args
                    .first()
                    .ok_or_else(|| InterpreterError::new("toml getter requires a document"))?;
                let key = args.get(1).map(Value::as_string).unwrap_or_default();
                let value = match doc.deref() {
                    Value::TomlDoc(document) => document
                        .get(&key)
                        .cloned()
                        .unwrap_or(toml::Value::Boolean(false)),
                    _ => return Err(InterpreterError::new("toml getter requires a TomlDoc")),
                };
                let intrinsic = crate::middle_end::interpreter::resolve_native_intrinsic(name);
                return match (intrinsic, value) {
                    (
                        Some(crate::middle_end::interpreter::NativeIntrinsic::TomlGetString),
                        toml::Value::String(value),
                    ) => Ok(Value::Str(value)),
                    (
                        Some(crate::middle_end::interpreter::NativeIntrinsic::TomlGetInt),
                        toml::Value::Integer(value),
                    ) => Ok(Value::Int(value as i128)),
                    (
                        Some(crate::middle_end::interpreter::NativeIntrinsic::TomlGetBool),
                        toml::Value::Boolean(value),
                    ) => Ok(Value::Bool(value)),
                    (
                        Some(crate::middle_end::interpreter::NativeIntrinsic::TomlGetArray),
                        toml::Value::Array(values),
                    ) => Ok(Value::Array(Rc::new(RefCell::new(
                        values
                            .into_iter()
                            .map(|value| Value::Str(value.to_string()))
                            .collect(),
                    )))),
                    _ => Ok(Value::Undefined),
                };
            }
            _ => {}
        }
        if let Some(externals) = self.tables.extern_functions.get(name).cloned()
            && let Some(external) = externals
                .into_iter()
                .find(|candidate| candidate.params.len() == args.len())
        {
            // `fast_thread_spawn`/`fast_thread_join` are C++-only templates in
            // clib/thread.h: a lama closure cannot be a C callback. Run the
            // closure on a fresh interpreter inside a real OS thread instead.
            match external.symbol.as_str() {
                "fast_thread_spawn" => return self.native_thread_spawn(&args),
                "fast_thread_join" => return self.native_thread_join(&args),
                _ => {}
            }
            let library = Self::resolve_ffi_library(external.library.as_deref())?;
            let signature = FfiSignature {
                args: external.params.iter().map(Self::ffi_type).collect(),
                result: Self::ffi_type(&external.return_type),
            };
            let value = self
                .ffi
                .call(library, external.symbol.as_bytes(), &signature, &args)?;
            if let (BaseType::Struct { name, fields, .. }, Value::Tuple(values)) =
                (&external.return_type, &value)
            {
                let mut output = IndexMap::new();
                let mut remaining = values.clone();
                let mut ordered_fields: Vec<_> = fields.iter().collect();
                ordered_fields.sort_by_key(|(field_name, field_type)| {
                    let kind = match field_type {
                        BaseType::Int(_)
                        | BaseType::UInt(_)
                        | BaseType::ISize
                        | BaseType::USize => 0,
                        BaseType::Float(_) => 1,
                        _ => 2,
                    };
                    (kind, field_name.as_str())
                });
                for (index, (field_name, field_type)) in ordered_fields.into_iter().enumerate() {
                    let compatible = |value: &Value| match field_type {
                        BaseType::Float(_) => matches!(value.deref(), Value::Float(_)),
                        BaseType::Int(_) | BaseType::ISize => {
                            matches!(value.deref(), Value::Int(_) | Value::UInt(_))
                        }
                        BaseType::UInt(_) | BaseType::USize => {
                            matches!(value.deref(), Value::Int(_) | Value::UInt(_))
                        }
                        _ => true,
                    };
                    let field_value = remaining
                        .iter()
                        .position(compatible)
                        .map(|position| remaining.remove(position))
                        .or_else(|| values.get(index).cloned())
                        .unwrap_or_else(|| {
                            self.eval_default(field_type, self.root.clone())
                                .unwrap_or(Value::Undefined)
                        });
                    output.insert(field_name.clone(), field_value);
                }
                return Ok(Value::Struct {
                    type_name: name.clone(),
                    fields: Rc::new(RefCell::new(output)),
                });
            }
            return Ok(value);
        }
        // Module-qualified calls are represented by the loader as a
        // namespace plus a function name, while the function declarations
        // themselves retain their local name.  Resolve the exact spelling
        // first, then use the final path component for imported module
        // functions (the semantic pass has already enforced visibility).
        let function = self.pick_function(name, &args).or_else(|| {
            name.rsplit_once("::")
                .and_then(|(_, local)| self.pick_function(local, &args))
        });
        let mut init_receiver = None;
        let function = function.or_else(|| {
            // `Type::method(args)` static dispatch: the method tables
            // key impl/static-block functions as `Type::method`.
            name.rsplit_once("::")
                .and_then(|(ty, method)| {
                    self.pick_method(ty, method, &args).inspect(|_function| {
                        // `Type::init(args)` is the constructor convention:
                        // bind a default-constructed instance as `this` so
                        // field writes inside `init` have a receiver.
                        if method == "init" {
                            init_receiver =
                                self.construct_struct(ty, &[], frame.clone()).ok();
                        }
                    })
                })
        });
        let Some(function) = function else {
            // `extern fn puts(char[])` — body-less libc prototypes have no
            // interpreter body; `puts` maps to print + newline.
            if name == "puts" || name.ends_with("::puts") {
                for arg in &args {
                    print!("{}", arg.as_string());
                }
                println!();
                return Ok(Value::Int(0));
            }
            return Err(InterpreterError::unsupported(format!(
                "function '{name}' is not available in the interpreter"
            )));
        };
        let flow = match init_receiver {
            Some(instance) => self.invoke_function(function, Some(instance), args)?,
            None => self.call_function(function, args)?,
        };
        match flow {
            ControlFlow::Normal(value) | ControlFlow::Return(value) => Ok(value),
            ControlFlow::Throw(value) => Err(InterpreterError::new(format!(
                "uncaught exception: {value}"
            ))),
            ControlFlow::Break | ControlFlow::Continue => {
                Err(InterpreterError::new("loop control escaped function"))
            }
        }
    }

    /// Returns a value only for primitive `bool` operands. Other types must
    /// use a registered operator handle or produce a type error.
    fn nullable_bool(value: &Value) -> Option<bool> {
        match value.deref() {
            Value::Bool(b) => Some(b),
            _ => None,
        }
    }

    /// Arity compatibility shared by `ProgramTables::function`/`method`:
    /// required params (no default, non-variadic) must be covered, total
    /// args must fit unless a variadic param absorbs the rest.
    fn arity_matches(function: &FunctionValue, arity: usize) -> bool {
        let required = function
            .params
            .iter()
            .filter(|param| param.default_value.is_none() && !param.is_variadic)
            .count();
        (function.params.iter().any(|param| param.is_variadic) && arity >= required)
            || (arity >= required && arity <= function.params.len())
    }

    /// Scores how well `value` fits declared parameter type `ty`:
    /// 0 = exact kind, 1 = implicit scalar conversion, 2 = permissive
    /// fallback. Lower is better; candidates are compared by total score.
    fn overload_score(value: &Value, ty: &BaseType) -> u32 {
        fn callable_type(ty: &BaseType) -> bool {
            match ty {
                BaseType::Function { .. } | BaseType::Fn { .. } | BaseType::Lambda { .. } => true,
                BaseType::RawPointer(inner) | BaseType::Address(inner) => callable_type(inner),
                BaseType::Blueprint { generics, .. }
                | BaseType::Struct { generics, .. }
                | BaseType::Enum { generics, .. } => generics.iter().any(callable_type),
                _ => false,
            }
        }
        if matches!(value, Value::Ref { .. })
            && matches!(ty, BaseType::RawPointer(_) | BaseType::Address(_))
        {
            return 0;
        }
        if matches!(value.deref(), Value::Function(_)) && callable_type(ty) {
            return 0;
        }
        let deref = value.deref();
        let numeric = |v: &Value| {
            matches!(
                v,
                Value::Int(_) | Value::UInt(_) | Value::Float(_) | Value::Char(_)
            )
        };
        match (&deref, ty) {
            (Value::Int(_), BaseType::Int(_) | BaseType::ISize)
            | (Value::UInt(_), BaseType::UInt(_) | BaseType::USize)
            | (Value::Float(_), BaseType::Float(_))
            | (Value::Bool(_), BaseType::Bool)
            | (Value::Char(_), BaseType::Char | BaseType::UChar)
            | (Value::Str(_), BaseType::Str | BaseType::UStr)
            | (Value::Void, BaseType::Void) => 0,
            (Value::Struct { .. } | Value::Enum { .. }, BaseType::Object) => 0,
            (Value::Str(_), BaseType::Array { base_type, .. })
                if matches!(**base_type, BaseType::Char | BaseType::UChar) =>
            {
                0
            }
            // `char[]` buffers decay to `str` at call boundaries, matching
            // the `char[] -> str` coercion applied at declarations/returns.
            (Value::Array(_), BaseType::Str | BaseType::UStr) => 1,
            (Value::Array(_), BaseType::Array { .. }) => 0,
            (
                Value::Function(_),
                BaseType::Function { .. } | BaseType::Lambda { .. } | BaseType::Fn { .. },
            ) => 0,
            (_, BaseType::GenericParam(_)) => 2,
            (_, BaseType::Unknown | BaseType::Auto) => 2,
            (Value::Iterator { .. }, BaseType::Blueprint { name, .. })
                if base_type_name(name) == "iterator" =>
            {
                0
            }
            (Value::Struct { type_name, .. }, BaseType::Struct { name, .. })
            | (
                Value::Enum {
                    enum_name: type_name,
                    ..
                },
                BaseType::Enum { name, .. },
            )
            | (
                Value::Enum {
                    enum_name: type_name,
                    ..
                },
                BaseType::Blueprint { name, .. },
            )
            | (Value::Struct { type_name, .. }, BaseType::Blueprint { name, .. })
            | (Value::Struct { type_name, .. }, BaseType::Enum { name, .. }) => {
                if base_type_name(type_name) == base_type_name(name) {
                    0
                } else {
                    3
                }
            }
            // Pointer-typed slots (`void*` handles, `T*`) carry integer
            // stand-ins in the VM (`thread` handles, FFI results).
            (
                Value::Int(_) | Value::UInt(_) | Value::Undefined,
                BaseType::RawPointer(_) | BaseType::Address(_),
            ) => 1,
            // Scalar conversions the native call boundary performs:
            // char <-> any numeric, int/uint <-> float, sign widening.
            (Value::Char(_) | Value::UInt(_), BaseType::Int(_) | BaseType::ISize) => 1,
            (Value::Char(_) | Value::Int(_), BaseType::UInt(_) | BaseType::USize) => 1,
            (Value::Int(_) | Value::UInt(_) | Value::Char(_), BaseType::Float(_)) => 1,
            (Value::Int(_), BaseType::Char | BaseType::UChar) => 1,
            (Value::Undefined, _) => 1,
            _ if numeric(&deref)
                && matches!(
                    ty,
                    BaseType::Int(_)
                        | BaseType::UInt(_)
                        | BaseType::Float(_)
                        | BaseType::ISize
                        | BaseType::USize
                        | BaseType::Char
                        | BaseType::UChar
                ) =>
            {
                2
            }
            _ => 3,
        }
    }

    /// Picks the best overload among `candidates` for `args`: arity must
    /// match, then lowest summed per-argument score wins (ties keep
    /// registration order, matching prior first-match behavior).
    fn pick_overload(
        candidates: impl IntoIterator<Item = FunctionValue>,
        args: &[Value],
    ) -> Option<FunctionValue> {
        let mut best: Option<(u32, FunctionValue)> = None;
        for function in candidates {
            if !Self::arity_matches(&function, args.len()) {
                continue;
            }
            // Non-variadic params bind positionally; extra args land in
            // the variadic param and are not scored.
            let fixed = function
                .params
                .iter()
                .take_while(|param| !param.is_variadic)
                .count();
            let scores = args
                .iter()
                .enumerate()
                .filter(|(i, _)| *i < fixed)
                .map(|(i, arg)| {
                    let parameter_type = &function.params[i].type_node;
                    let matches_generic = function.generics.iter().any(|generic| {
                        let generic_name = generic.as_str();
                        let generic_name = generic_name.trim_start_matches("...");
                        let parameter_name = match parameter_type {
                            BaseType::GenericParam(name)
                            | BaseType::Blueprint { name, .. }
                            | BaseType::Struct { name, .. }
                            | BaseType::Enum { name, .. } => Some(name.as_str()),
                            _ => None,
                        };
                        parameter_name.is_some_and(|name| {
                            base_type_name(name) == base_type_name(generic_name)
                        })
                    });
                    if matches_generic {
                        2
                    } else {
                        Self::overload_score(arg, parameter_type)
                    }
                })
                .collect::<Vec<_>>();
            if scores.iter().any(|score| *score >= 3) {
                continue;
            }
            let score = scores.into_iter().sum();
            if best.as_ref().is_none_or(|(s, _)| score < *s) {
                best = Some((score, function));
            }
        }
        best.map(|(_, function)| function)
    }

    /// Type-aware global function resolution (overloads included).
    fn pick_function(&self, name: &str, args: &[Value]) -> Option<FunctionValue> {
        let target = self
            .tables
            .function_aliases
            .get(name)
            .map(String::as_str)
            .unwrap_or(name);
        // Unqualified calls inside a namespaced function resolve against
        // that namespace first (e.g. `helper()` inside `other_mod` must not
        // bind to `probe_mod`'s private `helper`).
        if !target.contains("::")
            && let Some(namespace) = self.call_namespaces.last().and_then(|n| n.as_deref())
        {
            let qualified = format!("{namespace}::{target}");
            if let Some(function) = Self::pick_overload(
                self.tables.functions_named(&qualified).iter().cloned(),
                args,
            ) {
                return Some(function);
            }
        }
        Self::pick_overload(self.tables.functions_named(target).iter().cloned(), args)
    }

    /// Type-aware method/handle resolution (overloads included).
    fn pick_method(
        &self,
        type_name: &str,
        method_name: &str,
        args: &[Value],
    ) -> Option<FunctionValue> {
        let method_name = if method_name == "new" {
            "$new"
        } else {
            method_name
        };
        Self::pick_overload(self.tables.methods_named(type_name, method_name), args)
    }

    /// Numeric kinds eligible for mixed-type arithmetic promotion.
    fn is_numeric_kind(value: &Value) -> bool {
        matches!(
            value,
            Value::Int(_) | Value::UInt(_) | Value::Float(_) | Value::Char(_)
        )
    }

    fn is_scalar_kind(value: &Value) -> bool {
        matches!(
            value,
            Value::Int(_) | Value::UInt(_) | Value::Float(_) | Value::Bool(_) | Value::Char(_)
        )
    }

    fn array_element_type_name(value: &Value) -> String {
        match value.deref() {
            Value::Int(_) => "int32".to_string(),
            Value::UInt(_) => "uint32".to_string(),
            Value::Float(_) => "float64".to_string(),
            Value::Bool(_) => "bool".to_string(),
            Value::Char(_) => "char".to_string(),
            Value::Str(_) => "str".to_string(),
            Value::Struct { type_name, .. } => base_type_name(type_name.as_str()).to_string(),
            Value::Enum { enum_name, .. } => base_type_name(enum_name.as_str()).to_string(),
            Value::Array(items) => {
                let inner = items
                    .borrow()
                    .first()
                    .map(Self::array_element_type_name)
                    .unwrap_or_else(|| "unknown".to_string());
                format!("array<{}>", inner)
            }
            _ => "unknown".to_string(),
        }
    }

    fn array_receiver_type(items: &Rc<RefCell<Vec<Value>>>) -> String {
        let elem = items
            .borrow()
            .first()
            .map(Self::array_element_type_name)
            .unwrap_or_else(|| "unknown".to_string());
        format!("array<{}>", elem)
    }

    fn value_kind_name(value: &Value) -> &'static str {
        match value.deref() {
            Value::Int(_) => "int",
            Value::UInt(_) => "uint",
            Value::Float(_) => "float",
            Value::Bool(_) => "bool",
            Value::Char(_) => "char",
            Value::Str(_) => "str",
            Value::Void => "void",
            Value::Undefined => "undefined",
            Value::Array(_) => "array",
            Value::Iterator { .. } => "iterator",
            Value::Tuple(_) => "tuple",
            Value::Struct { .. } => "struct",
            Value::Enum { .. } => "enum",
            Value::Function(_) | Value::NativeFn(_) => "function",
            Value::Ref { .. } => "reference",
            Value::Type(_) => "type",
            Value::TokenStream(_) => "tokenstream",
            Value::Token(_) => "token",
            Value::TokenKind { .. } => "tokekind",
            Value::AstItem(_) => "astitem",
            Value::TomlDoc(_) => "tomldoc",
        }
    }

    /// Handle-first binary dispatch: when the left operand's type declares
    /// the `HandleMethods` variant for `operator`, invoke it and return its
    /// actual result. Returns `Ok(None)` when no handle applies.
    fn try_handle_binary(
        &mut self,
        operator: &str,
        left: &Value,
        right: &Value,
    ) -> Result<Option<Value>, InterpreterError> {
        let handle = op_to_handle(operator);
        let handle_name = handle.as_str();
        if handle_name.is_empty() {
            return Ok(None);
        }
        self.try_handle_call(left, handle_name, vec![right.clone()])
    }

    /// Handle-first unary dispatch for `not`/`negate`-style handles.
    fn try_handle_unary(
        &mut self,
        handle_name: &str,
        operand: &Value,
    ) -> Result<Option<Value>, InterpreterError> {
        self.try_handle_call(operand, handle_name, Vec::new())
    }

    /// Resolves `type::handle_name` for the value's type and invokes it with
    /// `this` bound to the (dereferenced) receiver. Built-in handles for
    /// arrays, strings, and iterators are handled here as well. Returns
    /// `Ok(None)` when the type does not implement the handle.
    fn try_handle_call(
        &mut self,
        receiver: &Value,
        handle_name: &str,
        args: Vec<Value>,
    ) -> Result<Option<Value>, InterpreterError> {
        self.handle_depth += 1;
        if self.handle_depth > 200 {
            panic!("try_handle_call recursion too deep: {handle_name}");
        }
        let result = self.try_handle_call_inner(receiver, handle_name, args);
        self.handle_depth -= 1;
        result
    }

    fn try_handle_call_inner(
        &mut self,
        receiver: &Value,
        handle_name: &str,
        args: Vec<Value>,
    ) -> Result<Option<Value>, InterpreterError> {
        let deref = receiver.deref();
        match &deref {
            Value::Struct { type_name, .. }
            | Value::Enum {
                enum_name: type_name,
                ..
            } => {
                let Some(function) = self.pick_method(type_name, handle_name, &args) else {
                    return Ok(None);
                };
                self.invoke_handle_result(function, deref.clone(), args)
            }
            Value::Array(items) => match handle_name {
                "index_access" => {
                    let array_type = Self::array_receiver_type(items);
                    if let Some(function) = self.pick_method(&array_type, handle_name, &args)
                        && !self.active_handles.contains(&function.name)
                    {
                        return self.invoke_handle_result(function, deref.clone(), args);
                    }
                    let idx = args.first().and_then(Self::value_to_usize).ok_or_else(|| {
                        InterpreterError::new("index_access requires an integer index")
                    })?;
                    items.borrow().get(idx).cloned().map(Some).ok_or_else(|| {
                        InterpreterError::new(format!("array index {idx} out of bounds"))
                    })
                }
                "iter" => Ok(Some(Value::Iterator {
                    items: items.clone(),
                    index: Rc::new(RefCell::new(0)),
                })),
                // `len` is the array intrinsic. `size` is a regular stdlib
                // method and is resolved through the method table below.
                "len" => Ok(Some(Value::Int(items.borrow().len() as i128))),
                "push" => {
                    if let Some(item) = args.first() {
                        items.borrow_mut().push(item.clone());
                    }
                    Ok(Some(Value::Void))
                }
                "pop" => Ok(Some(items.borrow_mut().pop().unwrap_or(Value::Undefined))),
                _ => {
                    // `impl<T> T[]` methods (`is_empty`, `first`, `map`,
                    // `slice`, ...) dispatch with `this` bound to the array.
                    let array_type = Self::array_receiver_type(items);
                    let Some(function) = self.pick_method(&array_type, handle_name, &args) else {
                        return Ok(None);
                    };
                    self.invoke_handle_result(function, deref.clone(), args)
                }
            },
            Value::Iterator { items, index } => match handle_name {
                "is_done_iter" => Ok(Some(Value::Bool(*index.borrow() >= items.borrow().len()))),
                "next" => {
                    let item = {
                        let mut i = index.borrow_mut();
                        let item = items.borrow().get(*i).cloned();
                        if item.is_some() {
                            *i += 1;
                        }
                        item
                    };
                    // Elements alias the source array's storage; hand the
                    // caller an owned copy so its drops stay local.
                    match item {
                        Some(value) => {
                            let item_frame = Frame::child(&self.root);
                            self.share_copy_deep(value, &item_frame).map(Some)
                        }
                        None => Err(InterpreterError::new("iterator is done")),
                    }
                }
                _ => Ok(None),
            },
            Value::Str(s) => {
                match handle_name {
                    "index_access" => {
                        if let Some(function) = self.pick_method("str", handle_name, &args)
                            && !self.active_handles.contains(&function.name)
                        {
                            return self.invoke_handle_result(function, deref.clone(), args);
                        }
                        let idx = args.first().and_then(Self::value_to_usize).ok_or_else(|| {
                            InterpreterError::new("index_access requires an integer index")
                        })?;
                        s.chars()
                            .nth(idx)
                            .map(Value::Char)
                            .map(Some)
                            .ok_or_else(|| {
                                InterpreterError::new(format!("string index {idx} out of bounds"))
                            })
                    }
                    "iter" => {
                        let chars: Vec<Value> = s.chars().map(Value::Char).collect();
                        Ok(Some(Value::Iterator {
                            items: Rc::new(RefCell::new(chars)),
                            index: Rc::new(RefCell::new(0)),
                        }))
                    }
                    "len" => Ok(Some(Value::Int(s.len() as i128))),
                    _ => {
                        // String arithmetic/equality use the interpreter's
                        // primitive semantics.  Only ordinary array methods are
                        // delegated to the canonical `array<char>` stdlib impl;
                        // do not let its generic `add` handle turn scalars into
                        // character arrays.
                        if HandleMethods::from_str(handle_name)
                            .as_cpp_operator()
                            .is_some()
                        {
                            return Ok(None);
                        }
                        // `str` is the interpreter's scalar representation of a
                        // `char[]`.  Resolve its ordinary methods through the
                        // canonical `array<T>` stdlib implementation instead of
                        // maintaining a second string-specific method table.
                        let array_value = Value::Array(Rc::new(RefCell::new(
                            s.chars().map(Value::Char).collect(),
                        )));
                        let Some(function) = self.pick_method("array<char>", handle_name, &args) else {
                            return Ok(None);
                        };
                        self.invoke_handle_result(function, array_value, args)
                    }
                }
            }
            // `typeof(x).prop()` / `type<T>` reflection: properties on a
            // type descriptor return their value directly; `has_handle` /
            // `has_method` / `has_field` take a name argument.
            Value::Type(base) => match handle_name {
                "default" => self.eval_default(base, self.root.clone()).map(Some),
                "index_access" => {
                    let type_name = base.as_str();
                    if !self.tables.enums.contains_key(base_type_name(&type_name)) {
                        return Ok(None);
                    }
                    // `Enum[tag]` accepts a string discriminant (e.g.
                    // `Document["html"]`) as well as a numeric index. The tag
                    // may arrive as `char[]`, which stringifies identically.
                    let index_value = args.first().map(Value::deref).map(|value| {
                        if matches!(value, Value::Array(_)) && value.is_string_array() {
                            Value::Str(value.as_string())
                        } else {
                            value
                        }
                    });
                    match index_value {
                        Some(Value::Str(tag)) => Ok(self
                            .enum_variant_for_tag(&type_name, &tag)
                            .map(|(variant, _)| Value::Enum {
                                enum_name: type_name.clone(),
                                variant,
                                payload: Vec::new(),
                            })),
                        Some(index) => {
                            let index = Self::value_to_usize(&index).ok_or_else(|| {
                                InterpreterError::new(format!(
                                    "enum type index must be an integer, got {index:?} for {type_name}"
                                ))
                            })?;
                            self.enum_variant_at(&type_name, index)
                        }
                        None => Err(InterpreterError::new(
                            "enum type index must be an integer",
                        )),
                    }
                }
                "has_handle" | "has_method" | "has_field" => {
                    let member = args.first().map(|v| v.as_string()).unwrap_or_default();
                    let type_name = base.as_str();
                    let found = match handle_name {
                        "has_handle" => self.tables.has_handle(&type_name, &member),
                        "has_method" => self.tables.method(&type_name, &member, 0).is_some(),
                        _ => false,
                    };
                    Ok(Some(Value::Bool(found)))
                }
                _ => self.eval_type_property(base, handle_name).map(Some),
            },
            // Scalar `copy`/`as_str` handles: value types copy by value and
            // stringify through `as_string`.
            Value::Bool(_) => match handle_name {
                "copy" | "clone" => Ok(Some(deref.clone())),
                "display" | "as_str" => Ok(Some(Value::Str(deref.as_string()))),
                _ => {
                    let Some(function) = self.pick_method("bool", handle_name, &args) else {
                        return Ok(None);
                    };
                    self.invoke_handle_result(function, deref.clone(), args)
                }
            },
            Value::Char(_) => match handle_name {
                "copy" | "clone" => Ok(Some(deref.clone())),
                "display" | "as_str" => Ok(Some(Value::Str(deref.as_string()))),
                _ => {
                    let Some(function) = self.pick_method("char", handle_name, &args) else {
                        return Ok(None);
                    };
                    self.invoke_handle_result(function, deref.clone(), args)
                }
            },
            Value::Int(_) | Value::UInt(_) | Value::Float(_) => match handle_name {
                "copy" | "clone" => Ok(Some(deref.clone())),
                "display" | "as_str" => Ok(Some(Value::Str(deref.as_string()))),
                _ => Ok(None),
            },
            _ => Ok(None),
        }
    }

    fn value_has_handle(&self, receiver: &Value, handle_name: &str) -> bool {
        match receiver.deref() {
            Value::Struct { type_name, .. }
            | Value::Enum {
                enum_name: type_name,
                ..
            } => self.tables.has_handle(&type_name, handle_name),
            Value::Bool(_) => self.tables.has_handle("bool", handle_name),
            _ => false,
        }
    }

    /// Runs a resolved handle/method `FunctionValue` and normalizes its
    /// `ControlFlow` into `Option<Value>` for `try_handle_call`.
    fn invoke_handle_result(
        &mut self,
        function: FunctionValue,
        this: Value,
        args: Vec<Value>,
    ) -> Result<Option<Value>, InterpreterError> {
        let handle_name = function.name.clone();
        self.active_handles.push(handle_name);
        let result = self.invoke_function(function, Some(this), args);
        self.active_handles.pop();
        match result? {
            ControlFlow::Normal(value) | ControlFlow::Return(value) => Ok(Some(value)),
            ControlFlow::Throw(value) => Err(InterpreterError::new(format!(
                "uncaught exception: {value}"
            ))),
            ControlFlow::Break | ControlFlow::Continue => {
                Err(InterpreterError::new("loop control escaped handle"))
            }
        }
    }

    /// `obj.method(args)` / `obj-.handle(args)` dispatch: resolves the
    /// receiver's type name and invokes `Type::method` with `this` bound.
    fn call_method_value(
        &mut self,
        object_value: &Value,
        method_name: &str,
        args: Vec<Value>,
    ) -> Result<Value, InterpreterError> {
        if let Some(result) = self.try_handle_call(object_value, method_name, args.clone())? {
            return Ok(result);
        }
        let receiver_type = match object_value.deref() {
            Value::Struct { type_name, .. }
            | Value::Enum {
                enum_name: type_name,
                ..
            } => Some(type_name),
            _ => None,
        };
        if let Some(receiver_type) = receiver_type
            && let Some(function) = self.pick_method(&receiver_type, method_name, &args)
        {
            return match self.invoke_function(function, Some(object_value.clone()), args)? {
                ControlFlow::Normal(value) | ControlFlow::Return(value) => Ok(value),
                ControlFlow::Throw(value) => Err(InterpreterError::new(format!(
                    "uncaught exception: {value}"
                ))),
                ControlFlow::Break | ControlFlow::Continue => {
                    Err(InterpreterError::new("loop control escaped method"))
                }
            };
        }
        let mut ufcs_args = Vec::with_capacity(args.len() + 1);
        ufcs_args.push(object_value.clone());
        ufcs_args.extend(args.iter().cloned());
        if let Some(function) = self.pick_function(method_name, &ufcs_args) {
            return match self.invoke_function(function, None, ufcs_args)? {
                ControlFlow::Normal(value) | ControlFlow::Return(value) => Ok(value),
                ControlFlow::Throw(value) => Err(InterpreterError::new(format!(
                    "uncaught exception: {value}"
                ))),
                ControlFlow::Break | ControlFlow::Continue => {
                    Err(InterpreterError::new("loop control escaped function"))
                }
            };
        }
        // Smart-pointer forwarding: `mutRef<T>`/`ref<T>`/`unique<T>`/
        // `pointer<T>` delegate methods they do not implement to `*ptr`,
        // matching the `operator->` lowering on native backends.
        if let Value::Struct { type_name, fields, .. } = &object_value.deref() {
            let base = base_type_name(type_name);
            if matches!(base, "mutRef" | "ref" | "unique" | "pointer")
                && let Some(ptr) = fields.borrow().get("ptr")
            {
                let pointee = ptr.deref().deref();
                if !matches!(pointee, Value::Undefined) {
                    return self.call_method_value(&pointee, method_name, args);
                }
            }
        }
        self.call_handle_value(object_value, method_name, args)
    }

    fn call_handle_value(
        &mut self,
        object_value: &Value,
        handle_name: &str,
        args: Vec<Value>,
    ) -> Result<Value, InterpreterError> {
        if let Some(result) = self.try_handle_call(object_value, handle_name, args)? {
            return Ok(result);
        }
        let deref = object_value.deref();
        let type_name = match &deref {
            Value::Struct { type_name, .. }
            | Value::Enum {
                enum_name: type_name,
                ..
            } => type_name.clone(),
            _ => {
                return Err(InterpreterError::new(format!(
                    "type '{}' has no method or handle '{handle_name}'",
                    Self::value_kind_name(&deref)
                )));
            }
        };
        Err(InterpreterError::new(format!(
            "type '{type_name}' does not implement '{handle_name}'"
        )))
    }

    /// Evaluates `expr` for storage into a shared container (enum payload,
    /// struct field, array element). A share-wrapper *lvalue* is copied
    /// with counted-share semantics — otherwise the container and the
    /// source local would alias one `fields` map and the local's scope-exit
    /// `drop` would null the stored copy's `ptr`/`counter`. Rvalues move.
    fn store_container_value(
        &mut self,
        expr: &Expr,
        frame: EnvFrame,
    ) -> Result<Value, InterpreterError> {
        let value = self.eval_expr(expr, frame.clone())?;
        if Self::is_lvalue_expr(expr) && Self::is_composite_value(&value) {
            return self.share_copy_deep(value, &frame);
        }
        Ok(value)
    }

    /// Expressions that denote an existing lvalue: copying them into a
    /// `share`-typed slot runs the share directive; rvalues move instead.
    fn is_lvalue_expr(expr: &Expr) -> bool {
        match expr {
            Expr::Identifier(_)
            | Expr::PropertyAccess { .. }
            | Expr::IndexAccess { .. }
            | Expr::This => true,
            Expr::UnaryOp { operator, .. } => operator == "*",
            // `c ? a : b` may yield either branch's storage: treat it as
            // an lvalue when either branch is one so the copy decision is
            // conservative (a copied rvalue only costs an `owners` bump).
            Expr::IfExpr {
                then_branch,
                else_branch,
                ..
            } => Self::is_lvalue_expr(then_branch) || Self::is_lvalue_expr(else_branch),
            _ => false,
        }
    }

    /// `del` on a reference drops the pointee's `drop` handle (when the
    /// type declares one) and clears the pointee slot; `del` on a value
    /// type runs its `drop` handle directly.
    fn del_value(&mut self, value: &Value) -> Result<(), InterpreterError> {
        match value {
            Value::Ref { target, .. } => {
                if let Ok(pointee) = target.read() {
                    self.drop_single_value(pointee)?;
                }
                target
                    .write(Value::Undefined)
                    .map_err(InterpreterError::new)?;
                Ok(())
            }
            _ => self.drop_single_value(value.clone()),
        }
    }

    /// Runs the `drop` handle of a single value when its type declares one.
    /// Only by-value struct/enum storage drops here: a `Ref` field/variable
    /// is a non-owning pointer, so overwriting it must not free the pointee
    /// (`del`/wrapper `drop` handles own that path explicitly).
    fn drop_single_value(&mut self, value: Value) -> Result<(), InterpreterError> {
        self.drop_value_deep(&value)
    }

    /// Runs the `share` directive for a struct/blueprint copy: the new
    /// value gets fresh field storage, the target counter's `share()`
    /// handle bumps `owners`, and the optional then-block executes with
    /// `this` = copy / `other` = source — the interpreter equivalent of the
    /// C99 `__fl_share_copy_*` helper.
    fn share_copy_value(
        &mut self,
        value: Value,
        frame: &EnvFrame,
    ) -> Result<Value, InterpreterError> {
        let Value::Struct {
            type_name,
            fields: source_fields,
        } = value.deref()
        else {
            return Ok(value);
        };
        let Some(directive) = self.tables.share_directive(&type_name) else {
            return Ok(value);
        };
        // Fresh field map: pointer fields stay shared `Ref`s (same pointee),
        // everything else is a shallow value copy.
        let new_fields = source_fields.borrow().clone();
        // Bump the counter's `owners` through its `share` handle.
        if let Some(counter) = new_fields.get(&directive.target_field).cloned()
            && let Value::Struct { .. } | Value::Ref { .. } = counter.deref()
        {
            let _ = self.try_handle_call(&counter, "share", Vec::new())?;
        }
        let new_value = Value::Struct {
            type_name,
            fields: Rc::new(RefCell::new(new_fields)),
        };
        // Evaluate the directive condition and then-block with `this` bound
        // to the copy and `other` to the source (writes through `other`
        // reach the original wrapper, e.g. unique's steal).
        let directive_frame = Frame::child(&self.root);
        Frame::define(&directive_frame, "this", new_value.clone());
        Frame::define(&directive_frame, "other", value);
        let _ = frame;
        let proceed = match &directive.condition {
            Some(condition) => self.eval_expr(condition, directive_frame.clone())?.truthy(),
            None => true,
        };
        if proceed && let Some(then_block) = &directive.then_block {
            for statement in then_block {
                self.eval_stmt(statement, directive_frame.clone())?;
            }
        }
        Ok(new_value)
    }

    /// Parameters typed `auto`/`unknown` or pointer/reference wrappers act
    /// as FFI buffer pass-throughs, so array storage is shared instead of
    /// copied at the call boundary. Typed arrays keep value semantics.
    fn param_shares_array_storage(ty: &BaseType) -> bool {
        match ty {
            BaseType::Auto | BaseType::Unknown => true,
            BaseType::RawPointer(_) | BaseType::Address(_) => true,
            BaseType::Blueprint { name, .. } | BaseType::Struct { name, .. } => matches!(
                base_type_name(name),
                "ref" | "mutRef" | "unique" | "pointer"
            ),
            _ => false,
        }
    }

    /// True when the closure has a captured environment frame that contains
    /// local bindings referenced by its body. Used to reject captured
    /// closures sent to another OS thread.
    fn closure_captures_locals(&self, function: &FunctionValue) -> bool {
        let Some(env) = &function.closure_env else {
            return false;
        };
        let mut names = std::collections::HashSet::new();
        let mut current = Some(env.clone());
        while let Some(frame) = current {
            if Rc::ptr_eq(&frame, &self.root) {
                break;
            }
            let borrowed = frame.borrow();
            for name in borrowed.values.keys() {
                names.insert(name.clone());
            }
            current = borrowed.parent.clone();
        }
        !names.is_empty()
            && function
                .body
                .iter()
                .any(|stmt| stmt.references_any_name(&names))
    }

    /// Evaluates `expr` and, when it denotes an existing lvalue, returns a
    /// deep copy in which every nested `share`-wrapper owns a fresh field
    /// map (bumping `owners`). Rvalues move instead: their nested wrappers
    /// are already uniquely owned by the temporary.
    fn eval_owned(&mut self, expr: &Expr, frame: EnvFrame) -> Result<Value, InterpreterError> {
        let value = self.eval_expr(expr, frame.clone())?;
        if Self::is_lvalue_expr(expr) && Self::is_composite_value(&value) {
            return self.share_copy_deep(value, &frame);
        }
        Ok(value)
    }

    fn is_composite_value(value: &Value) -> bool {
        matches!(
            value,
            Value::Struct { .. } | Value::Enum { .. } | Value::Array(_)
        )
    }

    /// Evaluates call arguments. `owned` selects by-value semantics for
    /// user-code callees (lvalue arguments are deep-copied so the
    /// callee's scope-exit drops cannot corrupt the caller's storage);
    /// native intrinsics receive raw values since they never drop
    /// parameters. Spread elements of an lvalue array are copied too.
    fn eval_call_args(
        &mut self,
        args: &[Expr],
        frame: EnvFrame,
        owned: bool,
    ) -> Result<Vec<Value>, InterpreterError> {
        let mut values = Vec::new();
        for arg in args {
            if let Expr::Spread { operand, .. } = arg {
                let copy_elements = owned && Self::is_lvalue_expr(operand);
                match self.eval_expr(operand, frame.clone())?.deref() {
                    Value::Array(items) => {
                        let elements: Vec<Value> = items.borrow().clone();
                        for item in elements {
                            values.push(if copy_elements {
                                self.share_copy_deep(item, &frame)?
                            } else {
                                item
                            });
                        }
                    }
                    Value::Str(items) => {
                        values.extend(items.chars().map(Value::Char));
                    }
                    other => values.push(other),
                }
            } else if owned {
                let value = self.eval_expr(arg, frame.clone())?;
                // Arrays are copied per parameter type in `invoke_function`
                // so FFI buffer (`auto`/pointer) parameters can alias the
                // caller's storage while typed array parameters copy.
                if Self::is_lvalue_expr(arg)
                    && Self::is_composite_value(&value)
                    && !matches!(value, Value::Array(_))
                {
                    values.push(self.share_copy_deep(value, &frame)?);
                } else {
                    values.push(value);
                }
            } else {
                values.push(self.eval_expr(arg, frame.clone())?);
            }
        }
        Ok(values)
    }

    /// Recursive counterpart of `share_copy_value`: rebuilds struct/enum/
    /// array storage so every `share`-wrapper leaf gets its own field map
    /// and `owners` bump, while `Ref`s keep sharing their pointee.
    /// Composite `Value` clones share the inner `Rc<RefCell<...>>`
    /// storage, so without this a `drop` handle writing `this.ptr =
    /// undefined` on one alias would corrupt every other alias.
    fn share_copy_deep(
        &mut self,
        value: Value,
        frame: &EnvFrame,
    ) -> Result<Value, InterpreterError> {
        self.copy_depth += 1;
        if self.copy_depth > 200 {
            panic!("share_copy_deep recursion too deep");
        }
        let result = self.share_copy_deep_inner(value, frame);
        self.copy_depth -= 1;
        result
    }

    fn share_copy_deep_inner(
        &mut self,
        value: Value,
        frame: &EnvFrame,
    ) -> Result<Value, InterpreterError> {
        match value {
            Value::Struct { type_name, fields } => {
                if self.tables.share_directive(&type_name).is_some() {
                    return self.share_copy_value(Value::Struct { type_name, fields }, frame);
                }
                let mut new_fields = IndexMap::new();
                for (name, field) in fields.borrow().iter() {
                    new_fields.insert(name.clone(), self.share_copy_deep(field.clone(), frame)?);
                }
                Ok(Value::Struct {
                    type_name,
                    fields: Rc::new(RefCell::new(new_fields)),
                })
            }
            Value::Enum {
                enum_name,
                variant,
                payload,
            } => {
                let mut new_payload = Vec::with_capacity(payload.len());
                for item in payload {
                    new_payload.push(self.share_copy_deep(item, frame)?);
                }
                Ok(Value::Enum {
                    enum_name,
                    variant,
                    payload: new_payload,
                })
            }
            Value::Array(items) => {
                // Ordinary copies keep value semantics for arrays, including
                // scalar arrays. FFI/extern buffer sharing is handled at the
                // call boundary for `auto`/pointer parameters instead.
                let mut new_items = Vec::with_capacity(items.borrow().len());
                for item in items.borrow().iter() {
                    new_items.push(self.share_copy_deep(item.clone(), frame)?);
                }
                Ok(Value::Array(Rc::new(RefCell::new(new_items))))
            }
            other => Ok(other),
        }
    }

    /// Recursive counterpart of `drop_single_value`: runs a type's `drop`
    /// handle when declared, then releases every nested share-wrapper
    /// stored in struct fields, enum payloads, and array elements.
    /// `Ref`s are non-owning and are never followed.
    fn drop_value_deep(&mut self, value: &Value) -> Result<(), InterpreterError> {
        self.drop_depth += 1;
        if self.drop_depth > 60 {
            panic!("drop_value_deep recursion too deep: {value:?}");
        }
        let result = self.drop_value_deep_inner(value);
        self.drop_depth -= 1;
        result
    }

    fn drop_value_deep_inner(&mut self, value: &Value) -> Result<(), InterpreterError> {
        match value {
            Value::Struct { type_name, fields } => {
                if self.tables.method(type_name, "drop", 0).is_some() {
                    self.call_handle_value(value, "drop", Vec::new())?;
                }
                let nested: Vec<Value> = fields.borrow().values().cloned().collect();
                for item in nested {
                    self.drop_value_deep(&item)?;
                }
            }
            Value::Enum { payload, .. } => {
                for item in payload.clone() {
                    self.drop_value_deep(&item)?;
                }
            }
            Value::Array(items) => {
                let nested = items.borrow().clone();
                for item in nested {
                    self.drop_value_deep(&item)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Wraps a pointee (`new T(...)`, `&x`, or an already-materialized
    /// struct) into a `share`-directive wrapper value: `ptr` becomes a
    /// `Ref` to the pointee's heap slot and `counter` a fresh `shared`
    /// control block — the interpreter equivalent of `__fl_share_from_*`.
    fn wrap_share_value(
        &mut self,
        pointee: Value,
        value_expr: &Expr,
        type_node: &BaseType,
        frame: EnvFrame,
    ) -> Result<Value, InterpreterError> {
        let wrapper_name = base_type_name(&type_node.as_str()).to_string();
        let directive = self.tables.share_directive(&wrapper_name).ok_or_else(|| {
            InterpreterError::new(format!("type '{wrapper_name}' has no share directive"))
        })?;
        // Determine the pointee slot: `&x` already yields a `Ref`; `new T`
        // on a primitive type needs the constructor argument evaluated.
        let (ptr_ref, owns_ptr) = match &pointee {
            Value::Ref { .. } => (pointee.clone(), false),
            Value::Struct { type_name, .. }
                if base_type_name(type_name) != wrapper_name
                    && Self::is_primitive_type_name(type_name) =>
            {
                // `new int32(11)`: the "struct" is a placeholder; rebuild the
                // pointee from the constructor argument.
                let inner = self.eval_new_pointee(value_expr, frame.clone())?;
                let slot = Rc::new(RefCell::new(inner));
                (
                    Value::Ref {
                        target: RefTarget::Slot(slot),
                        mutable: true,
                    },
                    true,
                )
            }
            _ => {
                let slot = Rc::new(RefCell::new(pointee.clone()));
                (
                    Value::Ref {
                        target: RefTarget::Slot(slot),
                        mutable: true,
                    },
                    true,
                )
            }
        };
        // Fresh `shared` counter: owners = 1, owns_ptr per provenance.
        let mut counter_fields = IndexMap::new();
        counter_fields.insert("owners".to_string(), Value::Int(1));
        counter_fields.insert("owns_ptr".to_string(), Value::Bool(owns_ptr));
        let counter_slot = Rc::new(RefCell::new(Value::Struct {
            type_name: "shared".to_string(),
            fields: Rc::new(RefCell::new(counter_fields)),
        }));
        let counter_ref = Value::Ref {
            target: RefTarget::Slot(counter_slot),
            mutable: true,
        };
        // Materialize declared fields with defaults, then install ptr/counter.
        let mut fields = IndexMap::new();
        if let Some(field_defaults) = self.tables.blueprint_fields(&wrapper_name) {
            for (field_name, field_type, default) in field_defaults {
                let field_value = match &default {
                    Some(expr) => self.eval_expr(expr, frame.clone())?,
                    None => self.eval_default(&field_type, frame.clone())?,
                };
                fields.insert(field_name, field_value);
            }
        }
        fields.insert("ptr".to_string(), ptr_ref);
        fields.insert(directive.target_field.clone(), counter_ref);
        Ok(Value::Struct {
            type_name: type_node.as_str(),
            fields: Rc::new(RefCell::new(fields)),
        })
    }

    /// Kind-aware equality for `type<T>` values produced by `typeof`.
    /// Exact match first; numeric types then compare by family because
    /// runtime `Value`s do not retain declared widths.
    fn type_value_eq(a: &BaseType, b: &BaseType) -> bool {
        if a == b {
            return true;
        }
        let family = |t: &BaseType| match t {
            BaseType::Int(_) => Some("int"),
            BaseType::UInt(_) => Some("uint"),
            BaseType::USize | BaseType::ISize => Some("int"),
            BaseType::Float(_) => Some("float"),
            _ => None,
        };
        match (family(a), family(b)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        }
    }

    fn is_primitive_type_name(name: &str) -> bool {
        matches!(
            base_type_name(name),
            "int8"
                | "int16"
                | "int32"
                | "int64"
                | "int"
                | "uint8"
                | "uint16"
                | "uint32"
                | "uint64"
                | "uint"
                | "usize"
                | "isize"
                | "float32"
                | "float64"
                | "float"
                | "bool"
                | "char"
                | "uchar"
                | "str"
                | "void"
        )
    }

    /// Evaluates the pointee of `new T(args)` when `T` is a primitive type
    /// (struct types are already materialized by `construct_struct`).
    fn eval_new_pointee(
        &mut self,
        value_expr: &Expr,
        frame: EnvFrame,
    ) -> Result<Value, InterpreterError> {
        if let Expr::New { target, .. } | Expr::Instantiate { target, .. } = value_expr
            && let Expr::Call { args, .. } = &**target
            && let Some(first) = args.first()
        {
            return self.eval_expr(first, frame);
        }
        Ok(Value::Undefined)
    }

    /// Materializes the default value of `type_node`: primitives get their
    /// zero value, structs/blueprints get field defaults, enums their first
    /// variant, pointers `undefined`.
    fn eval_default(
        &mut self,
        type_node: &BaseType,
        frame: EnvFrame,
    ) -> Result<Value, InterpreterError> {
        // Array type receivers have no backing storage. Resolve only a
        // concrete `impl elem[]` default (for example `char[] -> ['\0']`).
        // The generic `array<T>::default()` inspects `this.len` and must not
        // run with a `Value::Type` receiver; other arrays default to empty.
        let default_method = match type_node {
            BaseType::Array { base_type, .. } => {
                let key = format!("array<{}>::default", base_type.as_str());
                self.tables
                    .methods
                    .get(&key)
                    .and_then(|candidates| Self::pick_overload(candidates.iter().cloned(), &[]))
            }
            _ => self.pick_method(&type_node.as_str(), "default", &[]),
        };
        if let Some(function) = default_method {
            let receiver = Some(Value::Type(type_node.clone()));
            return match self.invoke_function(function, receiver, Vec::new())? {
                ControlFlow::Normal(value) | ControlFlow::Return(value) => Ok(value),
                ControlFlow::Throw(value) => Err(InterpreterError::new(format!(
                    "uncaught exception while constructing a default value: {value}"
                ))),
                ControlFlow::Break | ControlFlow::Continue => Err(InterpreterError::new(
                    "loop control escaped a default-value handle",
                )),
            };
        }
        match type_node {
            BaseType::Int(_) | BaseType::UInt(_) | BaseType::USize | BaseType::ISize => {
                Ok(Value::Int(0))
            }
            BaseType::Float(_) => Ok(Value::Float(0.0)),
            BaseType::Bool => Ok(Value::Bool(false)),
            BaseType::Char | BaseType::UChar => Ok(Value::Char('\0')),
            BaseType::Str | BaseType::UStr => Ok(Value::Str(String::new())),
            BaseType::Void => Ok(Value::Void),
            BaseType::RawPointer(_) | BaseType::Address(_) => Ok(Value::Undefined),
            BaseType::Array { .. } => Ok(Value::Array(Rc::new(RefCell::new(Vec::new())))),
            BaseType::Struct { .. } => self.construct_struct(&type_node.as_str(), &[], frame),
            BaseType::Enum { name, variants, .. } => {
                let decl = self.tables.enums.get(name).cloned();
                let variant = decl
                    .and_then(|d| {
                        if let Decl::EnumDecl { variants, .. } = d {
                            variants.into_iter().next()
                        } else {
                            None
                        }
                    })
                    .or_else(|| variants.first().cloned());
                match variant {
                    Some(v) => Ok(Value::Enum {
                        enum_name: type_node.as_str(),
                        variant: v.name.clone(),
                        payload: Vec::new(),
                    }),
                    None => Ok(Value::Undefined),
                }
            }
            BaseType::Blueprint { name, .. } => {
                // `struct` types also surface as `BaseType::Blueprint`
                // annotations — route them to struct construction.
                let base = base_type_name(name);
                if self.tables.structs.contains_key(base) {
                    return self.construct_struct(&type_node.as_str(), &[], frame);
                }
                // Blueprint defaults: materialize declared fields.
                let mut fields = IndexMap::new();
                if let Some(field_defaults) = self.tables.blueprint_fields(name) {
                    for (field_name, field_type, default) in field_defaults {
                        let field_value = match &default {
                            Some(expr) => self.eval_expr(expr, frame.clone())?,
                            None => self.eval_default(&field_type, frame.clone())?,
                        };
                        fields.insert(field_name, field_value);
                    }
                }
                Ok(Value::Struct {
                    type_name: type_node.as_str(),
                    fields: Rc::new(RefCell::new(fields)),
                })
            }
            _ => Ok(Value::Undefined),
        }
    }

    fn binary(
        &mut self,
        operator: &str,
        left: Value,
        right: Value,
    ) -> Result<Value, InterpreterError> {
        // A declared operator handle takes precedence over built-in pointer
        // arithmetic and primitive operators.
        if let Some(result) = self.try_handle_binary(operator, &left, &right)? {
            return Ok(result);
        }
        if let Value::Ref {
            target: RefTarget::ArrayElem { array, index },
            mutable,
        } = &left
            && (operator == "+" || operator == "-")
            && let Some(offset) = Self::value_to_isize(&right)
        {
            let delta = if operator == "+" { offset } else { -offset };
            let next = index
                .checked_add_signed(delta)
                .ok_or_else(|| InterpreterError::new("pointer arithmetic overflow"))?;
            return Ok(Value::Ref {
                target: RefTarget::ArrayElem {
                    array: array.clone(),
                    index: next,
                },
                mutable: *mutable,
            });
        }
        if let Value::Ref {
            target: RefTarget::ArrayElem { array, index },
            mutable,
        } = &right
            && operator == "+"
            && let Some(offset) = Self::value_to_isize(&left)
        {
            let next = index
                .checked_add_signed(offset)
                .ok_or_else(|| InterpreterError::new("pointer arithmetic overflow"))?;
            return Ok(Value::Ref {
                target: RefTarget::ArrayElem {
                    array: array.clone(),
                    index: next,
                },
                mutable: *mutable,
            });
        }
        // References without an overloaded equality handle compare by
        // storage identity, which supports pointer arithmetic and share
        // directives without pre-empting user-defined operators.
        if matches!(operator, "==" | "!=")
            && let (Value::Ref { target: a, .. }, Value::Ref { target: b, .. }) = (&left, &right)
        {
            let eq = Self::ref_target_eq(a, b);
            return Ok(Value::Bool(if operator == "==" { eq } else { !eq }));
        }
        // The left operand has already short-circuited above; this fallback
        // accepts primitive booleans only when no operator handle exists.
        if matches!(operator, "&&" | "and" | "||" | "or") {
            let l = Self::nullable_bool(&left);
            let r = Self::nullable_bool(&right);
            return match (l, r, operator) {
                (Some(a), Some(b), "&&" | "and") => Ok(Value::Bool(a && b)),
                (Some(a), Some(b), _) => Ok(Value::Bool(a || b)),
                _ => Err(InterpreterError::new(format!(
                    "operator '{operator}' requires bool operands or a type implementing the corresponding handle (got {} and {})",
                    Self::value_kind_name(&left.deref()),
                    Self::value_kind_name(&right.deref()),
                ))),
            };
        }
        let (left, right) = (left.deref(), right.deref());
        match operator {
            "+" => match (&left, &right) {
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a + b)),
                (Value::UInt(a), Value::UInt(b)) => Ok(Value::UInt(a + b)),
                (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
                (Value::Int(a), Value::Float(b)) => Ok(Value::Float(*a as f64 + b)),
                (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a + *b as f64)),
                (Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{a}{b}"))),
                (Value::Str(a), Value::Char(b)) => Ok(Value::Str(format!("{a}{b}"))),
                (Value::Char(a), Value::Str(b)) => Ok(Value::Str(format!("{a}{b}"))),
                // `"label: " + 42` — string concatenation stringifies the
                // scalar operand, matching the C++ `std::string` lowering.
                (Value::Str(a), other) if Self::is_scalar_kind(other) => {
                    Ok(Value::Str(format!("{a}{}", other.as_string())))
                }
                (other, Value::Str(b)) if Self::is_scalar_kind(other) => {
                    Ok(Value::Str(format!("{}{b}", other.as_string())))
                }
                // char/int/uint/float mixes (e.g. `c++` -> `c += 1`)
                // promote through the shared numeric path.
                (l, r) if Self::is_numeric_kind(l) && Self::is_numeric_kind(r) => {
                    self.numeric("+", l.clone(), r.clone())
                }
                _ => Err(InterpreterError::new(
                    "operator '+' requires matching numeric or string operands, or a type implementing 'handle fn add()'",
                )),
            },
            "-" | "*" | "/" | "%" | "<<" | ">>" | "&" | "|" | "^" => {
                self.numeric(operator, left, right)
            }
            "==" | "!=" => {
                // `typeof(x) == T` — type descriptor equality. Numeric
                // widths are approximated (the interpreter does not track
                // declared widths), so all ints/uints/floats compare by
                // kind; named types compare exactly.
                if let (Value::Type(a), Value::Type(b)) = (&left, &right) {
                    let eq = Self::type_value_eq(a, b);
                    return Ok(Value::Bool(if operator == "==" { eq } else { !eq }));
                }
                let left_value = left.deref();
                let right_value = right.deref();
                if matches!(
                    (&left_value, &right_value),
                    (Value::Enum { .. }, Value::Enum { .. })
                ) {
                    let eq = left_value == right_value;
                    return Ok(Value::Bool(if operator == "==" { eq } else { !eq }));
                }
                // Structs/enums without `partial_equal`/`not_equal`
                // handles have no defined equality — error rather than
                // silently comparing identity.
                if matches!(
                    left_value,
                    Value::Struct { .. } | Value::Ref { .. } | Value::Function(_)
                ) || matches!(
                    right_value,
                    Value::Struct { .. } | Value::Ref { .. } | Value::Function(_)
                ) {
                    return Err(InterpreterError::new(format!(
                        "operator '{operator}' on non-primitive operands requires a type implementing the corresponding handle (left: {left:?}, right: {right:?})"
                    )));
                }
                let eq = if Self::is_numeric_kind(&left_value)
                    && Self::is_numeric_kind(&right_value)
                {
                    let as_f64 = |value: &Value| match value {
                        Value::Int(value) => *value as f64,
                        Value::UInt(value) => *value as f64,
                        Value::Float(value) => *value,
                        Value::Char(value) => *value as u32 as f64,
                        _ => unreachable!(),
                    };
                    as_f64(&left_value) == as_f64(&right_value)
                } else {
                    match (&left_value, &right_value) {
                        (Value::Bool(_), Value::Bool(_))
                        | (Value::Char(_), Value::Char(_))
                        | (Value::Str(_), Value::Str(_))
                        | (Value::Undefined, Value::Undefined) => left_value == right_value,
                        _ => {
                            return Err(InterpreterError::new(format!(
                                "operator '{operator}' requires matching primitive operands or a type implementing the corresponding handle (got {} and {})",
                                Self::value_kind_name(&left),
                                Self::value_kind_name(&right),
                            )));
                        }
                    }
                };
                Ok(Value::Bool(if operator == "==" { eq } else { !eq }))
            }
            "<" | "<=" | ">" | ">=" => self.compare(operator, left, right),
            _ => Err(InterpreterError::new(format!(
                "unsupported binary operator '{operator}'"
            ))),
        }
    }

    fn numeric(
        &self,
        operator: &str,
        left: Value,
        right: Value,
    ) -> Result<Value, InterpreterError> {
        let (lk, rk) = (Self::value_kind_name(&left), Self::value_kind_name(&right));
        let has_float = matches!(&left, Value::Float(_)) || matches!(&right, Value::Float(_));
        if has_float && matches!(operator, "&" | "|" | "^" | "<<" | ">>") {
            return Err(InterpreterError::new(format!(
                "bitwise operator '{operator}' requires integer operands (got {lk} and {rk})"
            )));
        }
        let char_mixed = matches!(&left, Value::Char(_)) != matches!(&right, Value::Char(_));
        let to_f = |v: &Value| -> Option<f64> {
            match v {
                Value::Int(n) => Some(*n as f64),
                Value::UInt(n) => Some(*n as f64),
                Value::Float(n) => Some(*n),
                Value::Char(c) => Some(*c as u32 as f64),
                _ => None,
            }
        };
        let to_i = |v: &Value| -> Option<i128> {
            match v {
                Value::Int(n) => Some(*n),
                Value::UInt(n) => i128::try_from(*n).ok(),
                Value::Char(c) => Some(*c as u32 as i128),
                _ => None,
            }
        };
        let float_values = (to_f(&left), to_f(&right));
        let integer_values = (to_i(&left), to_i(&right));
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(match operator {
                "+" => a + b,
                "-" => a - b,
                "*" => a * b,
                "/" => a / b,
                "%" => a % b,
                "<<" => a << b,
                ">>" => a >> b,
                "&" => a & b,
                "|" => a | b,
                "^" => a ^ b,
                _ => unreachable!(),
            })),
            (Value::UInt(a), Value::UInt(b)) => Ok(Value::UInt(match operator {
                "+" => a + b,
                "-" => a - b,
                "*" => a * b,
                "/" => a / b,
                "%" => a % b,
                "<<" => a << b,
                ">>" => a >> b,
                "&" => a & b,
                "|" => a | b,
                "^" => a ^ b,
                _ => unreachable!(),
            })),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(match operator {
                "+" => a + b,
                "-" => a - b,
                "*" => a * b,
                "/" => a / b,
                "%" => a % b,
                _ => unreachable!(),
            })),
            // Mixed numeric kinds promote like the C call boundary:
            // any float -> f64 domain; otherwise i128 (chars contribute
            // their code point). A `char` mixed with a non-char numeric
            // yields `char` again so `c++` keeps `c` a character (the
            // std char-range loops depend on this); char OP char and
            // int/uint mixes yield `int`.
            _ => {
                if has_float {
                    let (Some(a), Some(b)) = float_values else {
                        return Err(InterpreterError::new(format!(
                            "numeric operator requires matching numeric values (op={operator} left={lk} right={rk})",
                        )));
                    };
                    return Ok(Value::Float(match operator {
                        "+" => a + b,
                        "-" => a - b,
                        "*" => a * b,
                        "/" => a / b,
                        "%" => a % b,
                        _ => unreachable!(),
                    }));
                }
                let (Some(a), Some(b)) = integer_values else {
                    return Err(InterpreterError::new(format!(
                        "numeric operator requires matching numeric values (op={operator} left={lk} right={rk})",
                    )));
                };
                let result = match operator {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    "%" => a % b,
                    "<<" => a << b,
                    ">>" => a >> b,
                    "&" => a & b,
                    "|" => a | b,
                    "^" => a ^ b,
                    _ => unreachable!(),
                };
                if char_mixed && let Some(c) = u32::try_from(result).ok().and_then(char::from_u32) {
                    return Ok(Value::Char(c));
                }
                Ok(Value::Int(result))
            }
        }
    }

    fn compare(
        &self,
        operator: &str,
        left: Value,
        right: Value,
    ) -> Result<Value, InterpreterError> {
        let result = match (&left, &right) {
            (Value::Int(a), Value::Int(b)) => match operator {
                "<" => a < b,
                "<=" => a <= b,
                ">" => a > b,
                ">=" => a >= b,
                _ => false,
            },
            (Value::UInt(a), Value::UInt(b)) => match operator {
                "<" => a < b,
                "<=" => a <= b,
                ">" => a > b,
                ">=" => a >= b,
                _ => false,
            },
            (Value::Float(a), Value::Float(b)) => match operator {
                "<" => a < b,
                "<=" => a <= b,
                ">" => a > b,
                ">=" => a >= b,
                _ => false,
            },
            (Value::Char(a), Value::Char(b)) => match operator {
                "<" => a < b,
                "<=" => a <= b,
                ">" => a > b,
                ">=" => a >= b,
                _ => false,
            },
            // Mixed numeric kinds (char <-> int, int <-> uint, anything
            // <-> float) promote to a common domain before comparing.
            _ if Self::is_numeric_kind(&left) && Self::is_numeric_kind(&right) => {
                let ord = if matches!(left, Value::Float(_)) || matches!(right, Value::Float(_)) {
                    let to_f = |v: &Value| match v {
                        Value::Int(n) => *n as f64,
                        Value::UInt(n) => *n as f64,
                        Value::Float(n) => *n,
                        Value::Char(c) => *c as u32 as f64,
                        _ => unreachable!(),
                    };
                    to_f(&left).partial_cmp(&to_f(&right))
                } else {
                    let to_i = |v: &Value| match v {
                        Value::Int(n) => *n,
                        Value::UInt(n) => *n as i128,
                        Value::Char(c) => *c as u32 as i128,
                        _ => unreachable!(),
                    };
                    Some(to_i(&left).cmp(&to_i(&right)))
                };
                let result = matches!(
                    (operator, ord),
                    ("<", Some(std::cmp::Ordering::Less))
                        | (
                            "<=",
                            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
                        )
                        | (">", Some(std::cmp::Ordering::Greater))
                        | (
                            ">=",
                            Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
                        )
                );
                return Ok(Value::Bool(result));
            }
            _ => {
                return Err(InterpreterError::new(format!(
                    "comparison '{operator}' requires compatible operands (got {}: {left:?} and {}: {right:?})",
                    Self::value_kind_name(&left),
                    Self::value_kind_name(&right),
                )));
            }
        };
        Ok(Value::Bool(result))
    }

    /// Pointer equality for `Ref` operands: two references are equal when
    /// they name the same storage (slot, array element, or struct field).
    fn ref_target_eq(a: &RefTarget, b: &RefTarget) -> bool {
        match (a, b) {
            (RefTarget::Slot(x), RefTarget::Slot(y)) => Rc::ptr_eq(x, y),
            (
                RefTarget::ArrayElem { array: x, index: i },
                RefTarget::ArrayElem { array: y, index: j },
            ) => Rc::ptr_eq(x, y) && i == j,
            (
                RefTarget::StructField {
                    fields: x,
                    field: f,
                },
                RefTarget::StructField {
                    fields: y,
                    field: g,
                },
            ) => Rc::ptr_eq(x, y) && f == g,
            _ => false,
        }
    }

    fn value_to_usize(value: &Value) -> Option<usize> {
        match value.deref() {
            Value::Int(n) => usize::try_from(n).ok(),
            Value::UInt(n) => usize::try_from(n).ok(),
            _ => None,
        }
    }

    /// True when `expr` has the Rust-style Unicode string type `ustr`.
    fn expr_is_ustr_type(expr: &Expr, frame: &EnvFrame) -> bool {
        match expr {
            Expr::LiteralUString(_) => true,
            Expr::Cast { target_type, .. } => matches!(target_type, BaseType::UStr),
            Expr::Identifier(name) => matches!(Frame::get_type(frame, name), Some(BaseType::UStr)),
            Expr::HandleCall { object, .. } => Self::expr_is_ustr_type(object, frame),
            _ => false,
        }
    }

    fn value_to_isize(value: &Value) -> Option<isize> {
        match value.deref() {
            Value::Int(n) => isize::try_from(n).ok(),
            Value::UInt(n) => isize::try_from(n).ok(),
            _ => None,
        }
    }

    fn try_lvalue_target(&mut self, expr: &Expr, frame: EnvFrame) -> Option<RefTarget> {
        match expr {
            Expr::Identifier(name) => Frame::get_slot(&frame, name).map(RefTarget::Slot),
            Expr::IndexAccess { object, indices } => {
                let idx_expr = indices.first()?;
                let idx_val = self.eval_expr(idx_expr, frame.clone()).ok()?;
                let idx = Self::value_to_usize(&idx_val)?;
                let obj_val = self.eval_expr(object, frame).ok()?;
                let Value::Array(array) = obj_val.deref() else {
                    return None;
                };
                Some(RefTarget::ArrayElem { array, index: idx })
            }
            Expr::PropertyAccess { object, property } => {
                let obj_val = self.eval_expr(object, frame).ok()?;
                let Value::Struct { fields, .. } = obj_val.deref() else {
                    return None;
                };
                Some(RefTarget::StructField {
                    fields,
                    field: property.clone(),
                })
            }
            _ => None,
        }
    }

    fn eval_address_of(&mut self, expr: &Expr, frame: EnvFrame) -> Result<Value, InterpreterError> {
        match expr {
            Expr::Identifier(name) => {
                if let Some(slot) = Frame::get_slot(&frame, name) {
                    return Ok(Value::Ref {
                        target: RefTarget::Slot(slot),
                        mutable: true,
                    });
                }
                // `&func_name` — function values materialize into a fresh
                // heap slot so `mutRef<fn...>`/`ref<fn...>` can wrap them.
                if let Some(function) = self
                    .tables
                    .function(name, 0)
                    .or_else(|| self.tables.functions.get(name)?.first().cloned())
                {
                    return Ok(Value::Ref {
                        target: RefTarget::Slot(Rc::new(RefCell::new(Value::Function(function)))),
                        mutable: true,
                    });
                }
                Err(InterpreterError::new(format!(
                    "cannot take address of undefined '{name}'"
                )))
            }
            Expr::IndexAccess { object, indices } => {
                let idx_expr = indices
                    .first()
                    .ok_or_else(|| InterpreterError::new("address-of index requires an index"))?;
                let idx_val = self.eval_expr(idx_expr, frame.clone())?;
                let idx = Self::value_to_usize(&idx_val)
                    .ok_or_else(|| InterpreterError::new("array index must be an integer"))?;
                let obj_val = self.eval_expr(object, frame)?;
                let is_mutable = !matches!(obj_val, Value::Ref { mutable: false, .. });
                let Value::Array(array) = obj_val.deref() else {
                    return Err(InterpreterError::new(
                        "address-of index requires an array value",
                    ));
                };
                Ok(Value::Ref {
                    target: RefTarget::ArrayElem { array, index: idx },
                    mutable: is_mutable,
                })
            }
            Expr::PropertyAccess { object, property } => {
                let (obj_val, is_mutable) = match &**object {
                    Expr::UnaryOp { operator, operand } if operator == "*" => {
                        let pointer = self.eval_expr(operand, frame.clone())?;
                        match pointer {
                            Value::Ref { target, mutable } => {
                                (target.read().map_err(InterpreterError::new)?, mutable)
                            }
                            _ => (self.eval_expr(object, frame.clone())?, true),
                        }
                    }
                    _ => {
                        let value = self.eval_expr(object, frame.clone())?;
                        let mutable = !matches!(value, Value::Ref { mutable: false, .. });
                        (value, mutable)
                    }
                };
                let Value::Struct { fields, .. } = obj_val.deref() else {
                    return Err(InterpreterError::new(
                        "address-of field requires a struct value",
                    ));
                };
                Ok(Value::Ref {
                    target: RefTarget::StructField {
                        fields,
                        field: property.clone(),
                    },
                    mutable: is_mutable,
                })
            }
            Expr::UnaryOp { operator, operand } if operator == "*" => {
                self.eval_expr(operand, frame)
            }
            _ => Err(InterpreterError::new(format!(
                "cannot take address of non-lvalue expression: {}",
                expr.as_str()
            ))),
        }
    }
}
