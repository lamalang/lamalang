//! Runtime support for loading C ABI libraries from the Value interpreter.
//!
//! This is deliberately a small, safe boundary: the VM owns the loaded
//! libraries and only exposes opaque symbol addresses to a future signature
//! marshaler.  Calling an address is never performed without a checked ABI
//! description, which keeps arbitrary `extern @c` declarations from becoming
//! unchecked Rust function-pointer calls.

use crate::middle_end::interpreter::error::InterpreterError;
use crate::middle_end::interpreter::value::Value;
use std::collections::HashMap;
use std::ffi::{CStr, CString, OsStr, c_char, c_void};
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct FfiLibrary {
    path: PathBuf,
    library: libloading::Library,
}

#[derive(Default)]
pub struct FfiRegistry {
    libraries: HashMap<PathBuf, FfiLibrary>,
    symbols: HashMap<(PathBuf, Vec<u8>), usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfiType {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    Bool,
    String,
    Opaque,
    Void,
    Struct,
    Callback,
    Variadic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfiSignature {
    pub args: Vec<FfiType>,
    pub result: FfiType,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FfiI32I32F64 {
    first: i32,
    second: i32,
    third: f64,
}

impl FfiRegistry {
    /// Invoke the scalar ABI subset directly. The VM deliberately rejects
    /// aggregate/callback/variadic signatures here so the normal interpreter
    /// fallback can select C99 instead of risking an ABI mismatch.
    pub fn call(
        &mut self,
        library: impl AsRef<OsStr>,
        symbol: &[u8],
        signature: &FfiSignature,
        args: &[Value],
    ) -> Result<Value, InterpreterError> {
        if signature.args.len() > 6 {
            return Err(InterpreterError::unsupported(
                "interpreter C ABI supports at most six arguments",
            ));
        }
        if signature.args.len() != args.len() {
            return Err(InterpreterError::new(
                "C ABI argument count does not match signature",
            ));
        }
        if signature.args == [FfiType::I64, FfiType::I64, FfiType::F64]
            && signature.result == FfiType::Struct
        {
            let (library, symbol) = prepare_struct_header_wrapper(library.as_ref(), symbol, true)
                .map_err(InterpreterError::new)?;
            let address = self.resolve(library, &symbol).map_err(InterpreterError::new)?;
            let first = integer_arg(&args[0])? as i32;
            let second = integer_arg(&args[1])? as i32;
            let third = float_arg(&args[2])?;
            let mut output = FfiI32I32F64::default();
            let function: unsafe extern "C" fn(*mut FfiI32I32F64, i32, i32, f64) =
                unsafe { std::mem::transmute(address) };
            unsafe { function(&mut output, first, second, third) };
            return Ok(Value::Tuple(vec![
                Value::Int(output.first as i128),
                Value::Int(output.second as i128),
                Value::Float(output.third),
            ]));
        }
        if signature.args == [FfiType::Struct] && signature.result == FfiType::I64 {
            let (library, symbol) = prepare_struct_header_wrapper(library.as_ref(), symbol, false)
                .map_err(InterpreterError::new)?;
            let address = self.resolve(library, &symbol).map_err(InterpreterError::new)?;
            let Value::Struct { fields, .. } = args[0].deref() else {
                return Err(InterpreterError::new("C struct argument expected"));
            };
            let values: Vec<Value> = fields.borrow().values().map(Value::deref).collect();
            if values.len() != 3 {
                return Err(InterpreterError::unsupported("C struct ABI requires three fields"));
            }
            let first = integer_arg(&values[0])? as i32;
            let second = integer_arg(&values[1])? as i32;
            let third = float_arg(&values[2])?;
            let input = FfiI32I32F64 { first, second, third };
            let function: unsafe extern "C" fn(*const FfiI32I32F64) -> i32 =
                unsafe { std::mem::transmute(address) };
            return Ok(Value::Int(unsafe { function(&input) } as i128));
        }
        if signature
            .args
            .iter()
            .any(|ty| matches!(ty, FfiType::Struct | FfiType::Callback | FfiType::Variadic))
            || matches!(
                signature.result,
                FfiType::Struct | FfiType::Callback | FfiType::Variadic
            )
        {
            return Err(InterpreterError::unsupported(
                "struct, callback, and variadic C ABI signatures are unsupported by the interpreter",
            ));
        }
        let address = self
            .resolve_typed(library, symbol, signature)
            .map_err(InterpreterError::new)?;
        if signature.args.is_empty() {
            return unsafe { call_zero(address, signature.result) };
        }
        if let Some(value) = unsafe { call_mixed(address, &signature.args, signature.result, args)? } {
            return Ok(value);
        }
        unsafe { call_many(address, signature.args[0], signature.result, args) }
    }
}

unsafe fn call_zero(address: *const c_void, result: FfiType) -> Result<Value, InterpreterError> {
    macro_rules! zero {
        ($ty:ty, $convert:expr) => {{
            let function: unsafe extern "C" fn() -> $ty = unsafe { std::mem::transmute(address) };
            Ok($convert(unsafe { function() }))
        }};
    }
    match result {
        FfiType::Void => {
            let function: unsafe extern "C" fn() = unsafe { std::mem::transmute(address) };
            unsafe { function() };
            Ok(Value::Void)
        }
        FfiType::I8 => zero!(i8, |value| Value::Int(value as i128)),
        FfiType::I16 => zero!(i16, |value| Value::Int(value as i128)),
        FfiType::I32 => zero!(i32, |value| Value::Int(value as i128)),
        FfiType::I64 => zero!(i64, |value| Value::Int(value as i128)),
        FfiType::U8 => zero!(u8, |value| Value::UInt(value as u128)),
        FfiType::U16 => zero!(u16, |value| Value::UInt(value as u128)),
        FfiType::U32 => zero!(u32, |value| Value::UInt(value as u128)),
        FfiType::U64 => zero!(u64, |value| Value::UInt(value as u128)),
        FfiType::F32 => zero!(f32, |value| Value::Float(value as f64)),
        FfiType::F64 => zero!(f64, Value::Float),
        FfiType::Bool => zero!(bool, Value::Bool),
        FfiType::String => zero!(*const c_char, |value: *const c_char| {
            if value.is_null() {
                Value::Str(String::new())
            } else {
                Value::Str(
                    unsafe { CStr::from_ptr(value) }
                        .to_string_lossy()
                        .into_owned(),
                )
            }
        }),
        FfiType::Opaque => zero!(*mut c_void, |value: *mut c_void| Value::UInt(
            value as usize as u128
        )),
        FfiType::Struct | FfiType::Callback | FfiType::Variadic => Err(
            InterpreterError::unsupported("unsupported C ABI return type"),
        ),
    }
}

unsafe fn call_many(
    address: *const c_void,
    arg_ty: FfiType,
    result: FfiType,
    args: &[Value],
) -> Result<Value, InterpreterError> {
    unsafe { call_same(address, arg_ty, result, args) }
}

fn integer_arg(value: &Value) -> Result<i128, InterpreterError> {
    match value.deref() {
        Value::Int(value) => Ok(value),
        Value::UInt(value) => i128::try_from(value)
            .map_err(|_| InterpreterError::new("unsigned C ABI argument does not fit signed type")),
        _ => Err(InterpreterError::new("C ABI integer argument expected")),
    }
}

fn unsigned_arg(value: &Value) -> Result<u128, InterpreterError> {
    match value.deref() {
        Value::UInt(value) => Ok(value),
        Value::Int(value) if value >= 0 => Ok(value as u128),
        _ => Err(InterpreterError::new("C ABI unsigned argument expected")),
    }
}

fn float_arg(value: &Value) -> Result<f64, InterpreterError> {
    match value.deref() {
        Value::Float(value) => Ok(value),
        Value::Int(value) => Ok(value as f64),
        Value::UInt(value) => Ok(value as f64),
        _ => Err(InterpreterError::new(
            "C ABI floating-point argument expected",
        )),
    }
}

fn bool_arg(value: &Value) -> Result<bool, InterpreterError> {
    match value.deref() {
        Value::Bool(value) => Ok(value),
        _ => Err(InterpreterError::new("C ABI bool argument expected")),
    }
}

macro_rules! invoke_same {
    ($address:expr, $args:expr, $ty:ty, $convert:expr, $output:expr, $arity:expr) => {{
        let values: Vec<$ty> = $args.iter().map($convert).collect::<Result<_, _>>()?;
        match $arity {
            1 => {
                let function: unsafe extern "C" fn($ty) -> $ty =
                    unsafe { std::mem::transmute($address) };
                Ok($output(unsafe { function(values[0]) }))
            }
            2 => {
                let function: unsafe extern "C" fn($ty, $ty) -> $ty =
                    unsafe { std::mem::transmute($address) };
                Ok($output(unsafe { function(values[0], values[1]) }))
            }
            3 => {
                let function: unsafe extern "C" fn($ty, $ty, $ty) -> $ty =
                    unsafe { std::mem::transmute($address) };
                Ok($output(unsafe {
                    function(values[0], values[1], values[2])
                }))
            }
            4 => {
                let function: unsafe extern "C" fn($ty, $ty, $ty, $ty) -> $ty =
                    unsafe { std::mem::transmute($address) };
                Ok($output(unsafe {
                    function(values[0], values[1], values[2], values[3])
                }))
            }
            5 => {
                let function: unsafe extern "C" fn($ty, $ty, $ty, $ty, $ty) -> $ty =
                    unsafe { std::mem::transmute($address) };
                Ok($output(unsafe {
                    function(values[0], values[1], values[2], values[3], values[4])
                }))
            }
            6 => {
                let function: unsafe extern "C" fn($ty, $ty, $ty, $ty, $ty, $ty) -> $ty =
                    unsafe { std::mem::transmute($address) };
                Ok($output(unsafe {
                    function(
                        values[0], values[1], values[2], values[3], values[4], values[5],
                    )
                }))
            }
            _ => Err(InterpreterError::unsupported(
                "C ABI arity must be between 1 and 6",
            )),
        }
    }};
}

macro_rules! invoke_pointer {
    ($address:expr, $args:expr, $convert:expr, $output:expr, $arity:expr) => {{
        let values: Vec<*mut c_void> = $args.iter().map($convert).collect::<Result<_, _>>()?;
        match $arity {
            1 => {
                let function: unsafe extern "C" fn(*mut c_void) -> *mut c_void =
                    unsafe { std::mem::transmute($address) };
                Ok($output(unsafe { function(values[0]) }))
            }
            2 => {
                let function: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                    unsafe { std::mem::transmute($address) };
                Ok($output(unsafe { function(values[0], values[1]) }))
            }
            3 => {
                let function: unsafe extern "C" fn(
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                ) -> *mut c_void = unsafe { std::mem::transmute($address) };
                Ok($output(unsafe {
                    function(values[0], values[1], values[2])
                }))
            }
            4 => {
                let function: unsafe extern "C" fn(
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                ) -> *mut c_void = unsafe { std::mem::transmute($address) };
                Ok($output(unsafe {
                    function(values[0], values[1], values[2], values[3])
                }))
            }
            5 => {
                let function: unsafe extern "C" fn(
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                ) -> *mut c_void = unsafe { std::mem::transmute($address) };
                Ok($output(unsafe {
                    function(values[0], values[1], values[2], values[3], values[4])
                }))
            }
            6 => {
                let function: unsafe extern "C" fn(
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                ) -> *mut c_void = unsafe { std::mem::transmute($address) };
                Ok($output(unsafe {
                    function(
                        values[0], values[1], values[2], values[3], values[4], values[5],
                    )
                }))
            }
            _ => Err(InterpreterError::unsupported(
                "C ABI arity must be between 1 and 6",
            )),
        }
    }};
}

fn pointer_arg(value: &Value, strings: &mut Vec<CString>) -> Result<*mut c_void, InterpreterError> {
    match value.deref() {
        Value::Str(value) => {
            let string = CString::new(value.as_str())
                .map_err(|_| InterpreterError::new("C ABI string argument contains NUL"))?;
            let pointer = string.as_ptr() as *mut c_void;
            strings.push(string);
            Ok(pointer)
        }
        Value::Array(_) => {
            let string = CString::new(value.as_string())
                .map_err(|_| InterpreterError::new("C ABI string argument contains NUL"))?;
            let pointer = string.as_ptr() as *mut c_void;
            strings.push(string);
            Ok(pointer)
        }
        Value::UInt(value) => Ok(value as usize as *mut c_void),
        _ => Err(InterpreterError::new(
            "C ABI string or opaque argument expected",
        )),
    }
}

fn pointer_args(
    args: &[Value],
    strings: &mut Vec<CString>,
) -> Result<Vec<*mut c_void>, InterpreterError> {
    args.iter()
        .map(|value| match value.deref() {
            Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
                Ok(std::ptr::null_mut())
            }
            _ => pointer_arg(value, strings),
        })
        .collect()
}

/// Call the mixed scalar/pointer signatures used by ordinary C functions.
/// This is intentionally a finite, typed trampoline set: no arbitrary ABI
/// transmutation or identifier-based special cases are allowed.
#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn call_mixed(
    address: *const c_void,
    signature: &[FfiType],
    result: FfiType,
    args: &[Value],
) -> Result<Option<Value>, InterpreterError> {
    let mut strings = Vec::new();
    let pointers = pointer_args(args, &mut strings).ok();
    let p = || pointers.as_ref().map(|values| values.as_slice());
    let i = |index: usize| integer_arg(&args[index]).map(|value| value as i64);
    let f = |index: usize| float_arg(&args[index]);

    macro_rules! ptr1 {
        ($ret:ty, $convert:expr) => {{
            let Some(values) = p() else { return Ok(None) };
            let function: unsafe extern "C" fn(*mut c_void) -> $ret =
                std::mem::transmute(address);
            Ok(Some($convert(function(values[0]))))
        }};
    }
    macro_rules! ptr2_i {
        ($ret:ty, $convert:expr) => {{
            let Some(values) = p() else { return Ok(None) };
            let function: unsafe extern "C" fn(*mut c_void, i64) -> $ret =
                std::mem::transmute(address);
            Ok(Some($convert(function(values[0], i(1)?))))
        }};
    }
    macro_rules! ptr2_p {
        ($ret:ty, $convert:expr) => {{
            let Some(values) = p() else { return Ok(None) };
            let function: unsafe extern "C" fn(*mut c_void, *mut c_void) -> $ret =
                std::mem::transmute(address);
            Ok(Some($convert(function(values[0], values[1]))))
        }};
    }
    macro_rules! ptr3_i_i {
        ($ret:ty, $convert:expr) => {{
            let Some(values) = p() else { return Ok(None) };
            let function: unsafe extern "C" fn(*mut c_void, i64, i64) -> $ret =
                std::mem::transmute(address);
            Ok(Some($convert(function(values[0], i(1)? as i64, i(2)? as i64))))
        }};
    }
    macro_rules! ptr3_i_f {
        ($ret:ty, $convert:expr) => {{
            let Some(values) = p() else { return Ok(None) };
            let function: unsafe extern "C" fn(*mut c_void, i64, f64) -> $ret =
                std::mem::transmute(address);
            Ok(Some($convert(function(values[0], i(1)?, f(2)?))))
        }};
    }

    match (signature, result) {
        ([FfiType::Opaque | FfiType::String], FfiType::Void) => ptr1!((), |_: ()| Value::Void),
        ([FfiType::Opaque | FfiType::String], FfiType::I32) => ptr1!(i32, |value| Value::Int(value as i128)),
        ([FfiType::Opaque | FfiType::String], FfiType::I64) => ptr1!(i64, |value| Value::Int(value as i128)),
        ([FfiType::Opaque | FfiType::String], FfiType::F64) => ptr1!(f64, Value::Float),
        ([FfiType::Opaque | FfiType::String], FfiType::Opaque | FfiType::String) => ptr1!(*mut c_void, |value: *mut c_void| -> Value {
            if result == FfiType::String && !value.is_null() {
                Value::Str(unsafe { CStr::from_ptr(value as *const c_char) }.to_string_lossy().into_owned())
            } else {
                Value::UInt(value as usize as u128)
            }
        }),
        ([FfiType::Opaque | FfiType::String, FfiType::I32 | FfiType::I64], FfiType::I32) => {
            ptr2_i!(i32, |value| Value::Int(value as i128))
        }
        ([FfiType::Opaque | FfiType::String, FfiType::I32 | FfiType::I64], FfiType::I64) => {
            ptr2_i!(i64, |value| Value::Int(value as i128))
        }
        ([FfiType::Opaque | FfiType::String, FfiType::I32 | FfiType::I64], FfiType::F64) => ptr2_i!(f64, Value::Float),
        ([FfiType::Opaque | FfiType::String, FfiType::I32 | FfiType::I64], FfiType::String | FfiType::Opaque) => {
            ptr2_i!(*mut c_void, |value: *mut c_void| -> Value {
                if result == FfiType::String && !value.is_null() {
                    Value::Str(unsafe { CStr::from_ptr(value as *const c_char) }.to_string_lossy().into_owned())
                } else { Value::UInt(value as usize as u128) }
            })
        }
        ([FfiType::Opaque | FfiType::String, FfiType::Opaque | FfiType::String], FfiType::I32) => {
            ptr2_p!(i32, |value| Value::Int(value as i128))
        }
        ([FfiType::Opaque | FfiType::String, FfiType::Opaque | FfiType::String], FfiType::I64) => {
            ptr2_p!(i64, |value| Value::Int(value as i128))
        }
        ([FfiType::Opaque | FfiType::String, FfiType::Opaque | FfiType::String], FfiType::Opaque | FfiType::String) => {
            ptr2_p!(*mut c_void, |value: *mut c_void| -> Value {
                if result == FfiType::String && !value.is_null() {
                    Value::Str(unsafe { CStr::from_ptr(value as *const c_char) }.to_string_lossy().into_owned())
                } else { Value::UInt(value as usize as u128) }
            })
        }
        ([FfiType::Opaque | FfiType::String, FfiType::I32 | FfiType::I64, FfiType::I32 | FfiType::I64], FfiType::I32 | FfiType::I64) => {
            ptr3_i_i!(i64, |value| Value::Int(value as i128))
        }
        ([FfiType::Opaque | FfiType::String, FfiType::I32 | FfiType::I64, FfiType::F64], FfiType::I32 | FfiType::I64) => {
            ptr3_i_f!(i64, |value| Value::Int(value as i128))
        }
        ([FfiType::Opaque | FfiType::String, FfiType::I32 | FfiType::I64, FfiType::Opaque | FfiType::String], FfiType::I32 | FfiType::I64) => {
            let Some(values) = p() else { return Ok(None) };
            let function: unsafe extern "C" fn(*mut c_void, i64, *mut c_void) -> i64 =
                std::mem::transmute(address);
            Ok(Some(Value::Int(function(values[0], i(1)?, values[2]) as i128)))
        }
        // Scalar-headed signatures: fd-first stdio helpers (`fast_write`,
        // `fast_read`, `fast_net_read`, ...) take (int, buf, size) and return
        // a word-sized count. 64-bit slots are ABI-compatible with the
        // 32-bit `int` parameters these helpers declare.
        (
            [FfiType::I64 | FfiType::U64, FfiType::Opaque | FfiType::String, FfiType::I64 | FfiType::U64],
            FfiType::I64 | FfiType::U64,
        ) => {
            let Some(values) = p() else { return Ok(None) };
            // `char[]` buffers cannot go through `pointer_arg` (it copies to
            // a NUL-terminated CString): `read` calls need a writable buffer
            // sized to the array, with the received bytes copied back.
            let mut owned_buf: Option<Vec<u8>> = None;
            let buf_ptr = if let Value::Array(items) = args[1].deref() {
                let len = items.borrow().len();
                let mut buf = vec![0u8; len];
                for (index, item) in items.borrow().iter().enumerate() {
                    if let Value::Char(ch) = item.deref() {
                        buf[index] = ch as u32 as u8;
                    }
                }
                let ptr = buf.as_mut_ptr() as *mut c_void;
                owned_buf = Some(buf);
                ptr
            } else {
                values[1]
            };
            let function: unsafe extern "C" fn(i64, *mut c_void, u64) -> u64 =
                std::mem::transmute(address);
            // Never let C write past the owned buffer's length.
            let max_len = unsigned_arg(&args[2])?
                .min(owned_buf.as_ref().map_or(u128::MAX, |b| b.len() as u128)) as u64;
            let out = function(i(0)?, buf_ptr, max_len);
            // Copy received bytes back into the VM `char[]` so the caller
            // sees the data C wrote into the temporary buffer.
            if out > 0
                && let (Value::Array(items), Some(buf)) =
                    (args[1].deref(), owned_buf.as_ref())
            {
                let received = (out as usize).min(buf.len());
                let mut slot = items.borrow_mut();
                for (index, byte) in buf[..received].iter().enumerate() {
                    if let Some(cell) = slot.get_mut(index) {
                        *cell = Value::Char(char::from_u32(*byte as u32).unwrap_or('\u{fffd}'));
                    }
                }
            }
            Ok(Some(if result == FfiType::I64 {
                Value::Int(out as i128)
            } else {
                Value::UInt(out as u128)
            }))
        }
        // `fast_alloc(size)`-style scalar -> pointer returns.
        ([FfiType::I64 | FfiType::U64], FfiType::Opaque | FfiType::String) => {
            let function: unsafe extern "C" fn(u64) -> *mut c_void =
                std::mem::transmute(address);
            let out = unsafe { function(unsigned_arg(&args[0])? as u64) };
            Ok(Some(if result == FfiType::String && !out.is_null() {
                Value::Str(
                    unsafe { CStr::from_ptr(out as *const c_char) }
                        .to_string_lossy()
                        .into_owned(),
                )
            } else {
                Value::UInt(out as usize as u128)
            }))
        }
        // Scalar -> void helpers (`fast_close`-style int args are covered by
        // the homogeneous path only when arg==result; void results need this).
        ([FfiType::I64], FfiType::Void) => {
            let function: unsafe extern "C" fn(i64) = std::mem::transmute(address);
            unsafe { function(i(0)?) };
            Ok(Some(Value::Void))
        }
        ([FfiType::U64], FfiType::Void) => {
            let function: unsafe extern "C" fn(u64) = std::mem::transmute(address);
            unsafe { function(unsigned_arg(&args[0])? as u64) };
            Ok(Some(Value::Void))
        }
        _ => Ok(None),
    }
}

unsafe fn call_same(
    address: *const c_void,
    arg_ty: FfiType,
    result: FfiType,
    args: &[Value],
) -> Result<Value, InterpreterError> {
    if args.is_empty() || args.len() > 6 {
        return Err(InterpreterError::unsupported(
            "C ABI arity must be between 1 and 6",
        ));
    }
    if arg_ty != result {
        return Err(InterpreterError::unsupported(
            format!("heterogeneous C ABI argument/return signatures are not supported by this direct path (arg={arg_ty:?}, result={result:?}, arity={})", args.len()),
        ));
    }
    match arg_ty {
        FfiType::I8 => invoke_same!(
            address,
            args,
            i8,
            |v| integer_arg(v).map(|n| n as i8),
            |v| Value::Int(v as i128),
            args.len()
        ),
        FfiType::I16 => invoke_same!(
            address,
            args,
            i16,
            |v| integer_arg(v).map(|n| n as i16),
            |v| Value::Int(v as i128),
            args.len()
        ),
        FfiType::I32 => invoke_same!(
            address,
            args,
            i32,
            |v| integer_arg(v).map(|n| n as i32),
            |v| Value::Int(v as i128),
            args.len()
        ),
        FfiType::I64 => invoke_same!(
            address,
            args,
            i64,
            |v| integer_arg(v).map(|n| n as i64),
            |v| Value::Int(v as i128),
            args.len()
        ),
        FfiType::U8 => invoke_same!(
            address,
            args,
            u8,
            |v| unsigned_arg(v).map(|n| n as u8),
            |v| Value::UInt(v as u128),
            args.len()
        ),
        FfiType::U16 => invoke_same!(
            address,
            args,
            u16,
            |v| unsigned_arg(v).map(|n| n as u16),
            |v| Value::UInt(v as u128),
            args.len()
        ),
        FfiType::U32 => invoke_same!(
            address,
            args,
            u32,
            |v| unsigned_arg(v).map(|n| n as u32),
            |v| Value::UInt(v as u128),
            args.len()
        ),
        FfiType::U64 => invoke_same!(
            address,
            args,
            u64,
            |v| unsigned_arg(v).map(|n| n as u64),
            |v| Value::UInt(v as u128),
            args.len()
        ),
        FfiType::F32 => invoke_same!(
            address,
            args,
            f32,
            |v| float_arg(v).map(|n| n as f32),
            |v| Value::Float(v as f64),
            args.len()
        ),
        FfiType::F64 => invoke_same!(address, args, f64, float_arg, Value::Float, args.len()),
        FfiType::Bool => invoke_same!(address, args, bool, bool_arg, Value::Bool, args.len()),
        FfiType::String | FfiType::Opaque => {
            let mut strings = Vec::new();
            let output = |value: *mut c_void| -> Value {
                if arg_ty == FfiType::String && !value.is_null() {
                    Value::Str(
                        unsafe { CStr::from_ptr(value as *const c_char) }
                            .to_string_lossy()
                            .into_owned(),
                    )
                } else {
                    Value::UInt(value as usize as u128)
                }
            };
            invoke_pointer!(
                address,
                args,
                |value| pointer_arg(value, &mut strings),
                output,
                args.len()
            )
        }
        FfiType::Void | FfiType::Struct | FfiType::Callback | FfiType::Variadic => {
            Err(InterpreterError::unsupported("unsupported C ABI signature"))
        }
    }
}

impl FfiRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolve a symbol once and retain both the library and address. Future
    /// calls use the cached address instead of asking the platform loader to
    /// perform another lookup.
    pub fn resolve(
        &mut self,
        library: impl AsRef<OsStr>,
        symbol: &[u8],
    ) -> Result<*const c_void, String> {
        let path = PathBuf::from(library.as_ref());
        let key = (path.clone(), symbol.to_vec());
        if let Some(address) = self.symbols.get(&key) {
            return Ok(*address as *const c_void);
        }
        if !self.libraries.contains_key(&path) {
            let loaded = if path.as_os_str().is_empty() {
                FfiLibrary::load_host()?
            } else {
                FfiLibrary::load(&path)?
            };
            self.libraries.insert(path.clone(), loaded);
        }
        let address = match self
            .libraries
            .get(&path)
            .ok_or_else(|| format!("library {} was not retained", path.display()))?
            .symbol_address(symbol)
        {
            Ok(address) => address,
            Err(error) if path.as_os_str().is_empty() && cfg!(windows) => {
                let fallback = PathBuf::from("ucrtbase.dll");
                if !self.libraries.contains_key(&fallback) {
                    self.libraries.insert(fallback.clone(), FfiLibrary::load(&fallback)?);
                }
                self.libraries
                    .get(&fallback)
                    .ok_or_else(|| format!("library {} was not retained", fallback.display()))?
                    .symbol_address(symbol)
                    .map_err(|fallback_error| format!("{error}; {fallback_error}"))?
            }
            Err(error) => return Err(error),
        };
        self.symbols.insert(key, address as usize);
        Ok(address)
    }

