pub mod attributes;
pub mod backend_ready;
pub mod env;
pub mod error;
pub mod eval;
pub mod fast_type;
pub mod ffi;
pub mod intrinsics;
pub mod program;
pub mod value;
pub mod vm;

pub use env::InterpreterEnv;
pub use error::{ControlFlow, InterpreterError, InterpreterErrorKind};
pub use eval::Interpreter;
pub use fast_type::FastType;
pub use intrinsics::CompilerIntrinsics;
pub use intrinsics::{NativeIntrinsic, resolve_native_intrinsic};
pub use program::ProgramTables;
pub use value::{EnvFrame, Frame, FunctionValue, Value};
pub use vm::ValueInterpreter;

/// Writes an error message to stderr. ANSI red is emitted unless `NO_COLOR`
/// is set to a non-empty value; Windows consoles get virtual-terminal mode.
pub fn write_stderr_colored(text: &str, newline: bool) {
    use std::io::{IsTerminal as _, Write as _};
    enable_console_vt();
    // Automatic red wrapping is gated on an interactive stderr terminal as
    // well as `NO_COLOR`, so redirected stderr stays free of ANSI escapes.
    let color = !std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
        && std::io::stderr().is_terminal();
    let mut stderr = std::io::stderr().lock();
    let result = if color {
        write!(stderr, "\x1b[31m{text}\x1b[0m")
    } else {
        write!(stderr, "{text}")
    };
    if result.is_ok() && newline {
        let _ = writeln!(stderr);
    }
    let _ = stderr.flush();
}

#[cfg(windows)]
pub fn enable_console_vt() {
    #[allow(non_snake_case)]
    unsafe extern "system" {
        fn GetStdHandle(nStdHandle: u32) -> *mut std::ffi::c_void;
        fn GetConsoleMode(hConsoleHandle: *mut std::ffi::c_void, lpMode: *mut u32) -> i32;
        fn SetConsoleMode(hConsoleHandle: *mut std::ffi::c_void, dwMode: u32) -> i32;
    }
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
        for handle_id in [(-11i32) as u32, (-12i32) as u32] {
            let handle = GetStdHandle(handle_id);
            if handle.is_null() || handle as isize == -1 {
                continue;
            }
            let mut mode = 0u32;
            if GetConsoleMode(handle, &mut mode) != 0
                && (mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING) == 0
            {
                SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
            }
        }
    });
}

#[cfg(not(windows))]
pub fn enable_console_vt() {}
