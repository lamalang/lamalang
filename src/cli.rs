use std::collections::HashMap;
use std::fs;
use std::io::{Write, stdin, stdout};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};

use crate::project::{
    DependencyRegistry, GlobalConfig, KnownDependency, LamaManifest, ProjectType,
    resolve_and_fetch_dependency, scaffold,
};

pub fn print_help() {
    println!(
        r#"
                []_[]
                | ^^|__
                (    __)     Lama Compiler v{}
                /   /
    ___________/   /
  ~(              /
   (              )
   (   ) )  (   ) )
    \ / /    \ / /
     " "      " "
USAGE:
    lama [SUBCOMMAND] [OPTIONS]
    lama [OPTIONS] <SOURCE_FILE> [-- <ARGS>...]

SUBCOMMANDS:
    new <NAME> [--type bin|lib] [-y]   Create a new Lama project package
    init [--type bin|lib] [-y]         Initialize a Lama package in current directory
    run [SCRIPT|FILE] [ARGS...]        Run project entry point, named script, or specific source file
    build [FILE] [OPTIONS]             Compile project or source file without executing
    test [OPTIONS]                     Discover and run all project tests in tests/
    check [FILE] [OPTIONS]             Parse and semantically check without code generation
    clean [PATH]                       Delete build/ directory and cached build artifacts
    lib <list|add|remove> [PATH]       Manage compiler-wide global library search paths
    registry <list|add|import> [...]   Manage known package registry and dependency URLs
    pkg <add|install> [NAME]           Install or add dependencies to current project
    update [OPTIONS]                   Update Lama from GitHub Releases
    help [SUBCOMMAND]                  Show help for the compiler or a subcommand

ARGUMENTS:
    <SOURCE_FILE>                  Path to the main entry source file (.lc; legacy .fast/.fs accepted)
    -- <ARGS>...                   Pass arguments directly to the executed program

OPTIONS:
    -h, --help, -help              Print this help information and exit
    -d, --debug                    Enable debug trace output
    -v, --verbose                  Enable verbose status output and the Verbose compile-time flag
    --v, --version                 Print compiler version and exit (bare 'lama -v' also prints it)
    --debug-error, --debug-errors, --debug-er
                                   Accumulate and report all semantic errors without generating code
    --timings                      Print compiler pipeline timings to stderr
    -o, --output <PATH>            Specify output binary or build directory path
    -I, --include <DIR>            Add module search directory
    -b, --backend <BACKEND>        Set backend: 'cpp', 'c99', 'cranelift', or 'interpreter'
    --ast, --emit-ast [FILE]       Dump parsed AST as formatted JSON (to stdout or FILE)
    --ast-out, --ast-file, --json-ast <FILE>
                                   Export parsed AST as formatted JSON directly to FILE
    --emit-expanded [FILE]         Dump fully expanded AST as formatted JSON (to stdout or FILE)
    --emit-cpp, --cpp-only         Generate and emit C++ source file without compiling binary
    --emit-ir, --print-ir          Print intermediate representation (IR) output
    --ir-out, --ir-file <FILE>     Write IR output directly to specified file
    --aot                          Enable Ahead-Of-Time (AOT) compilation via Cranelift backend
    --target <TARGET>              Specify target architecture/platform
    --clean                        Remove temporary C++ and library files after successful build

PROJECT MANIFEST (Lama.toml):
    [package]
    name = "my_app"
    version = "0.1.0"
    type = "bin"                   # "bin" (executable) or "module" / "lib" (library)
    main = "src/main.lc"           # Entry source file
    backend = "cpp"                # Preferred compiler backend ("cpp", "c99", or "cranelift")

    [scripts]
    dev = "lama run"               # Custom task runner scripts

    [paths]
    packages = "packages"          # Local package dependencies folder
    libraries = []                 # Additional library search paths

EXAMPLES:
    lama new my_app
    lama new my_lib --type lib -y
    lama run
    lama run my_script
    lama run -- arg1 arg2
    lama build
    lama test
    lama test -b c99 --filter list
    lama check src/main.lc
    lama lib add C:/libs/my_shared_lib
    lama lib list
    lama update --check
    lama main.lc -o build/main.exe
    lama clean
"#,
        env!("CARGO_PKG_VERSION")
    );
}

fn collect_test_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let read_dir = match fs::read_dir(dir) {
        Ok(read_dir) => read_dir,
        Err(_) => return,
    };
    let mut entries: Vec<PathBuf> = read_dir.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            // Never scan generated build directories or hidden folders.
            if name == "build" || name == "target" || name.starts_with('.') {
                continue;
            }
            collect_test_files(&path, out);
        } else if path.is_file() {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if ext == "lc" || ext == "fast" || ext == "fs" {
                out.push(path);
            }
        }
    }
}

type TestDirectives = (
    Vec<String>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
    Vec<i32>,
);