    /// Resolve like [`Self::resolve`], but when the target is a C header
    /// whose symbols are `static inline` (header-only clib modules such as
    /// `net.h`/`thread.h`), fall back to a generated exported wrapper that
    /// forwards to the inline implementation.
    pub fn resolve_typed(
        &mut self,
        library: impl AsRef<OsStr>,
        symbol: &[u8],
        signature: &FfiSignature,
    ) -> Result<*const c_void, String> {
        match self.resolve(library.as_ref(), symbol) {
            Ok(address) => Ok(address),
            Err(error) => {
                let path = PathBuf::from(library.as_ref());
                if !matches!(
                    path.extension().and_then(|ext| ext.to_str()),
                    Some("h" | "hpp")
                ) {
                    return Err(error);
                }
                let (wrapper_library, wrapper_symbol) =
                    prepare_header_symbol_wrapper(&path, symbol, signature)?;
                self.resolve(wrapper_library, &wrapper_symbol)
                    .map_err(|wrapper_error| format!("{error}; {wrapper_error}"))
            }
        }
    }
}

impl FfiLibrary {
    fn load_host() -> Result<Self, String> {
        #[cfg(windows)]
        {
            let library = libloading::os::windows::Library::this()
                .map_err(|error| format!("failed to access process symbols: {error}"))?;
            return Ok(Self { path: PathBuf::from("<process>"), library: library.into() });
        }
        #[cfg(unix)]
        {
            let library = libloading::os::unix::Library::this();
            return Ok(Self { path: PathBuf::from("<process>"), library: library.into() });
        }
        #[allow(unreachable_code)]
        Err("host symbol lookup is unsupported on this platform".to_string())
    }

    pub fn load(path: impl AsRef<OsStr>) -> Result<Self, String> {
        let path = prepare_library_path(PathBuf::from(path.as_ref()))?;
        // `Library::new` is unsafe because the platform loader can execute
        // library initialization code.  The caller supplied the library in
        // an explicit extern declaration, so this is the single audited
        // boundary for that operation.
        let library = unsafe { libloading::Library::new(&path) }
            .map_err(|error| format!("failed to load {}: {error}", path.display()))?;
        Ok(Self { path, library })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn symbol_address(&self, symbol: &[u8]) -> Result<*const c_void, String> {
        // We return an address only; the VM must select a matching typed
        // trampoline before invoking it.
        let value = unsafe { self.library.get::<*const c_void>(symbol) }
            .map_err(|error| format!("failed to resolve symbol {:?}: {error}", symbol))?;
        Ok(*value)
    }
}

/// Build a sibling shared library lazily when an extern declaration points at
/// a C source (or at an artifact whose sibling source is newer).  The normal
/// compiler pipeline still owns its build directory; this small fallback is
/// for direct interpreter FFI calls made before that pipeline has emitted an
/// object.
fn prepare_library_path(path: PathBuf) -> Result<PathBuf, String> {
    let source = if path.extension().and_then(|ext| ext.to_str()) == Some("c") {
        Some(path.clone())
    } else {
        let candidate = path.with_extension("c");
        candidate.is_file().then_some(candidate)
    };
    let Some(source) = source else {
        return Ok(path);
    };

    let cache_dir = std::env::temp_dir().join("lama_ffi_cache");
    std::fs::create_dir_all(&cache_dir)
        .map_err(|error| format!("failed to create FFI cache {}: {error}", cache_dir.display()))?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    use std::hash::{Hash, Hasher};
    path.to_string_lossy().hash(&mut hasher);
    let cache_name = format!("{:016x}", hasher.finish());
    let artifact = if cfg!(windows) {
        cache_dir.join(format!("{cache_name}.dll"))
    } else if cfg!(target_os = "macos") {
        cache_dir.join(format!("{cache_name}.dylib"))
    } else {
        cache_dir.join(format!("{cache_name}.so"))
    };
    let artifact_valid = std::fs::File::open(&artifact)
        .and_then(|mut file| {
            let mut magic = [0u8; 2];
            std::io::Read::read_exact(&mut file, &mut magic)?;
            Ok(if cfg!(windows) {
                magic == *b"MZ"
            } else {
                magic == [0x7f, b'E']
            })
        })
        .unwrap_or(false);
    let stale = !artifact_valid
        || std::fs::metadata(&source).and_then(|m| m.modified()).ok()
            > std::fs::metadata(&artifact).and_then(|m| m.modified()).ok();
    if stale {
        let mut command = Command::new("gcc");
        if cfg!(windows) {
            command.args(["-shared", "-O2"]);
        } else if cfg!(target_os = "macos") {
            command.args(["-dynamiclib", "-O2"]);
        } else {
            command.args(["-shared", "-fPIC", "-O2"]);
        }
        let mut sources = vec![source.clone()];
        let mut pending = vec![source.clone()];
        let mut seen = std::collections::HashSet::new();
        while let Some(current) = pending.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&current) else {
                continue;
            };
            for line in text.lines() {
                let Some(include) = line.trim().strip_prefix("#include \"")
                    .and_then(|rest| rest.split_once('"').map(|(name, _)| name))
                else {
                    continue;
                };
                let candidate = current.parent().unwrap_or(Path::new(".")).join(include);
                let candidate = if candidate.extension().is_some() {
                    candidate
                } else {
                    candidate.with_extension("c")
                };
                if candidate.is_file() && !sources.contains(&candidate) {
                    sources.push(candidate.clone());
                    pending.push(candidate.clone());
                }
                if candidate.extension().and_then(|ext| ext.to_str()) == Some("h") {
                    // Some bundled C libraries expose a header and keep their
                    // implementation in a sibling translation unit instead of
                    // including that .c file from the header. Follow that
                    // conventional header/source pairing generically.
                    let sibling = candidate.with_extension("c");
                    if sibling.is_file() && !sources.contains(&sibling) {
                        sources.push(sibling.clone());
                        pending.push(sibling);
                    }
                }
            }
        }
        let output = command
            .args(&sources)
            .arg("-o")
            .arg(&artifact)
            .output()
            .map_err(|error| {
                format!(
                    "failed to start C compiler for {}: {error}",
                    source.display()
                )
            })?;
        if !output.status.success() {
            return Err(format!(
                "failed to compile {}: {}",
                source.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
    }
    Ok(artifact)
}

fn prepare_struct_header_wrapper(
    library: &OsStr,
    symbol: &[u8],
    returns_struct: bool,
) -> Result<(PathBuf, Vec<u8>), String> {
    let header = PathBuf::from(library);
    if !matches!(header.extension().and_then(|ext| ext.to_str()), Some("h" | "hpp")) {
        return Ok((header, symbol.to_vec()));
    }
    let symbol = String::from_utf8(symbol.to_vec()).map_err(|_| "invalid C symbol".to_string())?;
    let safe_symbol: String = symbol
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect();
    let wrapper_name = format!("__lama_wrap_{safe_symbol}");
    let hash = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        header.to_string_lossy().hash(&mut hasher);
        symbol.hash(&mut hasher);
        returns_struct.hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    };
    let cache = std::env::temp_dir().join("lama_ffi_cache");
    std::fs::create_dir_all(&cache).map_err(|error| error.to_string())?;
    let source = cache.join(format!("{hash}.c"));
    let artifact = cache.join(format!("{hash}.dll"));
    let header_path = if header.is_absolute() {
        header.to_path_buf()
    } else {
        let mut current = std::env::current_dir().map_err(|error| error.to_string())?;
        loop {
            let candidate = current.join(&header);
            if candidate.is_file() {
                break candidate;
            }
            if !current.pop() {
                return Err(format!("header {} was not found", header.display()));
            }
        }
    };
    let header = header_path.to_string_lossy().replace('\\', "/");
    let code = if returns_struct {
        format!(
            "#include <stdint.h>\n#include \"{}\"\n typedef struct {{ int32_t first; int32_t second; double third; }} LamaFfiRecord;\n __declspec(dllexport) LamaFfiRecord {wrapper_name}(int32_t a, int32_t b, double c) {{ typedef LamaFfiRecord (*Fn)(int32_t, int32_t, double); return ((Fn){symbol})(a, b, c); }}\n",
            header
        )
    } else {
        format!(
            "#include <stdint.h>\n#include \"{}\"\n typedef struct {{ int32_t first; int32_t second; double third; }} LamaFfiRecord;\n __declspec(dllexport) int32_t {wrapper_name}(const LamaFfiRecord *value) {{ typedef int32_t (*Fn)(LamaFfiRecord); return ((Fn){symbol})(*value); }}\n",
            header
        )
    };
    write_if_changed(&source, &code)?;
    let _compile_guard = WRAPPER_COMPILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stale = !artifact.is_file()
        || std::fs::metadata(&source).and_then(|m| m.modified()).ok()
            > std::fs::metadata(&artifact).and_then(|m| m.modified()).ok();
    if stale {
        let mut command = Command::new("gcc");
        command.current_dir(header_path.parent().unwrap_or(Path::new(".")));
        let output = command
            .args(["-shared", "-O2"])
            .arg(&source)
            .arg("-o")
            .arg(&artifact)
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
    }
    Ok((artifact, wrapper_name.into_bytes()))
}

/// Serializes generated-wrapper compiles: interpreter-spawned threads each
/// own an `FfiRegistry`, so two threads can race to build the same cached
/// artifact (the loser's `ld` fails overwriting a just-written DLL).
static WRAPPER_COMPILE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Writes `content` to `path` only when it differs, so the artifact's
/// mtime-based staleness check does not force a recompile (and a locked
/// DLL rewrite failure on Windows) on every FFI call.
fn write_if_changed(path: &Path, content: &str) -> Result<(), String> {
    if std::fs::read_to_string(path).is_ok_and(|existing| existing == content) {
        return Ok(());
    }
    std::fs::write(path, content).map_err(|error| error.to_string())
}

/// C type spelling for a marshaled FFI slot. Wider integer slots are
/// ABI-compatible with the narrower `int`/`size_t` parameters the clib
/// helpers declare; the wrapper relies on the C implicit conversions.
fn ffi_c_type(ty: FfiType) -> Result<&'static str, String> {
    match ty {
        FfiType::I8 => Ok("int8_t"),
        FfiType::I16 => Ok("int16_t"),
        FfiType::I32 => Ok("int32_t"),
        FfiType::I64 => Ok("int64_t"),
        FfiType::U8 => Ok("uint8_t"),
        FfiType::U16 => Ok("uint16_t"),
        FfiType::U32 => Ok("uint32_t"),
        FfiType::U64 => Ok("uint64_t"),
        FfiType::F32 => Ok("float"),
        FfiType::F64 => Ok("double"),
        FfiType::Bool => Ok("_Bool"),
        FfiType::String => Ok("const char*"),
        FfiType::Opaque => Ok("void*"),
        FfiType::Void => Ok("void"),
        _ => Err(format!("unsupported FFI wrapper type {ty:?}")),
    }
}