fn test_directives(content: &str) -> TestDirectives {
    let mut expect = Vec::new();
    let mut expect_error = Vec::new();
    let mut compiler_expect = Vec::new();
    let mut inputs = Vec::new();
    let mut expect_exit = Vec::new();
    let mut in_block_comment = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.contains("/*") {
            in_block_comment = true;
        }
        if trimmed.contains("*/") {
            in_block_comment = false;
            continue;
        }
        if in_block_comment {
            continue;
        }
        if let Some(idx) = line.find("// EXPECT_ERROR:") {
            expect_error.push(line[idx + "// EXPECT_ERROR:".len()..].trim().to_string());
        }
        if let Some(idx) = line.find("// EXPECT:") {
            expect.push(line[idx + "// EXPECT:".len()..].trim().to_string());
        }
        if let Some(idx) = line.find("// COMPILER_EXPECT:") {
            compiler_expect.push(line[idx + "// COMPILER_EXPECT:".len()..].trim().to_string());
        }
        if let Some(idx) = line.find("// INPUT:") {
            inputs.push(line[idx + "// INPUT:".len()..].trim().to_string());
        }
        if let Some(idx) = line.find("// EXPECT_EXIT:")
            && let Ok(code) = line[idx + "// EXPECT_EXIT:".len()..]
                .trim()
                .parse::<i32>()
            {
                expect_exit.push(code);
            }
    }
    (expect, expect_error, compiler_expect, inputs, expect_exit)
}

fn missing_expected_output_line(output: &str, expected: &[String]) -> Option<String> {
    let actual_lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let mut expected_idx = 0;
    for actual in actual_lines {
        if expected_idx < expected.len() && actual == expected[expected_idx] {
            expected_idx += 1;
        }
    }
    expected.get(expected_idx).cloned()
}

fn run_command_with_input(
    mut command: Command,
    input: Option<&str>,
) -> std::io::Result<std::process::Output> {
    command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    if let Some(data) = input
        && let Some(mut stdin) = child.stdin.take()
    {
        let _ = stdin.write_all(data.as_bytes());
    }
    child.wait_with_output()
}

#[allow(clippy::result_unit_err)]
pub fn run_project_tests(
    tests_dir: &Path,
    project_root: &Path,
    backend: &str,
    filter: Option<&str>,
) -> Result<(), ()> {
    let tests_dir = tests_dir.to_path_buf();
    if !tests_dir.exists() {
        println!("No tests directory found at '{}'.", tests_dir.display());
        return Ok(());
    }

    let mut entries: Vec<PathBuf> = Vec::new();
    collect_test_files(&tests_dir, &mut entries);
    entries.retain(|path| {
        let content = fs::read_to_string(path).unwrap_or_default();
        let support_only = content
            .lines()
            .any(|line| line.trim() == "// TEST_SUPPORT_ONLY");
        let has_main = content
            .lines()
            .any(|line| line.contains("fn main") || line.contains("fn main("));
        !support_only && has_main
    });
    if let Some(pattern) = filter {
        entries.retain(|path| {
            let rel = path
                .strip_prefix(&tests_dir)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/");
            rel.contains(pattern)
        });
    }
    // The Cranelift backend is experimental and excluded from default
    // `lama test` runs; it still runs under `-b cranelift` or when the
    // test root itself is tests/cranelift.
    let explicit_cranelift_dir =
        tests_dir.file_name().and_then(|n| n.to_str()) == Some("cranelift");
    if backend != "cranelift" && !explicit_cranelift_dir {
        entries.retain(|path| {
            let rel = path
                .strip_prefix(&tests_dir)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/");
            !rel.starts_with("cranelift/")
        });
    }

    if entries.is_empty() {
        println!("No test files found in '{}'.", tests_dir.display());
        return Ok(());
    }

    entries.sort();

    let backend = match backend {
        "i" | "interp" => "interpreter",
        other => other,
    };

    println!("\n=== Running Lama Project Tests ===");
    println!(
        "Backend: {}\nFound {} test(s) in {}\n",
        backend,
        entries.len(),
        tests_dir.display()
    );

    let self_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("lama"));
    let build_dir = project_root.join("build").join("lama_test");
    let mut passed = 0;
    let mut failed = 0;

    for test_path in entries {
        let file_name = test_path.file_name().unwrap_or_default().to_string_lossy();
        let display_name = test_path
            .strip_prefix(&tests_dir)
            .unwrap_or(&test_path)
            .to_string_lossy()
            .replace('\\', "/");
        print!("--> Running test: {} ... ", display_name);
        let _ = stdout().flush();

        let content = fs::read_to_string(&test_path).unwrap_or_default();
        let (expect, expect_error, compiler_expect, input_lines, expect_exit) =
            test_directives(&content);
        let should_fail = file_name.starts_with("fail_")
            || file_name.starts_with("fail-")
            || file_name.contains("_fail_")
            || file_name.contains("fail")
            || !expect_error.is_empty();
        let input_data = if input_lines.is_empty() {
            None
        } else {
            Some(input_lines.join("\n") + "\n")
        };
        let input_data = input_data.as_deref();

        let mut failure: Option<String> = None;

        if backend == "interpreter" {
            let mut cmd = Command::new(&self_exe);
            cmd.arg("run")
                .arg(&test_path)
                .arg("--backend")
                .arg("interpreter");
            match run_command_with_input(cmd, input_data) {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
                    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
                    if should_fail {
                        let combined = format!("{}\n{}", stdout, stderr);
                        if out.status.success() {
                            failure = Some(format!(
                                "expected failure but succeeded\nStdout:\n{}",
                                stdout.trim()
                            ));
                        } else if let Some(missing) = expect_error
                            .iter()
                            .find(|expected| !combined.contains(expected.as_str()))
                        {
                            failure = Some(format!(
                                "missing expected error '{}'\nStderr:\n{}",
                                missing,
                                stderr.trim()
                            ));
                        }
                    } else {
                        let exit_ok = if let Some(&want) = expect_exit.first() {
                            out.status.code() == Some(want)
                        } else {
                            out.status.success()
                        };
                        if !exit_ok {
                            failure = Some(format!(
                                "unexpected failure (exit {:?})\nStderr:\n{}",
                                out.status.code(),
                                stderr.trim()
                            ));
                        } else if let Some(missing) =
                            missing_expected_output_line(&stdout, &expect)
                        {
                            failure = Some(format!(
                                "output mismatch; expected '{}'\nActual Output:\n{}",
                                missing,
                                stdout.trim()
                            ));
                        } else if let Some(missing) =
                            missing_expected_output_line(&stdout, &compiler_expect)
                        {
                            failure = Some(format!(
                                "compiler output mismatch; expected '{}'\nCompiler Output:\n{}",
                                missing,
                                stdout.trim()
                            ));
                        }
                    }
                }
                Err(e) => failure = Some(format!("failed to run compiler: {}", e)),
            }
        } else {
            let rel_stem = test_path
                .strip_prefix(&tests_dir)
                .unwrap_or(&test_path)
                .with_extension("")
                .to_string_lossy()
                .replace(['\\', '/', ':', ' '], "_");
            let _ = fs::create_dir_all(&build_dir);
            let test_bin = build_dir.join(format!(
                "{}{}",
                rel_stem,
                if cfg!(windows) { ".exe" } else { "" }
            ));
            let mut cmd = Command::new(&self_exe);
            cmd.arg(&test_path)
                .arg("-b")
                .arg(backend)
                .arg("-o")
                .arg(&test_bin);
            match run_command_with_input(cmd, None) {
                Ok(compile) => {
                    let compile_out = String::from_utf8_lossy(&compile.stdout).to_string();
                    let compile_err = String::from_utf8_lossy(&compile.stderr).to_string();
                    if should_fail {
                        let combined = format!("{}\n{}", compile_out, compile_err);
                        if compile.status.success() {
                            failure = Some(format!(
                                "expected failure but compilation succeeded\nStdout:\n{}",
                                compile_out.trim()
                            ));
                        } else if let Some(missing) = expect_error
                            .iter()
                            .find(|expected| !combined.contains(expected.as_str()))
                        {
                            failure = Some(format!(
                                "missing expected error '{}'\nStderr:\n{}",
                                missing,
                                compile_err.trim()
                            ));
                        }
                    } else if !compile.status.success() {
                        failure = Some(format!(
                            "failed to compile (exit {:?})\nStderr:\n{}",
                            compile.status.code(),
                            compile_err.trim()
                        ));
                    } else if let Some(missing) =
                        missing_expected_output_line(&compile_out, &compiler_expect)
                    {
                        failure = Some(format!(
                            "compiler output mismatch; expected '{}'\nCompiler Output:\n{}",
                            missing,
                            compile_out.trim()
                        ));
                    } else {
                        match run_command_with_input(Command::new(&test_bin), input_data) {
                            Ok(run) => {
                                let run_out = String::from_utf8_lossy(&run.stdout).to_string();
                                let run_err = String::from_utf8_lossy(&run.stderr).to_string();
                                let exit_ok = if let Some(&want) = expect_exit.first() {
                                    run.status.code() == Some(want)
                                } else {
                                    run.status.success()
                                };
                                if !exit_ok {
                                    failure = Some(format!(
                                        "runtime failure (exit {:?})\nStderr:\n{}",
                                        run.status.code(),
                                        run_err.trim()
                                    ));
                                } else if let Some(missing) =
                                    missing_expected_output_line(&run_out, &expect)
                                {
                                    failure = Some(format!(
                                        "output mismatch; expected '{}'\nActual Output:\n{}",
                                        missing,
                                        run_out.trim()
                                    ));
                                }
                            }
                            Err(e) => failure = Some(format!("failed to run test binary: {}", e)),
                        }
                    }
                }
                Err(e) => failure = Some(format!("failed to run compiler: {}", e)),
            }
        }

        if let Some(reason) = failure {
            println!("FAILED");
            eprintln!("    {}", reason.trim());
            failed += 1;
        } else {
            println!("PASSED");
            passed += 1;
        }
    }

    println!("\nTest Results: {} passed, {} failed\n", passed, failed);
    if failed > 0 { Err(()) } else { Ok(()) }
}

const SUBCOMMAND_HELP: &[(&str, &str)] = &[
    (
        "new",
        "Usage: lama new <NAME> [--type bin|lib] [-y]\n\nCreate a new Lama project package.",
    ),
    (
        "init",
        "Usage: lama init [--type bin|lib] [-y]\n\nInitialize a Lama package in the current directory.",
    ),
    (
        "run",
        "Usage: lama run [SCRIPT|FILE|TARGET] [ARGS...] [OPTIONS]\n\nRun a project entry point, named script, target function, or source file.",
    ),
    (
        "build",
        "Usage: lama build [FILE] [OPTIONS]\n\nCompile a project or source file without executing. See 'lama --help' for build flags.",
    ),
    (
        "test",
        "Usage: lama test [OPTIONS]\n\nOptions:\n  -b, --backend <BACKEND>   Run tests on cpp, c99, or interpreter (default: interpreter)\n  --filter <PATTERN>        Run only tests whose relative path contains PATTERN\n  --dir <PATH>              Test root directory (default: tests/)\n\nDiscover and run all project tests in tests/ recursively. Honors // EXPECT: and // EXPECT_ERROR: directives.",
    ),
    (
        "check",
        "Usage: lama check [FILE] [OPTIONS]\n\nParse and semantically check a source file or project without generating code or binaries.",
    ),
    (
        "clean",
        "Usage: lama clean [PATH]\n\nDelete build/ and cached build artifacts.",
    ),
    (
        "lib",
        "Usage: lama lib <list|add|remove> [PATH]\n\nManage compiler-wide global library search paths.",
    ),
    (
        "registry",
        "Usage: lama registry <list|add|import> [...]\n\nManage the known package registry and dependency URLs.",
    ),
    (
        "pkg",
        "Usage: lama pkg <add|install> [NAME]\n\nInstall or add dependencies to the current project.",
    ),
];