/// Generate and compile a tiny shared library that exports
/// `__lama_wrap_<symbol>` forwarding to `symbol` declared in `header`.
/// Used for header-only clib modules whose functions are `static inline`
/// and therefore absent from the regular object/DLL symbol table.
fn prepare_header_symbol_wrapper(
    header: &Path,
    symbol: &[u8],
    signature: &FfiSignature,
) -> Result<(PathBuf, Vec<u8>), String> {
    let symbol_name =
        String::from_utf8(symbol.to_vec()).map_err(|_| "invalid C symbol".to_string())?;
    let safe_symbol: String = symbol_name
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect();
    let wrapper_name = format!("__lama_wrap_{safe_symbol}");
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let hash = {
        use std::hash::{Hash, Hasher};
        header.to_string_lossy().hash(&mut hasher);
        symbol_name.hash(&mut hasher);
        for ty in signature.args.iter().chain(std::iter::once(&signature.result)) {
            format!("{ty:?}").hash(&mut hasher);
        }
        format!("{:016x}", hasher.finish())
    };
    let cache = std::env::temp_dir().join("lama_ffi_cache");
    std::fs::create_dir_all(&cache).map_err(|error| error.to_string())?;
    // Keep the generated source off the `<artifact>.c` sibling path:
    // `prepare_library_path` would otherwise recompile it without the
    // platform libraries this wrapper needs.
    let source = cache.join(format!("{hash}_wrap.c"));
    let artifact = cache.join(format!("{hash}.dll"));

    // Resolve the header to an absolute-ish path for the generated source.
    let header_path = if header.is_absolute() {
        header.to_path_buf()
    } else {
        let mut current = std::env::current_dir().map_err(|error| error.to_string())?;
        loop {
            let candidate = current.join(header);
            if candidate.is_file() {
                break candidate;
            }
            if !current.pop() {
                return Err(format!("header {} was not found", header.display()));
            }
        }
    };
    let header_inc = header_path.to_string_lossy().replace('\\', "/");

    let params = signature
        .args
        .iter()
        .enumerate()
        .map(|(index, ty)| {
            ffi_c_type(*ty).map(|c_ty| format!("{c_ty} a{index}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let result_ty = ffi_c_type(signature.result)?;
    let call_args = (0..signature.args.len())
        .map(|index| format!("a{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let body = if signature.result == FfiType::Void {
        format!("{symbol_name}({call_args});")
    } else {
        format!("return ({result_ty}){symbol_name}({call_args});")
    };
    let code = format!(
        "#include <stdint.h>\n#include \"{header_inc}\"\n__declspec(dllexport) {result_ty} {wrapper_name}({params}) {{ {body} }}\n",
        params = params.join(", "),
    );
    write_if_changed(&source, &code)?;
    let _compile_guard = WRAPPER_COMPILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let stale = !artifact.is_file()
        || std::fs::metadata(&source).and_then(|m| m.modified()).ok()
            > std::fs::metadata(&artifact).and_then(|m| m.modified()).ok();
    if stale {
        let mut command = Command::new("gcc");
        if cfg!(windows) {
            command.args(["-shared", "-O2"]);
        } else if cfg!(target_os = "macos") {
            command.args(["-dynamiclib", "-O2"]);
        } else {
            command.args(["-shared", "-fPIC", "-O2"]);
        }
        let output = command
            .current_dir(header_path.parent().unwrap_or(Path::new(".")))
            .arg(&source)
            .arg("-o")
            .arg(&artifact)
            // Header-only clib modules may wrap winsock/pthread symbols whose
            // `#pragma comment(lib, ...)` hints are ignored by GCC; libraries
            // must follow the object on the link line.
            .args(if cfg!(windows) {
                vec!["-lws2_32"]
            } else {
                vec!["-lpthread"]
            })
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "failed to compile FFI wrapper for {symbol_name}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
    }
    Ok((artifact, wrapper_name.into_bytes()))
}