/// Print help for one subcommand. Unknown names print the top-level help.
pub fn print_subcommand_help(name: &str) {
    if name == "update" {
        crate::update::print_help();
        return;
    }
    match SUBCOMMAND_HELP.iter().find(|(command, _)| *command == name) {
        Some((_, text)) => println!("{text}"),
        None => print_help(),
    }
}

/// Handles early standalone CLI subcommands.
/// Returns true if a command was handled and execution should exit.
pub fn handle_subcommands(args: &[String]) -> bool {
    if args.len() == 1 {
        print_help();
        return true;
    }
    let first = args[1].as_str();
    let is_help_flag = |value: &str| matches!(value, "--help" | "-h" | "-help");
    if first.starts_with('-') {
        if is_help_flag(first) {
            print_help();
            return true;
        }
        return false;
    }
    if first == "help" {
        match args.get(2) {
            Some(sub) => print_subcommand_help(sub),
            None => print_help(),
        }
        return true;
    }
    if args[2..].iter().any(|arg| is_help_flag(arg)) {
        let known = first == "update"
            || SUBCOMMAND_HELP.iter().any(|(command, _)| *command == first)
            || first == "add"
            || first == "check";
        if known {
            print_subcommand_help(first);
            return true;
        }
    }

    // 0. Subcommand: update
    if first == "update" {
        exit(crate::update::run(&args[2..]));
    }

    // 1. Subcommand: clean
    if args.len() > 1 && args[1] == "clean" {
        let target_dir = if args.len() > 2 {
            PathBuf::from(&args[2])
        } else {
            PathBuf::from(".")
        };
        let build_dir = if target_dir.file_name().and_then(|s| s.to_str()) == Some("build") {
            target_dir
        } else {
            target_dir.join("build")
        };
        if build_dir.exists() {
            if let Err(e) = fs::remove_dir_all(&build_dir) {
                eprintln!("Failed to clean {}: {}", build_dir.display(), e);
                exit(1);
            }
            println!("Cleaned build directory: {}", build_dir.display());
        } else {
            println!(
                "Nothing to clean. ({}) does not exist.",
                build_dir.display()
            );
        }
        return true;
    }

    // 2. Subcommand: new <name> [--type bin|lib] [-y]
    if args.len() > 1 && args[1] == "new" {
        let mut proj_name: Option<String> = None;
        let mut p_type: Option<ProjectType> = None;
        let mut non_interactive = false;

        let mut idx = 2;
        while idx < args.len() {
            if (args[idx] == "--type" || args[idx] == "-t") && idx + 1 < args.len() {
                p_type = ProjectType::from_str_opt(&args[idx + 1]);
                idx += 2;
            } else if args[idx] == "-y" || args[idx] == "--yes" {
                non_interactive = true;
                idx += 1;
            } else if !args[idx].starts_with('-') && proj_name.is_none() {
                proj_name = Some(args[idx].clone());
                idx += 1;
            } else {
                idx += 1;
            }
        }

        let name = match proj_name {
            Some(n) => n,
            None => {
                if non_interactive {
                    eprintln!(
                        "Error: Project name is required. Usage: lama new <name> [--type bin|lib] [-y]"
                    );
                    exit(1);
                }
                print!("Enter project name: ");
                let _ = stdout().flush();
                let mut input = String::new();
                stdin().read_line(&mut input).unwrap_or_default();
                let trimmed = input.trim();
                if trimmed.is_empty() {
                    eprintln!("Project name cannot be empty.");
                    exit(1);
                }
                trimmed.to_string()
            }
        };

        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        match scaffold::create_new_project(&name, &cwd, p_type, non_interactive) {
            Ok(dir) => {
                println!("Created new Lama project '{}' at {}", name, dir.display());
                println!("Get started with:");
                if name != "." {
                    println!("  cd {}", name);
                }
                println!("  lama run");
            }
            Err(e) => {
                eprintln!("Error creating project: {}", e);
                exit(1);
            }
        }
        return true;
    }

    // 3. Subcommand: init [--type bin|lib] [-y]
    if args.len() > 1 && args[1] == "init" {
        let mut p_type: Option<ProjectType> = None;
        let mut _non_interactive = false;

        let mut idx = 2;
        while idx < args.len() {
            if (args[idx] == "--type" || args[idx] == "-t") && idx + 1 < args.len() {
                p_type = ProjectType::from_str_opt(&args[idx + 1]);
                idx += 2;
            } else if args[idx] == "-y" || args[idx] == "--yes" {
                _non_interactive = true;
                idx += 1;
            } else {
                idx += 1;
            }
        }

        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let proj_name = cwd
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("my_project")
            .to_string();
        let target_type = p_type.unwrap_or(ProjectType::Bin);

        match scaffold::init_project_in_dir(&cwd, proj_name, target_type) {
            Ok(_) => {
                println!("Initialized Lama project in '{}'", cwd.display());
                println!("Run project with: lama run");
            }
            Err(e) => {
                eprintln!("Error initializing project: {}", e);
                exit(1);
            }
        }
        return true;
    }

    // 4. Subcommand: lib <list | add <path> | remove <path>>
    if args.len() > 1 && args[1] == "lib" {
        let sub = args.get(2).map(|s| s.as_str()).unwrap_or("list");
        match sub {
            "list" => {
                let config = GlobalConfig::load();
                if config.library_paths.is_empty() {
                    println!(
                        "No global library paths registered. Add one using 'lama lib add <path>'."
                    );
                } else {
                    println!("Registered Global Library Paths:");
                    for (i, p) in config.library_paths.iter().enumerate() {
                        println!("  [{}] {}", i + 1, p);
                    }
                }
            }
            "add" => {
                let lib_path_arg = match args.get(3) {
                    Some(p) => p,
                    None => {
                        eprintln!("Usage: lama lib add <path>");
                        exit(1);
                    }
                };
                let lib_path = Path::new(lib_path_arg);
                if !lib_path.exists() {
                    eprintln!(
                        "Warning: path '{}' does not currently exist on disk.",
                        lib_path.display()
                    );
                }
                let mut config = GlobalConfig::load();
                match config.add_library_path(lib_path) {
                    Ok(_) => {
                        println!("Added global library path: {}", lib_path.display());
                    }
                    Err(e) => {
                        eprintln!("Failed to save global config: {}", e);
                        exit(1);
                    }
                }
            }
            "remove" | "rm" => {
                let lib_path_arg = match args.get(3) {
                    Some(p) => p,
                    None => {
                        eprintln!("Usage: lama lib remove <path>");
                        exit(1);
                    }
                };
                let mut config = GlobalConfig::load();
                match config.remove_library_path(lib_path_arg) {
                    Ok(true) => {
                        println!("Removed global library path: {}", lib_path_arg);
                    }
                    Ok(false) => {
                        println!(
                            "Path '{}' was not found in registered libraries.",
                            lib_path_arg
                        );
                    }
                    Err(e) => {
                        eprintln!("Failed to save global config: {}", e);
                        exit(1);
                    }
                }
            }
            other => {
                eprintln!(
                    "Unknown lib subcommand '{}'. Use 'add', 'list', or 'remove'.",
                    other
                );
                exit(1);
            }
        }
        return true;
    }

    // 4b. Subcommand: registry <list | add <name> <url> [version] [desc] | import <file>>
    if args.len() > 1 && args[1] == "registry" {
        let sub = args.get(2).map(|s| s.as_str()).unwrap_or("list");
        match sub {
            "list" => {
                let reg = DependencyRegistry::load();
                let list = reg.list();
                if list.is_empty() {
                    println!("No dependencies registered in known registry.");
                } else {
                    println!("Known Dependency Registry ({} packages):", list.len());
                    println!("{:<15} {:<10} {:<45} DESCRIPTION", "NAME", "VERSION", "URL");
                    println!("{:-<15} {:-<10} {:-<45} {:-<20}", "", "", "", "");
                    for dep in list {
                        let ver = dep.version.as_deref().unwrap_or("-");
                        let desc = dep.description.as_deref().unwrap_or("");
                        println!("{:<15} {:<10} {:<45} {}", dep.name, ver, dep.url, desc);
                    }
                }
            }
            "add" => {
                let name = match args.get(3) {
                    Some(n) => n.clone(),
                    None => {
                        eprintln!("Usage: lama registry add <name> <url> [version] [description]");
                        exit(1);
                    }
                };
                let url = match args.get(4) {
                    Some(u) => u.clone(),
                    None => {
                        eprintln!("Usage: lama registry add <name> <url> [version] [description]");
                        exit(1);
                    }
                };
                let version = args.get(5).cloned();
                let description = args.get(6).cloned();

                let mut reg = DependencyRegistry::load();
                let dep = KnownDependency {
                    name: name.clone(),
                    version,
                    url,
                    description,
                };
                match reg.add(dep) {
                    Ok(_) => println!(
                        "Successfully registered package '{}' in known registry.",
                        name
                    ),
                    Err(e) => {
                        eprintln!("Failed to save registry: {}", e);
                        exit(1);
                    }
                }
            }
            "import" => {
                let file_path = match args.get(3) {
                    Some(f) => Path::new(f),
                    None => {
                        eprintln!("Usage: lama registry import <path-to-dependencies.toml>");
                        exit(1);
                    }
                };
                let mut reg = DependencyRegistry::load();
                match reg.import_file(file_path) {
                    Ok(count) => {
                        println!(
                            "Successfully imported {} package(s) into known dependency registry.",
                            count
                        );
                    }
                    Err(e) => {
                        eprintln!("Import failed: {}", e);
                        exit(1);
                    }
                }
            }
            other => {
                eprintln!(
                    "Unknown registry subcommand '{}'. Use 'list', 'add', or 'import'.",
                    other
                );
                exit(1);
            }
        }
        return true;
    }

    // 4c. Subcommand: pkg <add <name> | install> (or lama add <name>)
    if (args.len() > 1 && args[1] == "pkg") || (args.len() > 1 && args[1] == "add") {
        let is_direct_add = args[1] == "add";
        let sub = if is_direct_add {
            "add"
        } else {
            args.get(2).map(|s| s.as_str()).unwrap_or("install")
        };
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let (manifest_opt, project_root) = match LamaManifest::find_in_dir_or_parents(&cwd) {
            Some((m, root)) => (Some(m), root),
            None => {
                eprintln!("Error: No Lama.toml manifest found in current directory or parents.");
                exit(1);
            }
        };
        let mut manifest = manifest_opt.unwrap();
        let packages_dir = manifest.get_packages_dir(&project_root);

        match sub {
            "add" => {
                let pkg_name_idx = if is_direct_add { 2 } else { 3 };
                let pkg_name = match args.get(pkg_name_idx) {
                    Some(n) => n.clone(),
                    None => {
                        eprintln!("Usage: lama pkg add <name> (or lama add <name>)");
                        exit(1);
                    }
                };
                let req_version = args.get(pkg_name_idx + 1).cloned();

                match resolve_and_fetch_dependency(&pkg_name, req_version.as_deref(), &packages_dir)
                {
                    Ok(_) => {
                        let deps = manifest.dependencies.get_or_insert_with(HashMap::new);
                        deps.insert(
                            pkg_name.clone(),
                            req_version.unwrap_or_else(|| "latest".to_string()),
                        );
                        let _ = manifest
                            .save_to_file(&project_root.join(LamaManifest::MANIFEST_FILENAME));
                        println!(
                            "Package '{}' added to Lama.toml and installed in packages/.",
                            pkg_name
                        );
                    }
                    Err(e) => {
                        eprintln!("Error: {}", e);
                        exit(1);
                    }
                }
            }
            "install" => {
                if let Some(ref deps) = manifest.dependencies {
                    println!(
                        "Installing dependencies from Lama.toml ({} packages)...",
                        deps.len()
                    );
                    for (name, ver) in deps {
                        if let Err(e) =
                            resolve_and_fetch_dependency(name, Some(ver.as_str()), &packages_dir)
                        {
                            eprintln!("Warning: Failed to install package '{}': {}", name, e);
                        }
                    }
                    println!("Dependencies installation complete.");
                } else {
                    println!("No dependencies found in Lama.toml.");
                }
            }
            other => {
                eprintln!(
                    "Unknown pkg subcommand '{}'. Use 'add' or 'install'.",
                    other
                );
                exit(1);
            }
        }
        return true;
    }

    // 5. Subcommand: test
    if args.len() > 1 && args[1] == "test" {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let project_root = LamaManifest::find_in_dir_or_parents(&cwd)
            .map(|(_, root)| root)
            .unwrap_or_else(|| cwd.clone());
        let mut backend = "interpreter".to_string();
        let mut filter: Option<String> = None;
        let mut dir: Option<PathBuf> = None;
        let mut idx = 2;
        while idx < args.len() {
            let arg = args[idx].as_str();
            if (arg == "-b" || arg == "--backend") && idx + 1 < args.len() {
                backend = args[idx + 1].clone();
                idx += 2;
            } else if let Some(value) = arg.strip_prefix("--backend=") {
                backend = value.to_string();
                idx += 1;
            } else if arg == "--filter" && idx + 1 < args.len() {
                filter = Some(args[idx + 1].clone());
                idx += 2;
            } else if let Some(value) = arg.strip_prefix("--filter=") {
                filter = Some(value.to_string());
                idx += 1;
            } else if arg == "--dir" && idx + 1 < args.len() {
                let p = PathBuf::from(&args[idx + 1]);
                dir = Some(if p.is_absolute() { p } else { cwd.join(p) });
                idx += 2;
            } else if let Some(value) = arg.strip_prefix("--dir=") {
                let p = PathBuf::from(value);
                dir = Some(if p.is_absolute() { p } else { cwd.join(p) });
                idx += 1;
            } else {
                eprintln!("Unknown test option '{}'. Use 'lama help test'.", arg);
                exit(1);
            }
        }
        let tests_dir = dir.unwrap_or_else(|| project_root.join("tests"));
        if run_project_tests(&tests_dir, &project_root, &backend, filter.as_deref()).is_err() {
            exit(1);
        }
        return true;
    }

    // 6. Subcommand: run <script_name> (if defined in Lama.toml scripts)
    if args.len() > 1 && args[1] == "run" {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let manifest_info = LamaManifest::find_in_dir_or_parents(&cwd);
        if let Some((ref manifest, ref project_root)) = manifest_info
            && args.len() > 2 && !args[2].starts_with('-') && args[2] != "--"
                && let Some(ref scripts) = manifest.scripts
                    && let Some(cmd) = scripts.get(&args[2]) {
                        let trailing_args = &args[3..];
                        #[cfg(windows)]
                        let mut process = Command::new("cmd");
                        #[cfg(windows)]
                        {
                            process.current_dir(project_root);
                            process.arg("/C").arg(cmd);
                            for a in trailing_args {
                                process.arg(a);
                            }
                        }
                        #[cfg(not(windows))]
                        let mut process = {
                            let mut full_cmd = cmd.clone();
                            for a in trailing_args {
                                full_cmd.push(' ');
                                full_cmd.push_str(a);
                            }
                            let mut cmd_proc = Command::new("sh");
                            cmd_proc.current_dir(project_root);
                            cmd_proc.arg("-c").arg(&full_cmd);
                            cmd_proc
                        };

                        let status = match process.status() {
                            Ok(s) => s.code().unwrap_or(0),
                            Err(e) => {
                                eprintln!("Failed to execute script '{}': {}", args[2], e);
                                exit(1);
                            }
                        };
                        exit(status);
                    }
    }

    false
}

#[derive(Debug, Clone)]
pub struct CliOptions {
    pub path: String,
    pub manifest_info: Option<(LamaManifest, PathBuf)>,
    pub manifest: Option<LamaManifest>,
    pub project_root: Option<PathBuf>,
    pub target: Option<String>,
    pub custom_includes: Vec<String>,
    pub backend: String,
    pub backend_explicit: bool,
    pub emit_ir: bool,
    pub ir_output_file: Option<String>,
    pub emit_cpp: bool,
    pub debug: bool,
    pub verbose: bool,
    pub use_aot: bool,
    pub custom_output: Option<String>,
    pub ast_output_file: Option<String>,
    pub emit_ast: bool,
    pub expanded_output_file: Option<String>,
    pub emit_expanded: bool,
    pub clean_artifacts: bool,
    pub debug_errors: bool,
    pub timings: bool,
    pub run_after_compile: bool,
    pub run_target: Option<String>,
    pub is_build_cmd: bool,
    pub run_args: Vec<String>,
    pub is_test_file: bool,
    pub is_module_project: bool,
    pub check_only: bool,
}

pub fn parse_cli(args: &[String]) -> Result<CliOptions, String> {
    let mut run_after_compile = false;
    let mut is_build_cmd = false;
    let mut check_only = false;
    let mut i = 1;

    if args.len() > 1 && args[1] == "run" {
        run_after_compile = true;
        i = 2;
    } else if args.len() > 1 && args[1] == "build" {
        is_build_cmd = true;
        i = 2;
    } else if args.len() > 1 && args[1] == "check" {
        check_only = true;
        i = 2;
    }

    let mut user_target_file: Option<String> = None;
    let mut target = None;
    let mut custom_includes = Vec::new();
    let mut cli_backend: Option<String> = None;
    let mut emit_ir = false;
    let mut ir_output_file: Option<String> = None;
    let mut emit_cpp = false;
    let mut debug = false;
    let mut verbose = false;
    let mut use_aot = false;
    let mut custom_output: Option<String> = None;
    let mut ast_output_file: Option<String> = None;
    let mut emit_ast = false;
    let mut expanded_output_file: Option<String> = None;
    let mut emit_expanded = false;
    let mut clean_artifacts = false;
    let mut debug_errors = false;
    let mut timings = false;
    let mut run_args = Vec::new();
    let mut run_target: Option<String> = None;

    while i < args.len() {
        if args[i] == "--" {
            run_args.extend(args[i + 1..].iter().cloned());
            break;
        } else if args[i] == "--help" || args[i] == "-h" || args[i] == "-help" {
            print_help();
            exit(0);
        } else if args[i] == "--target" && i + 1 < args.len() {
            target = Some(args[i + 1].clone());
            i += 2;
        } else if (args[i] == "-I" || args[i] == "--include") && i + 1 < args.len() {
            let include_path = args[i + 1].clone();
            let include_path = if include_path.ends_with('/') || include_path.ends_with('\\') {
                include_path
            } else {
                format!("{}/", include_path)
            };
            custom_includes.push(include_path);
            i += 2;
        } else if (args[i] == "--backend" || args[i] == "-b") && i + 1 < args.len() {
            cli_backend = Some(args[i + 1].clone());
            i += 2;
        } else if (args[i] == "--ir-out" || args[i] == "--ir-file") && i + 1 < args.len() {
            emit_ir = true;
            ir_output_file = Some(args[i + 1].clone());
            i += 2;
        } else if args[i] == "--print-ir" || args[i] == "--emit-ir" {
            emit_ir = true;
            if i + 1 < args.len()
                && !args[i + 1].starts_with('-')
                && (args[i + 1].ends_with(".ir") || args[i + 1].ends_with(".txt"))
            {
                ir_output_file = Some(args[i + 1].clone());
                i += 2;
            } else {
                i += 1;
            }
        } else if args[i] == "--emit-cpp" || args[i] == "--cpp-only" {
            emit_cpp = true;
            i += 1;
        } else if (args[i] == "--ast-out" || args[i] == "--ast-file" || args[i] == "--json-ast")
            && i + 1 < args.len()
        {
            emit_ast = true;
            ast_output_file = Some(args[i + 1].clone());
            i += 2;
        } else if args[i] == "--emit-ast" || args[i] == "--ast" {
            emit_ast = true;
            if i + 1 < args.len()
                && !args[i + 1].starts_with('-')
                && (args[i + 1].ends_with(".json")
                    || args[i + 1].ends_with(".txt")
                    || args[i + 1].ends_with(".ast"))
            {
                ast_output_file = Some(args[i + 1].clone());
                i += 2;
            } else {
                i += 1;
            }
        } else if args[i] == "--emit-expanded" || args[i] == "--expanded" {
            emit_expanded = true;
            if i + 1 < args.len()
                && !args[i + 1].starts_with('-')
                && (args[i + 1].ends_with(".json")
                    || args[i + 1].ends_with(".txt")
                    || args[i + 1].ends_with(".ast"))
            {
                expanded_output_file = Some(args[i + 1].clone());
                i += 2;
            } else {
                i += 1;
            }
        } else if args[i] == "--debug" || args[i] == "-d" {
            debug = true;
            i += 1;
        } else if args[i] == "--verbose" || args[i] == "-v" {
            verbose = true;
            i += 1;
        } else if args[i] == "--debug-error"
            || args[i] == "--debug-errors"
            || args[i] == "--debug-er"
        {
            debug_errors = true;
            i += 1;
        } else if args[i] == "--timings" {
            timings = true;
            i += 1;
        } else if (args[i] == "-o" || args[i] == "--output") && i + 1 < args.len() {
            custom_output = Some(args[i + 1].clone());
            i += 2;
        } else if args[i] == "--clean" {
            clean_artifacts = true;
            i += 1;
        } else if args[i] == "--aot" {
            use_aot = true;
            i += 1;
        } else if !args[i].starts_with('-') && user_target_file.is_none() {
            let is_file = args[i].ends_with(".lc")
                || args[i].ends_with(".fast")
                || args[i].ends_with(".fs")
                || Path::new(&args[i]).is_file();
            if is_file || !run_after_compile {
                user_target_file = Some(args[i].clone());
            } else if run_target.is_none() {
                run_target = Some(args[i].clone());
            } else {
                run_args.push(args[i].clone());
            }
            i += 1;
        } else if run_after_compile && !args[i].starts_with('-') {
            run_args.push(args[i].clone());
            i += 1;
        } else {
            if args[i].starts_with('-') {
                return Err(format!("CLI Error: Unsupported flag '{}'", args[i]));
            }
            i += 1;
        }
    }

    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (path, manifest_info) = if let Some(ref target_f) = user_target_file {
        let pb = PathBuf::from(target_f);
        let m = LamaManifest::find_in_dir_or_parents(&pb)
            .or_else(|| LamaManifest::find_in_dir_or_parents(&cwd));
        (target_f.clone(), m)
    } else {
        let m = LamaManifest::find_in_dir_or_parents(&cwd);
        if let Some((ref manifest, ref project_root)) = m {
            let entry = manifest.get_entry_point(project_root);
            (entry.to_string_lossy().to_string(), m)
        } else if Path::new("src/main.lc").exists() {
            ("src/main.lc".to_string(), None)
        } else if Path::new("main.lc").exists() {
            ("main.lc".to_string(), None)
        } else if Path::new("src/main.fast").exists() {
            eprintln!("Warning: legacy source extension '.fast' is deprecated; use '.lc'");
            ("src/main.fast".to_string(), None)
        } else if Path::new("main.fast").exists() {
            eprintln!("Warning: legacy source extension '.fast' is deprecated; use '.lc'");
            ("main.fast".to_string(), None)
        } else if Path::new("src/main.fs").exists() {
            eprintln!("Warning: legacy source extension '.fs' is deprecated; use '.lc'");
            ("src/main.fs".to_string(), None)
        } else if Path::new("main.fs").exists() {
            eprintln!("Warning: legacy source extension '.fs' is deprecated; use '.lc'");
            ("main.fs".to_string(), None)
        } else if run_after_compile || is_build_cmd || check_only {
            eprintln!("Error: No Lama.toml project manifest found and no source file specified.");
            exit(1);
        } else {
            ("lama.lc".to_string(), None)
        }
    };

    let (manifest, project_root) = match manifest_info {
        Some((ref m, ref root)) => (Some(m.clone()), Some(root.clone())),
        None => (None, None),
    };

    let backend_explicit = cli_backend.is_some();
    let requested_backend = cli_backend
        .or_else(|| manifest.as_ref().and_then(|m| m.package.backend.clone()))
        .unwrap_or_else(|| "cpp".to_string());
    let backend = match requested_backend.as_str() {
        "i" | "interp" => "interpreter".to_string(),
        "native" => "cranelift".to_string(),
        // 'lama run' without an explicit -b/--backend always uses the Value
        // interpreter, even when Lama.toml declares a native backend.
        // 'lama build' and other commands keep the manifest backend
        // (falling back to C++ when unset).
        _ if run_after_compile && !backend_explicit => "interpreter".to_string(),
        _ => requested_backend,
    };

    if !matches!(
        backend.as_str(),
        "interpreter" | "c99" | "cpp" | "cranelift"
    ) {
        return Err(format!("CLI Error: Unsupported backend '{backend}'"));
    }
    if emit_cpp && !matches!(backend.as_str(), "c99" | "cpp") {
        return Err(format!(
            "CLI Error: Flag '--emit-cpp' is not supported by backend '{backend}'"
        ));
    }
    if use_aot && backend != "cranelift" {
        return Err(format!(
            "CLI Error: Flag '--aot' is not supported by backend '{backend}'"
        ));
    }

    if custom_output.is_some() && backend == "cranelift" {
        use_aot = true;
    }

    let is_test_file = {
        let pb = Path::new(&path);
        pb.components()
            .any(|c| c.as_os_str() == "tests" || c.as_os_str() == "test")
    };

    let is_module_project = !is_test_file
        && manifest
            .as_ref()
            .map(|m| m.package.project_type == ProjectType::Module)
            .unwrap_or(false);

    if is_module_project && run_after_compile {
        eprintln!("Error: Cannot execute a module/library project with 'lama run'.");
        eprintln!("Use 'lama build' to compile the library, or 'lama test' to run tests.");
        exit(1);
    }

    Ok(CliOptions {
        path,
        manifest_info,
        manifest,
        project_root,
        target,
        custom_includes,
        backend,
        backend_explicit,
        emit_ir,
        ir_output_file,
        emit_cpp,
        debug,
        verbose,
        use_aot,
        custom_output,
        ast_output_file,
        emit_ast,
        expanded_output_file,
        emit_expanded,
        clean_artifacts,
        debug_errors,
        timings,
        run_after_compile,
        run_target,
        is_build_cmd,
        run_args,
        is_test_file,
        is_module_project,
        check_only,
    })
}
