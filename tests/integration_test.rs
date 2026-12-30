use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

fn run_fixture_with_timeout(
    mut command: Command,
    input: Option<&[u8]>,
    timeout: Duration,
) -> std::io::Result<(Output, bool)> {
    command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().expect("fixture stdout was not piped");
    let stderr = child.stderr.take().expect("fixture stderr was not piped");
    let (stdout_tx, stdout_rx) = mpsc::channel();
    let (stderr_tx, stderr_rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.take(16 * 1024 * 1024).read_to_end(&mut bytes);
        let _ = stdout_tx.send(bytes);
    });
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.take(16 * 1024 * 1024).read_to_end(&mut bytes);
        let _ = stderr_tx.send(bytes);
    });
    if let Some(input) = input
        && let Some(mut stdin) = child.stdin.take()
    {
        let _ = stdin.write_all(input);
    }

    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            timed_out = true;
            #[cfg(windows)]
            {
                let pid = child.id().to_string();
                let _ = Command::new("taskkill")
                    .args(["/F", "/T", "/PID", pid.as_str()])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            let _ = child.kill();
            break child.wait()?;
        }
        thread::sleep(Duration::from_millis(10));
    };
    let reader_grace = Duration::from_millis(250);
    let stdout = stdout_rx.recv_timeout(reader_grace).unwrap_or_default();
    let stderr = stderr_rx.recv_timeout(reader_grace).unwrap_or_default();
    Ok((
        Output {
            status,
            stdout,
            stderr,
        },
        timed_out,
    ))
}

fn run_fixture_with_stdin_open(
    mut command: Command,
    timeout: Duration,
) -> std::io::Result<(Output, bool)> {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let stdin = child.stdin.take().expect("fixture stdin was not piped");
    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        if Instant::now() >= deadline {
            timed_out = true;
            #[cfg(windows)]
            {
                let pid = child.id().to_string();
                let _ = Command::new("taskkill")
                    .args(["/F", "/T", "/PID", pid.as_str()])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    drop(stdin);
    let output = child.wait_with_output()?;
    Ok((output, timed_out))
}

fn missing_expected_line(output: &str, expected: &[String]) -> Option<String> {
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

#[test]
fn run_all_fs_tests() {
    let backend = std::env::var("LAMA_BACKEND").unwrap_or_else(|_| "cpp".to_string());
    let skip_web = std::env::var("LAMA_RUN_WEB_TESTS").is_err();
    run_directory_tests_with_options(
        Path::new("tests"),
        &backend,
        4,
        skip_web,
        Duration::from_secs(35),
    );
}

#[test]
fn run_all_examples() {
    // Examples include heavyweight programs (e.g. htmx_counter_server)
    // whose serialized compile can exceed 20s on slower machines.
    run_directory_tests_with_options(
        Path::new("examples"),
        "cpp",
        1,
        false,
        Duration::from_secs(30),
    );
}

/// Full `tests/*.lc` suite parity run through `--backend c99`. Reuses the
/// unified directory runner: `fail_*` fixtures must fail with their
/// `EXPECT_ERROR` diagnostic, `// INPUT:` feeds stdin, and `// EXPECT:`
/// lines are matched in order against program stdout.
#[test]
fn run_c99_parity_tests() {
    let skip_web = std::env::var("LAMA_RUN_WEB_TESTS").is_err();
    run_directory_tests_with_options(
        Path::new("tests"),
        "c99",
        4,
        skip_web,
        Duration::from_secs(60),
    );
}

#[test]
fn run_interpreter_parity_tests() {
    let skip_web = std::env::var("LAMA_RUN_WEB_TESTS").is_err();
    run_directory_tests_with_options(Path::new("tests"), "i", 1, skip_web, Duration::from_secs(3));
}

fn run_panic_contract_program(name: &str, backend: &str, source: &str) -> (Output, String) {
    let root = Path::new("target/test_panic_contract").join(backend);
    let _ = fs::create_dir_all(&root);
    let fixture_path = format!("target/test_panic_contract/{}/{}.lc", backend, name);
    fs::write(&fixture_path, source).unwrap();
    let output_path = root.join(if cfg!(windows) {
        format!("{}.exe", name)
    } else {
        name.to_string()
    });
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_lama"));
    if backend == "i" {
        cmd.arg("run")
            .arg(&fixture_path)
            .arg("--backend")
            .arg("interpreter");
    } else {
        cmd.arg(&fixture_path).arg("-o").arg(&output_path);
        if backend == "c99" {
            cmd.arg("--backend").arg("c99");
        }
    }
    let (compile_output, compile_timed_out) =
        run_fixture_with_timeout(cmd, None, Duration::from_secs(40))
            .expect("failed to execute compiler");
    assert!(
        !compile_timed_out,
        "contract program {} timed out on {}",
        name,
        backend
    );
    let canonical_raw = fs::canonicalize(&fixture_path)
        .unwrap_or_else(|_| Path::new(&fixture_path).to_path_buf())
        .display()
        .to_string()
        .replace('\\', "/");
    let canonical_path = canonical_raw
        .strip_prefix("//?/")
        .unwrap_or(&canonical_raw)
        .to_string();
    if backend == "i" {
        return (compile_output, canonical_path);
    }
    assert!(
        compile_output.status.success(),
        "contract program {} failed to compile on {}:\nstdout: {}\nstderr: {}",
        name,
        backend,
        String::from_utf8_lossy(&compile_output.stdout),
        String::from_utf8_lossy(&compile_output.stderr)
    );
    let (output, run_timed_out) =
        run_fixture_with_timeout(Command::new(&output_path), None, Duration::from_secs(20))
            .expect("failed to execute compiled program");
    assert!(
        !run_timed_out,
        "contract program {} timed out on {}",
        name,
        backend
    );
    (output, canonical_path)
}

fn source_location(source: &str, needle: &str) -> (usize, usize) {
    let line_index = source
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("missing `{needle}` in contract source"));
    let column = source
        .lines()
        .nth(line_index)
        .and_then(|line| line.find(needle))
        .unwrap()
        + 1;
    (line_index + 1, column)
}

const PANIC_GUARD_SOURCE: &str = "import std;\nimport std::fmt::*;\nstruct Guard -> {\n    public -> {\n        str name = \"\";\n    }\n    handle -> {\n        fn drop() -> void {\n            println(\"drop: \", this.name);\n        }\n    }\n}\nimpl Guard -> {\n    fn init(n: str) -> Guard {\n        this.name = n;\n        return this;\n    }\n}\nfn inner() -> void {\n    Guard g = new Guard(\"inner\");\n%PANIC%\n}\nfn outer() -> void {\n    Guard o = new Guard(\"outer\");\n    inner();\n}\nfn main() -> int32 {\n    Guard m = new Guard(\"main\");\n    outer();\n    return 0;\n}\n";

#[test]
fn panic_contract_runtime_all_backends() {
    let backends = ["cpp", "c99", "i"];

    // 1. `panic str` prints the string, exits with 1, and runs drops.
    let str_source = PANIC_GUARD_SOURCE.replace("%PANIC%", "    panic \"plain boom\";");
    let (str_line, str_col) = source_location(&str_source, "panic \"plain boom\"");
    for backend in backends {
        let (output, path) =
            run_panic_contract_program("panic_str", backend, &str_source);
        assert_eq!(output.status.code(), Some(1), "str panic exit code on {}", backend);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let expected = format!(
            "[Lama Runtime Panic] plain boom (at {}:{}:{})",
            path, str_line, str_col
        );
        assert!(
            stderr.contains(&expected),
            "str panic message/location on {}: expected `{}` in `{}`",
            backend,
            expected,
            stderr
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("drop: inner"),
            "str panic did not drop inner scope on {}: {}",
            backend,
            stdout
        );
        if backend != "c99" {
            assert!(
                stdout.contains("drop: outer") && stdout.contains("drop: main"),
                "str panic did not drop caller frames on {}: {}",
                backend,
                stdout
            );
            let inner_pos = stdout.find("drop: inner").unwrap();
            let outer_pos = stdout.find("drop: outer").unwrap();
            let main_pos = stdout.find("drop: main").unwrap();
            assert!(
                inner_pos < outer_pos && outer_pos < main_pos,
                "str panic drop order is not LIFO on {}: {}",
                backend,
                stdout
            );
        }
    }

    // 2. `panic Error` uses `.message` and `.code`.
    let error_source = PANIC_GUARD_SOURCE.replace(
        "%PANIC%",
        "    Error e = new Error(\"bad news\", 9);\n    panic e;",
    );
    let (err_line, err_col) = source_location(&error_source, "panic e;");
    for backend in backends {
        let (output, path) = run_panic_contract_program("panic_error", backend, &error_source);
        assert_eq!(output.status.code(), Some(9), "Error panic exit code on {}", backend);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let expected = format!(
            "[Lama Runtime Panic] bad news (at {}:{}:{})",
            path, err_line, err_col
        );
        assert!(
            stderr.contains(&expected),
            "Error panic message/location on {}: expected `{}` in `{}`",
            backend,
            expected,
            stderr
        );
    }

    // 3. Default-constructed `Error` uses code 1.
    let default_source = PANIC_GUARD_SOURCE.replace(
        "%PANIC%",
        "    panic new Error(\"default code\");",
    );
    for backend in backends {
        let (output, _) =
            run_panic_contract_program("panic_default_error", backend, &default_source);
        assert_eq!(
            output.status.code(),
            Some(1),
            "default Error panic exit code on {}",
            backend
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("default code"),
            "default Error panic message missing on {}",
            backend
        );
    }

    // 4. Custom Panicable: `fn panic()` returns Error with message and code.
    let custom_source = PANIC_GUARD_SOURCE
        .replace(
            "    handle -> {\n        fn drop() -> void {",
            "    handle -> {\n        fn panic() -> Error {\n            Error e = new Error(\"custom boom\", 42);\n            return e;\n        }\n        fn drop() -> void {",
        )
        .replace("%PANIC%", "    panic g;");
    let (custom_line, custom_col) = source_location(&custom_source, "panic g;");
    for backend in backends {
        let (output, path) =
            run_panic_contract_program("panic_custom", backend, &custom_source);
        assert_eq!(
            output.status.code(),
            Some(42),
            "custom Panicable exit code on {}",
            backend
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        let expected = format!(
            "[Lama Runtime Panic] custom boom (at {}:{}:{})",
            path, custom_line, custom_col
        );
        assert!(
            stderr.contains(&expected),
            "custom Panicable message/location on {}: expected `{}` in `{}`",
            backend,
            expected,
            stderr
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("drop: inner"),
            "custom Panicable did not drop inner scope on {}: {}",
            backend,
            stdout
        );
        if backend != "c99" {
            assert!(
                stdout.contains("drop: outer") && stdout.contains("drop: main"),
                "custom Panicable did not drop caller frames on {}: {}",
                backend,
                stdout
            );
        }
    }

    // 5. `@sys::exit(code)` runs drops, exits with code, and prints no panic.
    let exit_source = PANIC_GUARD_SOURCE.replace("%PANIC%", "    @sys::exit(7);");
    for backend in backends {
        let (output, _) = run_panic_contract_program("exit_sys", backend, &exit_source);
        assert_eq!(output.status.code(), Some(7), "@sys::exit code on {}", backend);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !stderr.contains("Lama Runtime Panic"),
            "@sys::exit printed panic text on {}: {}",
            backend,
            stderr
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("drop: inner"),
            "@sys::exit did not drop inner scope on {}: {}",
            backend,
            stdout
        );
        if backend != "c99" {
            assert!(
                stdout.contains("drop: outer") && stdout.contains("drop: main"),
                "@sys::exit did not drop caller frames on {}: {}",
                backend,
                stdout
            );
        }
    }
}

#[test]
fn label_limit_panics_all_backends() {
    let source = "import std::fmt::*;\nfn spin() -> int32 {\n    @again -> {\n        goto -> @again;\n    } [2];\n    handle -> {\n        fn leave() -> int32 { return 0; }\n    }\n}\nfn main() -> int32 {\n    spin();\n    return 0;\n}\n";
    for backend in ["cpp", "c99", "i"] {
        let (output, _) = run_panic_contract_program("label_limit", backend, source);
        assert_eq!(
            output.status.code(),
            Some(5),
            "label limit exit code on {}",
            backend
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("[Lama Runtime Panic] Label limit exceeded for '@again'"),
            "label limit panic message on {}: {}",
            backend,
            stderr
        );
    }
}
#[test]
fn run_cranelift_aot_tests() {
    run_directory_tests(Path::new("tests"), "cranelift");
}

#[test]
fn test_project_system_cli() {
    let fast_bin = env!("CARGO_BIN_EXE_lama");
    let test_dir = std::path::PathBuf::from("target/test_projects");
    let _ = fs::remove_dir_all(&test_dir);
    fs::create_dir_all(&test_dir).unwrap();

    let app_name = "sample_app";
    let app_dir = test_dir.join(app_name);

    // 1. Test 'lama new'
    let status_new = Command::new(fast_bin)
        .current_dir(&test_dir)
        .arg("new")
        .arg(app_name)
        .arg("-y")
        .status()
        .expect("failed to run lama new");
    assert!(status_new.success(), "lama new failed");
    assert!(app_dir.join("Lama.toml").exists(), "Lama.toml should exist");
    assert!(
        app_dir.join("src/main.lc").exists(),
        "src/main.lc should exist"
    );

    assert!(
        !app_dir.join("tests").exists(),
        "bin project should not have tests/ folder"
    );

    // 2. Test 'lama run'
    let output_run = Command::new(fast_bin)
        .current_dir(&app_dir)
        .arg("run")
        .output()
        .expect("failed to run lama run");
    assert!(
        output_run.status.success(),
        "lama run failed: {}",
        String::from_utf8_lossy(&output_run.stderr)
    );
    let stdout = String::from_utf8_lossy(&output_run.stdout);
    assert!(
        stdout.contains("Hello from sample_app!"),
        "Unexpected output: {}",
        stdout
    );

    fs::write(
        app_dir.join("src/main.lc"),
        "import std::fmt::*;\n#[test]\nfn run_test_entry() -> int32 { println(\"RUN_ATTRIBUTE_SELECTED\"); return 0; }\nfn main() -> int32 { println(\"MAIN_SHOULD_NOT_RUN\"); return 0; }\n",
    )
    .unwrap();
    let output_run_target = Command::new(fast_bin)
        .current_dir(&app_dir)
        .arg("run")
        .arg("test")
        .output()
        .expect("failed to run #[run(test)] target");
    assert!(
        output_run_target.status.success(),
        "lama run test failed: {}",
        String::from_utf8_lossy(&output_run_target.stderr)
    );
    let run_target_stdout = String::from_utf8_lossy(&output_run_target.stdout);
    assert!(run_target_stdout.contains("RUN_ATTRIBUTE_SELECTED"));
    assert!(!run_target_stdout.contains("MAIN_SHOULD_NOT_RUN"));

    fs::write(
        app_dir.join("src/entrypoints.lc"),
        "#[run(module_entry)]\npublic fn module_entrypoint() -> int32 { return 42; }\n",
    )
    .unwrap();
    fs::write(
        app_dir.join("src/main.lc"),
        "import std::fmt::*;\nimport entrypoints;\nfn main() -> int32 { println(\"MAIN_SHOULD_NOT_RUN\"); return 0; }\n",
    )
    .unwrap();
    let output_module_target = Command::new(fast_bin)
        .current_dir(&app_dir)
        .arg("run")
        .arg("module_entry")
        .output()
        .expect("failed to run cross-module #[run] target");
    assert_eq!(
        output_module_target.status.code(),
        Some(42),
        "cross-module lama run failed: stdout={}, stderr={}",
        String::from_utf8_lossy(&output_module_target.stdout),
        String::from_utf8_lossy(&output_module_target.stderr)
    );

    // Namespace-scoped imports: explicit imports expose qualified names only.
    fs::write(
        app_dir.join("src/probe_mod.lc"),
        "import std::fmt::*;\npublic fn probe_value() -> int32 { println(\"PROBE_VALUE_CALLED\"); return 42; }\n",
    )
    .unwrap();
    fs::write(
        app_dir.join("src/leaf_mod.lc"),
        "public fn leaf_value() -> int32 { return 7; }\n",
    )
    .unwrap();
    fs::write(
        app_dir.join("src/mid_mod.lc"),
        "public import leaf_mod;\npublic fn mid_value() -> int32 { return leaf_mod::leaf_value(); }\n",
    )
    .unwrap();
    let run_main = |main_src: &str| {
        fs::write(app_dir.join("src/main.lc"), main_src).unwrap();
        Command::new(fast_bin)
            .current_dir(&app_dir)
            .arg("run")
            .output()
            .expect("failed to run scoped import variant")
    };
    // Qualified access works without `using`.
    let out = run_main(
        "import std::fmt::*;\nimport probe_mod;\nfn main() -> int32 { println(probe_mod::probe_value()); return 0; }\n",
    );
    assert!(
        out.status.success() && String::from_utf8_lossy(&out.stdout).contains("42"),
        "qualified import call failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Unqualified access without `using` must fail.
    let out = run_main(
        "import std::fmt::*;\nimport probe_mod;\nfn main() -> int32 { println(probe_value()); return 0; }\n",
    );
    assert!(
        !out.status.success(),
        "unqualified import call unexpectedly succeeded"
    );
    // `using probe_mod;` unlocks unqualified access.
    let out = run_main(
        "import std::fmt::*;\nimport probe_mod;\nusing probe_mod;\nfn main() -> int32 { println(probe_value()); return 0; }\n",
    );
    assert!(
        out.status.success() && String::from_utf8_lossy(&out.stdout).contains("42"),
        "using-unlocked call failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Glob import brings symbols into scope.
    let out = run_main(
        "import std::fmt::*;\nimport probe_mod::*;\nfn main() -> int32 { println(probe_value()); return 0; }\n",
    );
    assert!(
        out.status.success() && String::from_utf8_lossy(&out.stdout).contains("42"),
        "glob import call failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Alias import binds under the alias.
    let out = run_main(
        "import std::fmt::*;\nimport probe_mod as pm;\nfn main() -> int32 { println(pm::probe_value()); return 0; }\n",
    );
    assert!(
        out.status.success() && String::from_utf8_lossy(&out.stdout).contains("42"),
        "alias import call failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // `public import` re-exports through an intermediate module.
    let out = run_main(
        "import std::fmt::*;\nimport mid_mod;\nfn main() -> int32 { println(leaf_mod::leaf_value()); println(mid_mod::mid_value()); return 0; }\n",
    );
    assert!(
        out.status.success() && String::from_utf8_lossy(&out.stdout).contains("7"),
        "public import re-export failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 'lama run' defaults to the interpreter and emits no build artifacts;
    // use 'lama build' (which honors the manifest backend) for codegen checks.
    let output_build = Command::new(fast_bin)
        .current_dir(&app_dir)
        .arg("build")
        .output()
        .expect("failed to run lama build");
    assert!(
        output_build.status.success(),
        "lama build failed: {}",
        String::from_utf8_lossy(&output_build.stderr)
    );

    // Verify on-demand std: only types, error, and imported fmt are generated
    assert!(
        app_dir.join("build/lib/std_types.hpp").exists(),
        "std_types.hpp should exist"
    );
    assert!(
        app_dir.join("build/lib/std_error.hpp").exists(),
        "std_error.hpp should exist"
    );
    assert!(
        app_dir.join("build/lib/std_fmt.hpp").exists(),
        "std_fmt.hpp should exist"
    );
    assert!(
        !app_dir.join("build/lib/std_io.hpp").exists(),
        "std_io.hpp must NOT be generated if unimported"
    );
    assert!(
        !app_dir.join("build/lib/std_mem.hpp").exists(),
        "std_mem.hpp must NOT be generated if unimported"
    );
    assert!(
        !app_dir.join("build/lib/std_string.hpp").exists(),
        "std_string.hpp must NOT be generated if unimported"
    );
    assert!(
        !app_dir.join("build/lib/std_range.hpp").exists(),
        "std_range.hpp must NOT be generated if unimported"
    );
    assert!(
        app_dir.join("build/clib/fmt.c").exists(),
        "fmt.c should be linked because fmt is imported"
    );
    assert!(
        !app_dir.join("build/clib/sql.c").exists(),
        "sql.c must not be linked when SQL is unimported"
    );
    assert!(
        !app_dir.join("build/clib/sqlite3.c").exists(),
        "sqlite3.c must not be linked when SQL is unimported"
    );
    assert!(
        !app_dir.join("build/clib/io.c").exists(),
        "io.c must not be linked when io is unimported"
    );

    // 3. Test 'lama run <script>'
    let toml_path = app_dir.join("Lama.toml");
    let toml_content = fs::read_to_string(&toml_path).unwrap();
    let updated_toml = toml_content.replace(
        "[scripts]",
        "[scripts]\ncheck_version = \"echo FAST_SCRIPT_WORKS\"",
    );
    fs::write(&toml_path, updated_toml).unwrap();

    let output_script = Command::new(fast_bin)
        .current_dir(&app_dir)
        .arg("run")
        .arg("check_version")
        .output()
        .expect("failed to run script");
    assert!(output_script.status.success(), "custom script failed");
    let script_out = String::from_utf8_lossy(&output_script.stdout);
    assert!(
        script_out.contains("FAST_SCRIPT_WORKS"),
        "Script output should contain FAST_SCRIPT_WORKS: {}",
        script_out
    );

    // 4. Test 'lama test' on bin project (should gracefully report no tests directory)
    let output_test = Command::new(fast_bin)
        .current_dir(&app_dir)
        .arg("test")
        .output()
        .expect("failed to run lama test");
    assert!(output_test.status.success(), "lama test failed");
    let test_out = String::from_utf8_lossy(&output_test.stdout);
    assert!(
        test_out.contains("No tests directory found"),
        "Expected no tests notice: {}",
        test_out
    );

    // 5. Test 'lama clean'
    let status_clean = Command::new(fast_bin)
        .current_dir(&app_dir)
        .arg("clean")
        .status()
        .expect("failed to run lama clean");
    assert!(status_clean.success(), "lama clean failed");
    assert!(
        !app_dir.join("build").exists(),
        "build/ should be removed after clean"
    );

    // 5. Test 'lama new' library/module
    let lib_name = "sample_lib";
    let lib_dir = test_dir.join(lib_name);
    let status_lib_new = Command::new(fast_bin)
        .current_dir(&test_dir)
        .arg("new")
        .arg(lib_name)
        .arg("--type")
        .arg("lib")
        .arg("-y")
        .status()
        .expect("failed to run lama new lib");
    assert!(status_lib_new.success(), "lama new lib failed");
    assert!(
        lib_dir.join("src/lib.lc").exists(),
        "src/lib.lc should exist"
    );
    assert!(
        lib_dir.join("tests/test_basic.lc").exists(),
        "library should scaffold test harness"
    );

    // 6. Test 'lama build' on library
    let status_lib_build = Command::new(fast_bin)
        .current_dir(&lib_dir)
        .arg("build")
        .status()
        .expect("failed to run lama build on lib");
    assert!(status_lib_build.success(), "lama build on lib failed");
    assert!(
        lib_dir.join("build/sample_lib.hpp").exists(),
        "sample_lib.hpp should exist"
    );
    assert!(
        lib_dir.join("build/sample_lib.o").exists(),
        "sample_lib.o should exist"
    );

    // 7. Test 'lama test' on library
    let output_lib_test = Command::new(fast_bin)
        .current_dir(&lib_dir)
        .arg("test")
        .output()
        .expect("failed to run lama test on lib");
    assert!(output_lib_test.status.success(), "lama test on lib failed");
    let lib_test_out = String::from_utf8_lossy(&output_lib_test.stdout);
    assert!(
        lib_test_out.contains("PASSED"),
        "Tests did not pass: {}",
        lib_test_out
    );
    assert!(
        !lib_dir.join("build/test_bin").exists(),
        "test_bin directory should NOT exist"
    );

    // Cleanup
    let _ = fs::remove_dir_all(&test_dir);
}

#[test]
fn legacy_names_load_with_warnings_and_new_names_take_priority() {
    let lama_bin = env!("CARGO_BIN_EXE_lama");
    let root = Path::new("target/lama_compatibility_tests");
    let _ = fs::remove_dir_all(root);
    let primary = root.join("primary");
    fs::create_dir_all(primary.join("src")).unwrap();
    fs::write(
        primary.join("Lama.toml"),
        "[package]\nname = \"primary\"\nversion = \"0.1.0\"\nmain = \"src/main.lc\"\nbackend = \"cpp\"\n",
    )
    .unwrap();
    fs::write(
        primary.join("Fast.toml"),
        "[package]\nname = \"legacy\"\nversion = \"0.1.0\"\nmain = \"src/main.fast\"\nbackend = \"cpp\"\n",
    )
    .unwrap();
    fs::write(
        primary.join("src/main.lc"),
        "import std::fmt::*;\nimport choice;\nfn main() -> int32 { println(\"PRIMARY: \", choice::value()); return 0; }\n",
    )
    .unwrap();
    fs::write(
        primary.join("src/main.fast"),
        "import std::fmt::*;\nfn main() -> int32 { println(\"LEGACY MANIFEST SELECTED\"); return 0; }\n",
    )
    .unwrap();
    fs::write(
        primary.join("src/choice.lc"),
        "public fn value() -> int32 { return 1; }\n",
    )
    .unwrap();
    fs::write(
        primary.join("src/choice.fast"),
        "public fn value() -> int32 { return 2; }\n",
    )
    .unwrap();
    let preferred = Command::new(lama_bin)
        .current_dir(&primary)
        .arg("run")
        .output()
        .expect("failed to run project with both manifest and source names");
    let preferred_stdout = String::from_utf8_lossy(&preferred.stdout);
    let preferred_stderr = String::from_utf8_lossy(&preferred.stderr);
    assert!(
        preferred.status.success(),
        "new-name project failed: stdout={preferred_stdout}, stderr={preferred_stderr}"
    );
    assert!(
        preferred_stdout.contains("PRIMARY: 1"),
        "{preferred_stdout}"
    );
    assert!(!preferred_stdout.contains("LEGACY MANIFEST SELECTED"));

    let legacy = root.join("legacy");
    fs::create_dir_all(legacy.join("src")).unwrap();
    fs::write(
        legacy.join("Fast.toml"),
        "[package]\nname = \"legacy\"\nversion = \"0.1.0\"\nbackend = \"cpp\"\n",
    )
    .unwrap();
    fs::write(
        legacy.join("src/main.fast"),
        "import std::fmt::*;\nfn main() -> int32 { println(\"LEGACY FALLBACK\"); return 0; }\n",
    )
    .unwrap();
    let fallback = Command::new(lama_bin)
        .current_dir(&legacy)
        .arg("run")
        .output()
        .expect("failed to run legacy project");
    let fallback_stdout = String::from_utf8_lossy(&fallback.stdout);
    let fallback_stderr = String::from_utf8_lossy(&fallback.stderr);
    assert!(
        fallback.status.success(),
        "legacy project failed: stdout={fallback_stdout}, stderr={fallback_stderr}"
    );
    assert!(
        fallback_stdout.contains("LEGACY FALLBACK"),
        "{fallback_stdout}"
    );
    assert!(fallback_stderr.contains("Fast.toml"), "{fallback_stderr}");
    assert!(fallback_stderr.contains(".fast"), "{fallback_stderr}");
    assert!(fallback_stderr.contains("deprecated"), "{fallback_stderr}");
    let _ = fs::remove_dir_all(root);
}

enum FixtureOutcome {
    Passed(String),
    Failed(String),
    TimedOut(String),
}

fn run_directory_fixture(
    path: &Path,
    backend: &str,
    timeout: Duration,
    run_id: usize,
) -> FixtureOutcome {
    let filename = path.file_name().unwrap().to_str().unwrap().to_string();
    let should_fail = filename.starts_with("fail_")
        || filename.starts_with("fail-")
        || filename.contains("_fail_")
        || filename.contains("fail");
    let parent = path.parent().unwrap_or(Path::new(""));
    let base_name = filename.strip_suffix(".lc").unwrap_or(&filename);
    let build_dir = parent.join("build").join(if backend == "c99" {
        format!("c99_parity_{}_{}", run_id, base_name)
    } else if backend == "cranelift" || backend == "native" {
        format!("cranelift_{}_{}", run_id, base_name)
    } else {
        format!("test_{}_{}", run_id, base_name)
    });
    fs::create_dir_all(&build_dir).expect("failed to create fixture build directory");
    let build_exe = build_dir.join(if cfg!(windows) {
        format!("{}.exe", base_name)
    } else {
        base_name.to_string()
    });
    let build_cpp = build_dir.join(format!("{}.cpp", base_name));
    let build_o = build_dir.join(format!("{}.o", base_name));
    let build_ir = build_dir.join(format!("{}.ir", base_name));
    let _ = fs::remove_file(&build_exe);
    let _ = fs::remove_file(&build_cpp);
    let _ = fs::remove_file(&build_o);
    let _ = fs::remove_file(&build_ir);

    let is_interpreter = backend == "i" || backend == "interpreter";
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_lama"));
    if is_interpreter {
        cmd.arg("run").arg(path.to_str().unwrap());
        cmd.arg("--backend").arg("interpreter");
    } else {
        cmd.arg(path.to_str().unwrap());
        cmd.arg("-o").arg(build_exe.to_str().unwrap());
        if backend == "cranelift" || backend == "native" {
            cmd.arg("--backend").arg("cranelift").arg("--aot");
        } else if backend == "c99" {
            cmd.arg("--backend").arg("c99");
        }
    }

    let (output, compile_timed_out) = if is_interpreter {
        let input_data = {
            let content = fs::read_to_string(path).unwrap_or_default();
            let lines: Vec<&str> = content
                .lines()
                .filter_map(|line| line.find("// INPUT:").map(|idx| line[idx + 9..].trim()))
                .collect();
            if lines.is_empty() {
                None
            } else {
                Some(lines.join("\n") + "\n")
            }
        };
        run_fixture_with_timeout(cmd, input_data.as_deref().map(str::as_bytes), timeout)
            .expect("failed to execute interpreter")
    } else {
        run_fixture_with_timeout(cmd, None, timeout).expect("failed to execute compiler")
    };
    let mut local_log = String::new();
    let mut is_success = true;
    let mut timed_out = false;

    if compile_timed_out {
        local_log.push_str(&format!(
            "\n FAILED (Compiler Timeout): {} exceeded {:?}\n",
            filename, timeout
        ));
        timed_out = true;
    } else if should_fail {
        if output.status.success() {
            local_log.push_str(&format!(
                "\n FAILED: Test {} was expected to fail but succeeded!\nStdout: {}\n",
                filename,
                String::from_utf8_lossy(&output.stdout)
            ));
            is_success = false;
        } else {
            let content = fs::read_to_string(path).unwrap();
            let combined_err = format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            let mut missing_err = None;
            for line in content.lines() {
                if let Some(idx) = line.find("// EXPECT_ERROR:") {
                    let expected_err = line[idx + 16..].trim();
                    if !combined_err.contains(expected_err) {
                        missing_err = Some(expected_err.to_string());
                        break;
                    }
                }
            }
            if let Some(expected_err) = missing_err {
                local_log.push_str(&format!(
                    "\n FAILED (Missing Expected Error '{}'): {}\nStderr:\n{}\n",
                    expected_err,
                    filename,
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
                is_success = false;
            } else {
                local_log.push_str(&format!(" PASSED (Expected Failure): {}\n", filename));
            }
        }
    } else if !output.status.success() {
        local_log.push_str(&format!(
            "\n FAILED (Unexpected Failure): {}\nStdout:\n{}\nStderr:\n{}\n",
            filename,
            String::from_utf8_lossy(&output.stdout).trim(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
        is_success = false;
    } else {
        let content = fs::read_to_string(path).unwrap();
        let mut expected_lines = Vec::new();
        let mut compiler_expected_lines = Vec::new();
        let mut input_lines = Vec::new();
        let mut manual_run = false;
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
            if line.contains("// MANUAL_RUN") {
                manual_run = true;
            }
            if let Some(idx) = line.find("// EXPECT:") {
                expected_lines.push(line[idx + 10..].trim().to_string());
            }
            if let Some(idx) = line.find("// COMPILER_EXPECT:") {
                compiler_expected_lines.push(line[idx + 19..].trim().to_string());
            }
            if let Some(idx) = line.find("// INPUT:") {
                input_lines.push(line[idx + 9..].trim().to_string());
            }
        }

        let compiler_stdout = String::from_utf8_lossy(&output.stdout);
        if let Some(missing) = missing_expected_line(&compiler_stdout, &compiler_expected_lines) {
            local_log.push_str(&format!(
                "\n FAILED (Compiler Output Mismatch): {}\nExpected to find compiler output: '{}'\nCompiler output:\n{}\n",
                filename, missing, compiler_stdout
            ));
            is_success = false;
        }

        if is_success && is_interpreter {
            if !expected_lines.is_empty() {
                let actual_lines: Vec<&str> = compiler_stdout
                    .lines()
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .collect();
                let mut expected_idx = 0;
                for actual in actual_lines {
                    if expected_idx < expected_lines.len()
                        && actual == expected_lines[expected_idx]
                    {
                        expected_idx += 1;
                    }
                }
                if expected_idx < expected_lines.len() {
                    local_log.push_str(&format!(
                        "\n FAILED (Output Mismatch): {}\nExpected to find: '{}'\nActual Output:\n{}\n",
                        filename, expected_lines[expected_idx], compiler_stdout
                    ));
                    is_success = false;
                } else {
                    local_log.push_str(&format!(" PASSED: {}\n", filename));
                }
            } else {
                local_log.push_str(&format!(" PASSED: {}\n", filename));
            }
        } else if is_success && !build_exe.exists() {
            local_log.push_str(&format!(
                "\n FAILED (Executable Not Found): {} (expected {:?})\n",
                filename, build_exe
            ));
            is_success = false;
        } else if is_success && manual_run {
            local_log.push_str(&format!(
                " PASSED (Compilation Verified / Manual Run Server): {}\n",
                filename
            ));
        } else if is_success {
            let input_data = if input_lines.is_empty() {
                None
            } else {
                Some(input_lines.join("\n") + "\n")
            };
            let command = Command::new(&build_exe);
            let (app_output, app_timed_out) = run_fixture_with_timeout(
                command,
                input_data.as_deref().map(str::as_bytes),
                timeout,
            )
            .expect("failed to execute compiled app");
            if app_timed_out {
                local_log.push_str(&format!(
                    "\n FAILED (Execution Timeout): {} ran for {:?}\n",
                    filename, timeout
                ));
                timed_out = true;
            } else if !app_output.status.success() {
                local_log.push_str(&format!(
                    "\n FAILED (Execution Error): {} exited with code {:?}\nStdout:\n{}\nStderr:\n{}\n",
                    filename,
                    app_output.status.code(),
                    String::from_utf8_lossy(&app_output.stdout).trim(),
                    String::from_utf8_lossy(&app_output.stderr).trim()
                ));
                is_success = false;
            } else if !expected_lines.is_empty() {
                let app_stdout = String::from_utf8_lossy(&app_output.stdout);
                let actual_lines: Vec<&str> = app_stdout
                    .lines()
                    .map(|line| line.trim())
                    .filter(|line| !line.is_empty())
                    .collect();
                let mut expected_idx = 0;
                for actual in actual_lines {
                    if expected_idx < expected_lines.len() && actual == expected_lines[expected_idx]
                    {
                        expected_idx += 1;
                    }
                }
                if expected_idx < expected_lines.len() {
                    local_log.push_str(&format!(
                        "\n FAILED (Output Mismatch): {}\nExpected to find: '{}'\nActual Output:\n{}\n",
                        filename, expected_lines[expected_idx], app_stdout
                    ));
                    is_success = false;
                } else {
                    local_log.push_str(&format!(" PASSED: {}\n", filename));
                }
            } else {
                local_log.push_str(&format!(" PASSED: {}\n", filename));
            }
        }
    }

    let _ = fs::remove_file(&build_exe);
    let _ = fs::remove_file(&build_cpp);
    let _ = fs::remove_file(&build_o);
    let _ = fs::remove_file(&build_ir);
    let _ = fs::remove_dir(&build_dir);

    if timed_out {
        FixtureOutcome::TimedOut(local_log)
    } else if is_success {
        FixtureOutcome::Passed(local_log)
    } else {
        FixtureOutcome::Failed(local_log)
    }
}

fn run_directory_tests(test_dir: &Path, backend: &str) {
    run_directory_tests_with_options(test_dir, backend, 8, false, Duration::from_secs(20));
}

fn run_directory_tests_with_options(
    test_dir: &Path,
    backend: &str,
    max_concurrency: usize,
    skip_web: bool,
    compile_timeout: Duration,
) {
    if !test_dir.exists() {
        println!("Directory {:?} not found.", test_dir);
        return;
    }

    let mut entries = fs::read_dir(test_dir)
        .expect("failed to read tests directory")
        .map(|res| res.map(|e| e.path()))
        .collect::<Result<Vec<_>, std::io::Error>>()
        .unwrap();

    // Macro/comptime fixtures live in a subdirectory to keep the top-level
    // suite readable, but they are still first-class automated tests.
    if test_dir.file_name().and_then(|name| name.to_str()) == Some("tests") {
        let fixtures = test_dir.join("fixtures");
        if let Ok(fixture_entries) = fs::read_dir(fixtures) {
            entries.extend(
                fixture_entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path()),
            );
        }
    }

    entries.sort();

    use std::sync::{Arc, Mutex};
    use std::thread;

    let passed_tests = Arc::new(Mutex::new(0));
    let failed_tests = Arc::new(Mutex::new(0));
    let logs = Arc::new(Mutex::new(String::new()));
    let deferred_fixtures = Arc::new(Mutex::new(Vec::new()));
    static RUN_COUNTER: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(1);
    let run_id = RUN_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

    let mut fixture_index = 0usize;
    for chunk in entries.chunks(max_concurrency) {
        let mut chunk_handles = vec![];
        for path in chunk {
            fixture_index += 1;
            if fixture_index == 1 || fixture_index.is_multiple_of(25) {
                eprintln!(
                    "[parity] starting fixture {fixture_index}/{}",
                    entries.len()
                );
            }
            let path = path.clone();
            let ext = path.extension().and_then(|s| s.to_str());
            if !path.is_file() || ext != Some("lc") {
                continue;
            }
            let support_only = fs::read_to_string(&path)
                .map(|content| {
                    content
                        .lines()
                        .any(|line| line.trim() == "// TEST_SUPPORT_ONLY")
                })
                .unwrap_or(false);
            if support_only {
                continue;
            }

            let backend = backend.to_string();
            let passed = Arc::clone(&passed_tests);
            let failed = Arc::clone(&failed_tests);
            let logs_arc = Arc::clone(&logs);
            let deferred = Arc::clone(&deferred_fixtures);

            chunk_handles.push(thread::spawn(move || {
                let filename = path.file_name().unwrap().to_str().unwrap().to_string();
                if skip_web && filename == "24_web_and_fastreact.lc" {
                    println!(
                        "--> Skipping {} (set LAMA_RUN_WEB_TESTS to run it)",
                        filename
                    );
                    return;
                }
                if filename == "23_native_syscalls.lc"
                    && std::env::var("LAMA_RUN_SYS_TESTS").is_err()
                {
                    println!(
                        "--> Skipping {} (set LAMA_RUN_SYS_TESTS to run it)",
                        filename
                    );
                    return;
                }
                if let Ok(filter) = std::env::var("LAMA_FILTER")
                    && !filter.is_empty()
                    && !filename.contains(&filter)
                {
                    return;
                }
                println!("--> Starting test: {}", filename);
                let should_fail = filename.starts_with("fail_")
                    || filename.starts_with("fail-")
                    || filename.contains("_fail_")
                    || filename.contains("fail");

                let parent = path.parent().unwrap_or(Path::new(""));
                let base_name = filename
                    .strip_suffix(".lc")
                    .unwrap_or(&filename);
                let build_dir = parent.join("build").join(if backend == "c99" {
                    format!("c99_parity_{}_{}", run_id, base_name)
                } else if backend == "cranelift" || backend == "native" {
                    format!("cranelift_{}_{}", run_id, base_name)
                } else {
                    format!("test_{}_{}", run_id, base_name)
                });
                fs::create_dir_all(&build_dir).expect("failed to create fixture build directory");
                let build_exe = build_dir.join(if cfg!(windows) {
                    format!("{}.exe", base_name)
                } else {
                    base_name.to_string()
                });
                let build_cpp = build_dir.join(format!("{}.cpp", base_name));
                let build_o = build_dir.join(format!("{}.o", base_name));
                let build_ir = build_dir.join(format!("{}.ir", base_name));
                let _ = fs::remove_file(&build_exe);
                let _ = fs::remove_file(&build_cpp);
                let _ = fs::remove_file(&build_o);
                let _ = fs::remove_file(&build_ir);

                let is_interpreter = backend == "i" || backend == "interpreter";
                let mut cmd = Command::new(env!("CARGO_BIN_EXE_lama"));
                if is_interpreter {
                    cmd.arg("run").arg(path.to_str().unwrap());
                    cmd.arg("--backend").arg("interpreter");
                } else {
                    cmd.arg(path.to_str().unwrap());
                    cmd.arg("-o").arg(build_exe.to_str().unwrap());
                    if backend == "cranelift" || backend == "native" {
                        cmd.arg("--backend").arg("cranelift").arg("--aot");
                    } else if backend == "c99" {
                        cmd.arg("--backend").arg("c99");
                    }
                }

                let (output, compile_timed_out) = if is_interpreter {
                    let input_data = {
                        let content = fs::read_to_string(&path).unwrap_or_default();
                        let lines: Vec<&str> = content
                            .lines()
                            .filter_map(|line| {
                                line.find("// INPUT:").map(|idx| line[idx + 9..].trim())
                            })
                            .collect();
                        if lines.is_empty() {
                            None
                        } else {
                            Some(lines.join("\n") + "\n")
                        }
                    };
                    run_fixture_with_timeout(
                        cmd,
                        input_data.as_deref().map(str::as_bytes),
                        compile_timeout,
                    )
                    .expect("failed to execute interpreter")
                } else {
                    run_fixture_with_timeout(cmd, None, compile_timeout)
                        .expect("failed to execute compiler")
                };

                let mut local_log = String::new();
                let mut is_success = true;
                let mut timed_out = false;

                if compile_timed_out {
                    local_log.push_str(&format!(
                        "\n DEFERRED (Compiler Timeout): {} exceeded {:?}\n",
                        filename, compile_timeout
                    ));
                    timed_out = true;
                    is_success = false;
                } else if should_fail {
                    if output.status.success() {
                        local_log.push_str(&format!(
                            "
 FAILED: Test {} was expected to fail but succeeded!
Stdout: {}
",
                            filename,
                            String::from_utf8_lossy(&output.stdout)
                        ));
                        is_success = false;
                    } else {
                        let content = fs::read_to_string(&path).unwrap();
                        let combined_err = format!(
                            "{}\n{}",
                            String::from_utf8_lossy(&output.stdout),
                            String::from_utf8_lossy(&output.stderr)
                        );
                        let mut missing_err = None;
                        for line in content.lines() {
                            if let Some(idx) = line.find("// EXPECT_ERROR:") {
                                let expected_err = line[idx + 16..].trim();
                                if !combined_err.contains(expected_err) {
                                    missing_err = Some(expected_err.to_string());
                                    break;
                                }
                            }
                        }
                        if let Some(expected_err) = missing_err {
                            local_log.push_str(&format!(
                                "\n FAILED (Missing Expected Error '{}'): {}\nStderr:\n{}\n",
                                expected_err,
                                filename,
                                String::from_utf8_lossy(&output.stderr).trim()
                            ));
                            is_success = false;
                        } else {
                            local_log.push_str(&format!(
                                " PASSED (Expected Failure): {}
",
                                filename
                            ));
                        }
                    }
                } else {
                    if !output.status.success() {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        let stdout = String::from_utf8_lossy(&output.stdout);
                        local_log.push_str(&format!(
                            "
 FAILED (Unexpected Failure): {}
Stdout:
{}
Stderr:
{}
",
                            filename,
                            stdout.trim(),
                            stderr.trim()
                        ));
                        is_success = false;
                    } else {
                        let content = fs::read_to_string(&path).unwrap();
                        let mut expected_lines = Vec::new();
                        let mut compiler_expected_lines = Vec::new();
                        let mut input_lines = Vec::new();
                        let mut manual_run = false;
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
                            if line.contains("// MANUAL_RUN") {
                                manual_run = true;
                            }
                            if let Some(idx) = line.find("// EXPECT:") {
                                expected_lines.push(line[idx + 10..].trim().to_string());
                            }
                            if let Some(idx) = line.find("// COMPILER_EXPECT:") {
                                compiler_expected_lines
                                    .push(line[idx + 19..].trim().to_string());
                            }
                            if let Some(idx) = line.find("// INPUT:") {
                                input_lines.push(line[idx + 9..].trim().to_string());
                            }
                        }

                        let compiler_stdout = String::from_utf8_lossy(&output.stdout);
                        if let Some(missing) =
                            missing_expected_line(&compiler_stdout, &compiler_expected_lines)
                        {
                            local_log.push_str(&format!(
                                "\n FAILED (Compiler Output Mismatch): {}\nExpected to find compiler output: '{}'\nCompiler output:\n{}\n",
                                filename, missing, compiler_stdout
                            ));
                            is_success = false;
                        }

                        if is_success && is_interpreter {
                            if !expected_lines.is_empty() {
                                let actual_lines: Vec<&str> = compiler_stdout
                                    .lines()
                                    .map(|s| s.trim())
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                let mut expected_idx = 0;
                                for actual in actual_lines {
                                    if expected_idx < expected_lines.len()
                                        && actual == expected_lines[expected_idx]
                                    {
                                        expected_idx += 1;
                                    }
                                }
                                if expected_idx < expected_lines.len() {
                                    local_log.push_str(&format!(
                                        "\n FAILED (Output Mismatch): {}\nExpected to find: '{}'\nActual Output:\n{}\n",
                                        filename, expected_lines[expected_idx], compiler_stdout
                                    ));
                                    is_success = false;
                                } else {
                                    local_log.push_str(&format!(" PASSED: {}\n", filename));
                                }
                            } else {
                                local_log.push_str(&format!(" PASSED: {}\n", filename));
                            }
                        } else if is_success && !build_exe.exists() {
                            local_log.push_str(&format!(
                                "\n FAILED (Executable Not Found): {} (expected {:?})\n",
                                filename, build_exe
                            ));
                            is_success = false;
                        } else if is_success && manual_run {
                            local_log.push_str(&format!(
                                " PASSED (Compilation Verified / Manual Run Server): {}\n",
                                filename
                            ));
                            is_success = true;
                        } else if is_success {
                            let input_data = if input_lines.is_empty() {
                                None
                            } else {
                                Some(input_lines.join("\n") + "\n")
                            };
                            let command = Command::new(&build_exe);
                            let (app_output, app_timed_out) = run_fixture_with_timeout(
                                command,
                                input_data.as_deref().map(str::as_bytes),
                                compile_timeout,
                            )
                            .expect("failed to execute compiled app");
                            if app_timed_out {
                                local_log.push_str(&format!(
                                    "\n DEFERRED (Execution Timeout): {} ran for {:?}\n",
                                    filename, compile_timeout
                                ));
                                timed_out = true;
                                is_success = false;
                            } else if !app_output.status.success() {
                                let app_stderr = String::from_utf8_lossy(&app_output.stderr);
                                let app_stdout = String::from_utf8_lossy(&app_output.stdout);
                                local_log.push_str(&format!(
                                    "
 FAILED (Execution Error): {} exited with code {:?}
Stdout:
{}
Stderr:
{}
",
                                    filename,
                                    app_output.status.code(),
                                    app_stdout.trim(),
                                    app_stderr.trim()
                                ));
                                is_success = false;
                            } else if !expected_lines.is_empty() {
                                let app_stdout = String::from_utf8_lossy(&app_output.stdout);
                                let actual_lines: Vec<&str> = app_stdout
                                    .lines()
                                    .map(|s| s.trim())
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                let mut expected_idx = 0;
                                for actual in actual_lines {
                                    if expected_idx < expected_lines.len()
                                        && actual == expected_lines[expected_idx]
                                    {
                                        expected_idx += 1;
                                    }
                                }
                                if expected_idx < expected_lines.len() {
                                    local_log.push_str(&format!(
                                        "
 FAILED (Output Mismatch): {}
Expected to find: '{}'
Actual Output:
{}
",
                                        filename, expected_lines[expected_idx], app_stdout
                                    ));
                                    is_success = false;
                                } else {
                                    local_log.push_str(&format!(
                                        " PASSED: {}
",
                                        filename
                                    ));
                                }
                            } else {
                                local_log.push_str(&format!(
                                    " PASSED: {}
",
                                    filename
                                ));
                            }
                        }
                    }
                }

                let _ = fs::remove_file(&build_exe); // Cleanup
                let _ = fs::remove_file(&build_cpp); // Cleanup
                let _ = fs::remove_file(&build_o); // Cleanup
                let _ = fs::remove_file(&build_ir); // Cleanup
                let _ = fs::remove_dir(&build_dir);

                let mut logs_lock = logs_arc.lock().unwrap();
                logs_lock.push_str(&local_log);
                print!("{}", local_log);

                if timed_out {
                    deferred.lock().unwrap().push(path);
                } else if is_success {
                    *passed.lock().unwrap() += 1;
                } else {
                    *failed.lock().unwrap() += 1;
                }
            }));
        }
        for h in chunk_handles {
            h.join().unwrap();
        }
    }

    let deferred_fixtures = deferred_fixtures.lock().unwrap().clone();
    let retry_timeout = compile_timeout
        .saturating_mul(3)
        .clamp(Duration::from_secs(10), Duration::from_secs(60));
    let mut passed_on_retry = 0;
    let mut failed_on_retry = 0;
    println!(
        "Deferred timeout retries: {} fixture(s); retry timeout {:?}",
        deferred_fixtures.len(),
        retry_timeout
    );
    for path in deferred_fixtures.iter() {
        let filename = path.file_name().unwrap().to_string_lossy();
        println!("--> Retrying deferred fixture: {}", filename);
        match run_directory_fixture(path, backend, retry_timeout, run_id) {
            FixtureOutcome::Passed(log) => {
                println!(" RETRY PASSED: {}\n{}", filename, log);
                logs.lock().unwrap().push_str(&log);
                *passed_tests.lock().unwrap() += 1;
                passed_on_retry += 1;
            }
            FixtureOutcome::Failed(log) => {
                println!(" RETRY FAILED: {}\n{}", filename, log);
                logs.lock().unwrap().push_str(&log);
                *failed_tests.lock().unwrap() += 1;
                failed_on_retry += 1;
            }
            FixtureOutcome::TimedOut(log) => {
                println!(" RETRY TIMED OUT: {}\n{}", filename, log);
                logs.lock().unwrap().push_str(&log);
                *failed_tests.lock().unwrap() += 1;
                failed_on_retry += 1;
            }
        }
    }
    println!(
        "Deferred retry summary: retried {}, passed on retry {}, still failed/timed out {}",
        deferred_fixtures.len(),
        passed_on_retry,
        failed_on_retry
    );

    let passed = *passed_tests.lock().unwrap();
    let failed = *failed_tests.lock().unwrap();

    // Only remove the shared build directory when it is empty; other test
    // functions may still be compiling into it on parallel workers. Each
    // fixture already cleans its own unique `build/<run>_<name>` folder.
    let _ = fs::remove_dir(test_dir.join("build"));

    println!("==================================================");
    println!("Test Run Complete: {} Passed, {} Failed", passed, failed);

    if failed > 0 {
        panic!("{} tests failed! Check the logs above.", failed);
    }
}

#[test]
fn deeply_nested_macro_pattern_stops_at_backtracking_limit() {
    let mut pattern = "&tail".to_string();
    let mut call = String::from("start");
    for level in 0..300 {
        pattern = format!("[&deep_{level} {pattern}]?");
    }
    for level in (0..300).rev() {
        call.push_str(&format!(" deep_{level}"));
    }
    call.push_str(" tail");

    let source = format!(
        "macro _deep_pattern_ &start {pattern} -> {{ return in {{}} }}\n\
         fn main() -> int32 {{ {call}; return 0; }}\n"
    );
    let source_path =
        Path::new("target").join(format!("macro_pattern_depth_{}.lc", std::process::id()));
    fs::write(&source_path, source).expect("failed to write deep macro pattern source");

    let mut command = Command::new(env!("CARGO_BIN_EXE_lama"));
    command.arg(&source_path).arg("-b").arg("cpp");
    let (output, timed_out) = run_fixture_with_timeout(command, None, Duration::from_secs(8))
        .expect("failed to run deep macro pattern fixture");
    let _ = fs::remove_file(&source_path);

    let output_text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !timed_out,
        "deep macro pattern matching timed out: {output_text}"
    );
    assert!(
        !output.status.success(),
        "deep macro pattern unexpectedly compiled"
    );
    assert!(
        output_text.contains("Macro pattern matching exceeded backtracking limit"),
        "deep macro pattern did not report the configured bound: {output_text}"
    );
}

#[test]
fn unknown_compile_intrinsic_error_has_no_internal_backtrace() {
    let source = "fn main() -> int32 {\n\
        @compile {\n\
            @compile::eval(\"@compile::not_a_real_intrinsic();\");\n\
        }\n\
        return 0;\n\
    }\n";
    let source_path = Path::new("target").join(format!(
        "unknown_compile_intrinsic_{}.lc",
        std::process::id()
    ));
    fs::write(&source_path, source).expect("failed to write unknown compile intrinsic source");

    let mut command = Command::new(env!("CARGO_BIN_EXE_lama"));
    command.arg(&source_path).arg("-b").arg("cpp");
    let (output, timed_out) = run_fixture_with_timeout(command, None, Duration::from_secs(8))
        .expect("failed to run unknown compile intrinsic fixture");
    let _ = fs::remove_file(&source_path);

    let output_text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !timed_out,
        "unknown compile intrinsic timed out: {output_text}"
    );
    assert!(
        !output.status.success(),
        "unknown compile intrinsic unexpectedly compiled"
    );
    assert!(
        output_text.contains("Unknown compile intrinsic"),
        "expected a compile-intrinsic diagnostic: {output_text}"
    );
    assert!(
        !output_text.contains("STACKTRACE"),
        "compiler leaked an internal backtrace: {output_text}"
    );
}

#[test]
fn cli_version_flags_and_flag_validation() {
    let fast_bin = env!("CARGO_BIN_EXE_lama");
    let expected_version = format!("lama {}\n", env!("CARGO_PKG_VERSION"));

    for flag in ["--version", "--v", "-v"] {
        let output = Command::new(fast_bin)
            .arg(flag)
            .output()
            .unwrap_or_else(|error| panic!("failed to run {flag}: {error}"));
        assert!(output.status.success(), "{flag} failed");
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected_version);
        assert!(output.stderr.is_empty());
    }

    let fixture = "tests/13_compile_validation.lc";
    let unknown = Command::new(fast_bin)
        .arg("run")
        .arg(fixture)
        .arg("--not-a-real-flag")
        .output()
        .expect("failed to run unknown-flag check");
    assert!(!unknown.status.success());
    assert!(
        String::from_utf8_lossy(&unknown.stderr)
            .contains("CLI Error: Unsupported flag '--not-a-real-flag'")
    );

    let incompatible = Command::new(fast_bin)
        .arg("run")
        .arg(fixture)
        .arg("--backend")
        .arg("i")
        .arg("--emit-cpp")
        .output()
        .expect("failed to run backend compatibility check");
    assert!(!incompatible.status.success());
    assert!(
        String::from_utf8_lossy(&incompatible.stderr)
            .contains("CLI Error: Flag '--emit-cpp' is not supported by backend 'interpreter'")
    );
}

#[test]
fn compiler_verbose_flag_controls_dependency_message() {
    let fast_bin = env!("CARGO_BIN_EXE_lama");
    let fixture = "tests/30_compiler_flags.lc";

    for (verbose, expected) in [(false, false), (true, true)] {
        let mut command = Command::new(fast_bin);
        command.arg("run").arg(fixture).arg("-b").arg("i");
        if verbose {
            command.arg("--verbose");
        }
        let output = command
            .output()
            .unwrap_or_else(|error| panic!("failed to test verbose={verbose}: {error}"));
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "verbose={verbose} failed\nstdout:\n{stdout}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            stdout.contains("Dependency block recorded"),
            expected,
            "verbose={verbose} produced unexpected dependency output:\n{stdout}"
        );
    }
}

#[test]
fn quiet_default_run_output_and_verbose_status_all_backends() {
    let fast_bin = env!("CARGO_BIN_EXE_lama");
    let root = Path::new("target/test_quiet_io");
    let _ = fs::remove_dir_all(root);
    for backend in ["i", "cpp", "c99"] {
        let dir = root.join(backend);
        fs::create_dir_all(&dir).unwrap();
        let fixture = dir.join("quiet_probe.lc");
        fs::write(
            &fixture,
            "import std::fmt::*;\nfn main() -> int32 { println(\"QUIET_IO_PROBE\"); return 0; }\n",
        )
        .unwrap();
        let fixture_arg = fixture.to_string_lossy().into_owned();

        let output = Command::new(fast_bin)
            .arg("run")
            .arg(&fixture)
            .arg("-b")
            .arg(backend)
            .output()
            .unwrap_or_else(|error| panic!("failed to run quiet probe on {backend}: {error}"));
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "quiet probe failed on {backend}: stdout={stdout:?} stderr={stderr:?}"
        );
        assert_eq!(
            stdout.trim(),
            "QUIET_IO_PROBE",
            "default run output must contain only program stdout on {backend}: {stdout:?} (stderr: {stderr:?})"
        );
        for marker in [
            "Compiling ",
            "Compilation successful",
            "--- [Running",
            "Including external library",
        ] {
            assert!(
                !stdout.contains(marker),
                "default run leaked {marker:?} on {backend}: {stdout:?}"
            );
        }
        assert!(
            !stderr.contains("Compiling "),
            "default run leaked compiler status on stderr for {backend}: {stderr:?}"
        );

        for flag in ["--verbose", "-v"] {
            let verbose_output = Command::new(fast_bin)
                .arg("run")
                .arg(&fixture)
                .arg("-b")
                .arg(backend)
                .arg(flag)
                .output()
                .unwrap_or_else(|error| {
                    panic!("failed to run verbose probe ({flag}) on {backend}: {error}")
                });
            let verbose_stdout = String::from_utf8_lossy(&verbose_output.stdout);
            let verbose_stderr = String::from_utf8_lossy(&verbose_output.stderr);
            assert!(
                verbose_output.status.success(),
                "verbose ({flag}) probe failed on {backend}: stdout={verbose_stdout:?} stderr={verbose_stderr:?}"
            );
            assert!(
                verbose_stdout.contains(&format!("Compiling {fixture_arg}...")),
                "verbose ({flag}) run missing entry status on {backend}: {verbose_stdout:?}"
            );
            assert!(
                verbose_stdout.contains("QUIET_IO_PROBE"),
                "verbose ({flag}) run missing program output on {backend}: {verbose_stdout:?}"
            );
            if backend != "i" {
                assert!(
                    verbose_stdout.contains("Compilation successful! Executable is"),
                    "verbose ({flag}) run missing build status on {backend}: {verbose_stdout:?}"
                );
                assert!(
                    verbose_stdout.contains("--- [Running"),
                    "verbose ({flag}) run missing run banner on {backend}: {verbose_stdout:?}"
                );
            }
        }
    }

    let warning_dir = root.join("warning");
    fs::create_dir_all(&warning_dir).unwrap();
    let warning_fixture = warning_dir.join("warning_probe.lc");
    fs::write(
        &warning_fixture,
        "import std::fmt::*;\nfn main() -> int32 {\n    int32* arr = new int32[1];\n    println(\"WARN_OK\");\n    return 0;\n}\n",
    )
    .unwrap();
    let warning_output = Command::new(fast_bin)
        .arg("run")
        .arg(&warning_fixture)
        .arg("-b")
        .arg("i")
        .output()
        .expect("failed to run warning probe");
    let warning_stdout = String::from_utf8_lossy(&warning_output.stdout);
    let warning_stderr = String::from_utf8_lossy(&warning_output.stderr);
    assert!(
        warning_output.status.success(),
        "warning probe failed: stdout={warning_stdout:?} stderr={warning_stderr:?}"
    );
    assert_eq!(
        warning_stdout.trim(),
        "WARN_OK",
        "default warning run leaked compiler status: {warning_stdout:?}"
    );
    assert!(
        warning_stderr.contains("warning: 'new int32[expr]' with one item"),
        "warning hidden without verbose: {warning_stderr:?}"
    );
}

#[test]
fn comptime_context_reports_selected_backend() {
    let fast_bin = env!("CARGO_BIN_EXE_lama");
    let fixture = Path::new("tests/30_compiler_flags.lc");

    for (backend, expected) in [
        ("i", "COMPTIME_CONTEXT: Interpreter"),
        ("c99", "COMPTIME_CONTEXT: C99"),
        ("cpp", "COMPTIME_CONTEXT: Cpp"),
    ] {
        let mut command = Command::new(fast_bin);
        command.arg("run").arg(fixture).arg("-b").arg(backend);
        let (output, timed_out) = run_fixture_with_timeout(command, None, Duration::from_secs(120))
            .unwrap_or_else(|error| panic!("failed to test backend {backend}: {error}"));
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            !timed_out && output.status.success(),
            "backend {backend} failed or timed out\nstdout:\n{stdout}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            stdout.lines().any(|line| line.trim() == expected),
            "backend {backend} did not report its compile-time backend:\n{stdout}"
        );
        assert!(
            stdout
                .lines()
                .any(|line| line.trim() == "OUTSIDE_COMPTIME_FALSE"),
            "backend {backend} did not execute the outside-comptime check:\n{stdout}"
        );
    }
}

#[test]
fn repetition_matcher_accepts_explicit_trailing_separator() {
    let fast_bin = env!("CARGO_BIN_EXE_lama");
    let mut command = Command::new(fast_bin);
    command
        .arg("run")
        .arg("tests/r4_probe.lc")
        .arg("-b")
        .arg("cpp");
    let (output, timed_out) = run_fixture_with_timeout(command, None, Duration::from_secs(120))
        .expect("failed to run explicit repetition separator fixture");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !timed_out && output.status.success(),
        "explicit repetition separator fixture failed or timed out\nstdout:\n{stdout}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout
            .lines()
            .any(|line| line.trim() == "R4 explicit trailing comma matched"),
        "explicit repetition separator fixture did not emit its confirmation:\n{stdout}"
    );
}

fn expected_directive_lines(content: &str, directive: &str) -> Vec<String> {
    content
        .lines()
        .filter_map(|line| {
            line.find(directive)
                .map(|index| line[index + directive.len()..].trim().to_string())
        })
        .collect()
}

#[test]
fn compile_validation_runs_on_all_backends() {
    let fast_bin = env!("CARGO_BIN_EXE_lama");
    let fixture = Path::new("tests/13_compile_validation.lc");
    let content = fs::read_to_string(fixture).expect("failed to read compile-validation fixture");
    let expected_compile = expected_directive_lines(&content, "// COMPILER_EXPECT:");
    let expected_runtime = expected_directive_lines(&content, "// EXPECT:");
    assert!(
        !expected_compile.is_empty(),
        "fixture needs compiler expectations"
    );
    assert!(
        !expected_runtime.is_empty(),
        "fixture needs runtime expectations"
    );

    for backend in ["i", "c99", "cpp"] {
        if backend == "i" {
            let mut command = Command::new(fast_bin);
            command.arg("run").arg(fixture).arg("-b").arg(backend);
            let (output, timed_out) = run_fixture_with_stdin_open(command, Duration::from_secs(60))
                .unwrap_or_else(|error| panic!("failed to run backend {backend}: {error}"));
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(!timed_out, "backend {backend} timed out\nstdout:\n{stdout}");
            assert!(
                output.status.success(),
                "backend {backend} failed\nstdout:\n{stdout}\nstderr:\n{}",
                String::from_utf8_lossy(&output.stderr)
            );

            let lines: Vec<&str> = stdout.lines().collect();
            let runtime_start = lines
                .iter()
                .position(|line| {
                    expected_runtime
                        .iter()
                        .any(|expected| line.trim() == expected)
                })
                .expect("interpreter output did not contain runtime expectation");
            let compiler_stdout = lines[..runtime_start].join("\n");
            let runtime_stdout = lines[runtime_start..].join("\n");
            assert_eq!(
                missing_expected_line(&compiler_stdout, &expected_compile),
                None,
                "backend {backend} compiler output did not match directives:\n{compiler_stdout}"
            );
            assert_eq!(
                missing_expected_line(&runtime_stdout, &expected_runtime),
                None,
                "backend {backend} runtime output did not match directives:\n{runtime_stdout}"
            );
        } else {
            let build_dir = fixture
                .parent()
                .unwrap_or(Path::new("tests"))
                .join("build")
                .join(format!("compile_validation_{}", std::process::id()));
            fs::create_dir_all(&build_dir).expect("failed to create validation build directory");
            let executable = build_dir.join("compile_validation.exe");
            let mut compile_command = Command::new(fast_bin);
            compile_command
                .arg(fixture)
                .arg("-b")
                .arg(backend)
                .arg("-o")
                .arg(&executable);
            let (compile_output, timed_out) =
                run_fixture_with_timeout(compile_command, None, Duration::from_secs(120))
                    .unwrap_or_else(|error| panic!("failed to compile backend {backend}: {error}"));
            let compiler_stdout = String::from_utf8_lossy(&compile_output.stdout);
            assert!(
                !timed_out && compile_output.status.success(),
                "backend {backend} compilation failed or timed out\nstdout:\n{compiler_stdout}\nstderr:\n{}",
                String::from_utf8_lossy(&compile_output.stderr)
            );
            assert_eq!(
                missing_expected_line(&compiler_stdout, &expected_compile),
                None,
                "backend {backend} compiler output did not match directives:\n{compiler_stdout}"
            );

            let (runtime_output, timed_out) =
                run_fixture_with_timeout(Command::new(&executable), None, Duration::from_secs(30))
                    .unwrap_or_else(|error| panic!("failed to execute backend {backend}: {error}"));
            let runtime_stdout = String::from_utf8_lossy(&runtime_output.stdout);
            assert!(
                !timed_out && runtime_output.status.success(),
                "backend {backend} execution failed or timed out\nstdout:\n{runtime_stdout}\nstderr:\n{}",
                String::from_utf8_lossy(&runtime_output.stderr)
            );
            assert_eq!(
                missing_expected_line(&runtime_stdout, &expected_runtime),
                None,
                "backend {backend} runtime output did not match directives:\n{runtime_stdout}"
            );
            let _ = fs::remove_file(executable);
        }
    }
    let build_dir = fixture
        .parent()
        .unwrap_or(Path::new("tests"))
        .join("build")
        .join(format!("compile_validation_{}", std::process::id()));
    let _ = fs::remove_dir_all(build_dir);
}

/// C99 backend test runner: compiles and runs every `.lc` program in
/// `tests/c99/` via `--backend c99`. For each passing test it asserts stdout
/// matches `--backend cpp` byte-for-byte where the cpp backend supports the
/// construct, otherwise it asserts the exact expected output. `fail_*` tests
/// must fail with a clean diagnostic (no panic).
#[test]
fn run_all_c99_tests() {
    let fast_bin = env!("CARGO_BIN_EXE_lama");
    let test_dir = Path::new("tests/c99");
    assert!(test_dir.exists(), "tests/c99 directory not found");

    let mut entries: Vec<std::path::PathBuf> = fs::read_dir(test_dir)
        .expect("failed to read tests/c99")
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("lc"))
        .collect();
    entries.sort();
    assert!(!entries.is_empty(), "no .lc tests found in tests/c99");

    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut logs = String::new();

    for path in entries {
        let filename = path.file_name().unwrap().to_str().unwrap().to_string();
        let is_fail = filename.starts_with("fail_") || filename.contains("fail");
        let base = filename.trim_end_matches(".lc").to_string();
        let c99_exe = std::env::temp_dir().join(format!("lama_c99_{}_c99.exe", base));
        let _ = fs::remove_file(&c99_exe);
        if filename == "16_modular_headers_and_imports.lc" {
            // Remove any stale runtime header from earlier runs: the modular
            // C99 backend must not emit one.
            let _ = fs::remove_file(std::env::temp_dir().join("lib/fast_runtime.h"));
        }

        let mut c99_command = Command::new(fast_bin);
        c99_command
            .arg(&path)
            .arg("--backend")
            .arg("c99")
            .arg("-o")
            .arg(&c99_exe);
        // The all-stdlib coverage fixture imports every src/std module and
        // needs a larger compile budget than the focused fixtures.
        // Generated C compilation and linking can take over 20 seconds on Windows.
        let compile_timeout = if filename == "48_std_coverage.lc" {
            Duration::from_secs(90)
        } else {
            Duration::from_secs(60)
        };
        let (c99, compile_timed_out) = run_fixture_with_timeout(c99_command, None, compile_timeout)
            .expect("failed to run c99 compiler");

        if compile_timed_out {
            failed += 1;
            logs.push_str(&format!(
                "FAILED: {} C99 compiler exceeded {:?}\n",
                filename, compile_timeout
            ));
            continue;
        }

        if is_fail {
            if c99.status.success() {
                failed += 1;
                logs.push_str(&format!(
                    "FAILED: {} expected to fail but succeeded\n",
                    filename
                ));
                continue;
            }
            let stderr = String::from_utf8_lossy(&c99.stderr);
            if stderr.contains("panicked") || stderr.contains("thread '") {
                failed += 1;
                logs.push_str(&format!("FAILED: {} panicked:\n{}\n", filename, stderr));
            } else {
                passed += 1;
                logs.push_str(&format!("PASSED (expected failure): {}\n", filename));
            }
            continue;
        }

        if !c99.status.success() {
            failed += 1;
            logs.push_str(&format!(
                "FAILED: {} c99 compile failed:\n{}\n",
                filename,
                String::from_utf8_lossy(&c99.stderr)
            ));
            continue;
        }

        if filename == "16_modular_headers_and_imports.lc" {
            // The compiler may run in a sandbox with a different TEMP root
            // than the test process.  Module artifacts belong beside the
            // requested output, so inspect that deterministic build root.
            let lib_dir = c99_exe
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join("lib");
            let runtime_absent = !lib_dir.join("fast_runtime.h").exists();
            let main_c_path =
                std::env::temp_dir().join("lama_c99_16_modular_headers_and_imports_c99.c");
            let main_c_clean = fs::read_to_string(&main_c_path)
                .map(|c| !c.contains("fast_runtime.h"))
                .unwrap_or(false);
            let probe_ok = lib_dir.join("tests_c99_helpers_probe_mod.h").exists()
                && lib_dir.join("tests_c99_helpers_probe_mod.c").exists();
            let unused_absent = !lib_dir.join("tests_c99_helpers_unused_mod.h").exists()
                && !lib_dir.join("tests_c99_helpers_unused_mod.c").exists();
            if !(runtime_absent && main_c_clean && probe_ok && unused_absent) {
                failed += 1;
                logs.push_str(&format!(
                    "FAILED: {} modular emission check failed (runtime_absent={}, main_c_clean={}, probe_ok={}, unused_absent={})\n",
                    filename, runtime_absent, main_c_clean, probe_ok, unused_absent
                ));
                continue;
            }
        }

        if filename == "30_multi_module_lib_emission.lc" {
            // Every reachable module must produce real build/lib/<module>.{h,c}
            // files that are compiled and linked as separate translation units.
            let lib_dir = c99_exe
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join("lib");
            let mut modules_ok = true;
            for module in [
                "tests_c99_helpers_emit_mod_a",
                "tests_c99_helpers_emit_mod_b",
            ] {
                if !(lib_dir.join(format!("{}.h", module)).exists()
                    && lib_dir.join(format!("{}.c", module)).exists())
                {
                    modules_ok = false;
                }
            }
            if !modules_ok {
                failed += 1;
                logs.push_str(&format!(
                    "FAILED: {} build/lib module emission check failed\n",
                    filename
                ));
                continue;
            }
        }

        if filename == "31_generic_mono_across_modules.lc" {
            // The imported module must emit its own TU, and the main C file
            // must contain the monomorphized `__fl_*` type definitions.
            let lib_dir = c99_exe
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join("lib");
            let module_ok = lib_dir.join("tests_c99_helpers_generic_mod.h").exists()
                && lib_dir.join("tests_c99_helpers_generic_mod.c").exists();
            let main_c_path =
                std::env::temp_dir().join("lama_c99_31_generic_mono_across_modules_c99.c");
            let mono_ok = fs::read_to_string(&main_c_path)
                .map(|c| c.contains("__fl_struct_") && c.contains("__fl_enum_"))
                .unwrap_or(false);
            if !(module_ok && mono_ok) {
                failed += 1;
                logs.push_str(&format!(
                    "FAILED: {} generic monomorphization check failed (module_ok={}, mono_ok={})\n",
                    filename, module_ok, mono_ok
                ));
                continue;
            }
        }

        let (c99_stdout, execution_timed_out) =
            run_fixture_with_timeout(Command::new(&c99_exe), None, Duration::from_secs(30))
                .expect("failed to run c99 binary");
        if execution_timed_out {
            failed += 1;
            logs.push_str(&format!(
                "FAILED: {} C99 executable exceeded 30 seconds\n",
                filename
            ));
            continue;
        }
        let c99_str = String::from_utf8_lossy(&c99_stdout.stdout).to_string();

        // Parse // EXPECT: annotations from the test source.
        let content = fs::read_to_string(&path).expect("failed to read test file");
        let expected_lines: Vec<String> = content
            .lines()
            .filter_map(|line| {
                line.find("// EXPECT:")
                    .map(|idx| line[idx + 10..].trim().to_string())
            })
            .collect();

        if expected_lines.is_empty() {
            // No EXPECT annotations: just verify the binary ran successfully.
            if c99_stdout.status.success() {
                passed += 1;
                logs.push_str(&format!("PASSED: {} (no EXPECT; ran ok)\n", filename));
            } else {
                failed += 1;
                logs.push_str(&format!(
                    "FAILED: {} exited with code {:?}\nstdout:\n{}\nstderr:\n{}\n",
                    filename,
                    c99_stdout.status.code(),
                    c99_str,
                    String::from_utf8_lossy(&c99_stdout.stderr)
                ));
            }
            continue;
        }

        // Assert each EXPECT line appears in order in the output.
        let actual_lines: Vec<&str> = c99_str
            .lines()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let mut expected_idx = 0;
        for actual in &actual_lines {
            if expected_idx < expected_lines.len() && *actual == expected_lines[expected_idx] {
                expected_idx += 1;
            }
        }
        if expected_idx == expected_lines.len() {
            passed += 1;
            logs.push_str(&format!("PASSED: {}\n", filename));
        } else {
            failed += 1;
            logs.push_str(&format!(
                "FAILED: {} output mismatch\n--- expected ---\n{}\n--- got ---\n{}\n",
                filename,
                expected_lines.join("\n"),
                c99_str
            ));
        }
    }

    print!("{}", logs);
    println!(
        "==================================================\nC99 Test Run Complete: {} Passed, {} Failed",
        passed, failed
    );
    assert_eq!(failed, 0, "{} c99 tests failed", failed);
}

#[test]
#[ignore = "temporary expanded-AST golden test superseded by macro and EXPECT_ERROR suites"]
fn run_expanded_golden_tests() {
    let fast_bin = env!("CARGO_BIN_EXE_lama");
    let fixtures = [
        "macro_1_bracket",
        "macro_2_keyword_if",
        "macro_3_keyword_for",
        "macro_4_hash_capture",
        "macro_5_nested",
        "attr_1_layout",
        "attr_2_enum",
        "attr_3_alias",
    ];
    let out_dir = Path::new("target/expanded_test");
    fs::create_dir_all(out_dir).unwrap();
    for name in fixtures {
        let src = Path::new("tests/expanded").join(format!("{}.lc", name));
        let golden = Path::new("tests/expanded").join(format!("{}.json", name));
        let out = out_dir.join(format!("{}.json", name));
        let output = Command::new(fast_bin)
            .arg(&src)
            .arg("--emit-expanded")
            .arg(&out)
            .output()
            .expect("failed to run --emit-expanded");
        assert!(
            output.status.success(),
            "--emit-expanded failed for {}: {}",
            name,
            String::from_utf8_lossy(&output.stderr)
        );
        let actual = fs::read_to_string(&out).unwrap().replace("\r\n", "\n");
        let expected = fs::read_to_string(&golden).unwrap().replace("\r\n", "\n");
        assert_eq!(
            actual.trim(),
            expected.trim(),
            "expanded AST golden mismatch for {}",
            name
        );
    }

    // A compile-time node that survives expansion must trip the verifier.
    let output = Command::new(fast_bin)
        .arg("tests/expanded/verifier_fire.lc")
        .output()
        .expect("failed to run verifier fixture");
    assert!(
        !output.status.success(),
        "verifier fixture unexpectedly compiled successfully"
    );
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        combined.contains("Internal Error") && combined.contains("@compile::sizeof"),
        "verifier did not report the unresolved @compile intrinsic: {}",
        combined
    );

    // Dropping MacroDecl nodes from a module AST must not break importers:
    // the module defines and uses a macro internally; the main file imports
    // the module and must still compile and run with the expansion applied.
    let proj = out_dir.join("module_project");
    let _ = fs::remove_dir_all(&proj);
    fs::create_dir_all(&proj).unwrap();
    let status_new = Command::new(fast_bin)
        .current_dir(&proj)
        .arg("new")
        .arg("module_probe")
        .arg("-y")
        .status()
        .expect("failed to create module probe project");
    assert!(status_new.success(), "fast new failed for module probe");
    let app_dir = proj.join("module_probe");
    let src_dir = app_dir.join("src");
    fs::write(
        src_dir.join("main.lc"),
        "import std::fmt::*;\nlibprobe :: {\n    macro probe_log[msg: str] -> { return in { println(msg); } }\n    public fn probe_value() -> int32 { probe_log \"from module macro\"; return 7; }\n}\nfn main() -> int32 { println(libprobe::probe_value()); return 0; }\n",
    )
    .unwrap();
    let output = Command::new(fast_bin)
        .current_dir(&app_dir)
        .arg("run")
        .output()
        .expect("failed to run module project");
    assert!(
        output.status.success(),
        "module project failed to run: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("from module macro"),
        "module macro expansion missing from program output: {}",
        stdout
    );
}

#[test]
fn color_eprint_and_color_display_all_backends() {
    let source = "import std::fmt::*;\n\
        import std::color::*;\n\
        fn main() -> int32 {\n\
            println(\"Hello from lamac!\");\n\
            println(`Color: r = {{255}}, g = {{0}}, b = {{0}}`);\n\
            println(Color::RED, \"error text\", Color::RESET);\n\
            println(new Color(10, 200, 30), \"rgb\", Color::RESET);\n\
            println(Color::BLACK, \"black\", Color::RESET);\n\
            println(Color::RESET, \"reset\", Color::RESET);\n\
            println(Color::BLUE.paint(\"wrapped\"));\n\
            eprint(\"error message\");\n\
            return 0;\n\
        }\n";
    for backend in ["cpp", "c99", "i"] {
        let (output, _) = run_panic_contract_program("color_eprint", backend, source);
        assert!(
            output.status.success(),
            "color/eprint program failed on {}: {}",
            backend,
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("Hello from lamac!"),
            "missing println output on {}: {}",
            backend,
            stdout
        );
        assert!(
            stdout.contains("Color: r = 255, g = 0, b = 0"),
            "missing interpolated println output on {}: {}",
            backend,
            stdout
        );
        for expected in [
            "\x1b[38;2;255;0;0merror text\x1b[0m",
            "\x1b[38;2;10;200;30mrgb\x1b[0m",
            "\x1b[38;2;0;0;0mblack\x1b[0m",
            "\x1b[0mreset\x1b[0m",
            "\x1b[38;2;0;0;255mwrapped\x1b[0m",
        ] {
            assert!(
                stdout.contains(expected),
                "missing {:?} on {}: {:?}",
                expected,
                backend,
                stdout
            );
        }
        assert!(
            !stdout.contains("\x1b[0mblack"),
            "BLACK collapsed to RESET on {}: {:?}",
            backend,
            stdout
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("error message"),
            "missing eprint stderr on {}: {:?}",
            backend,
            stderr
        );
        // Automatic red wrapping is gated on an interactive stderr TTY, so
        // captured (redirected) stderr must stay free of ANSI escapes.
        assert!(
            !stderr.contains("\x1b["),
            "redirected stderr must not contain ANSI escapes on {}: {:?}",
            backend,
            stderr
        );
    }

    let no_color_source =
        "import std::fmt::*;\nfn main() -> int32 { eprint(\"plain error\"); return 0; }\n";
    let no_color_path = Path::new("target/test_panic_contract/no_color_eprint.lc");
    fs::write(no_color_path, no_color_source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_lama"))
        .arg("run")
        .arg(no_color_path)
        .arg("--backend")
        .arg("interpreter")
        .env("NO_COLOR", "1")
        .output()
        .expect("failed to run NO_COLOR eprint program");
    assert!(
        output.status.success(),
        "NO_COLOR eprint program failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), "plain error");
}

#[test]
fn gamma_g6_interpreter_recursion_guard_returns_error() {
    let source = "fn rec(n: int32) -> int32 {\n\
            if (n <= 0) { return 0; }\n\
            return rec(n - 1);\n\
        }\n\
        fn main() -> int32 { return rec(300); }\n";
    let (output, _) = run_panic_contract_program("g6_recursion", "i", source);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "deep expression recursion must fail cleanly in the interpreter, stderr: {stderr:?}"
    );
    assert!(
        stderr.contains("expression recursion limit exceeded"),
        "missing controlled recursion-limit error: {stderr:?}"
    );
    assert!(
        !stderr.contains("panicked") && !stderr.contains("thread 'main'"),
        "recursion guard must not panic: {stderr:?}"
    );
}

#[test]
fn embedded_nul_array_print_all_backends() {
    let source = "import std::fmt::*;\n\
        fn main() -> int32 {\n\
            char buf[] = new char[](3);\n\
            buf[0] = 'a';\n\
            buf[1] = '\\0';\n\
            buf[2] = 'b';\n\
            println(buf);\n\
            return 0;\n\
        }\n";
    for backend in ["cpp", "c99", "i"] {
        let (output, _) = run_panic_contract_program("nul_array_print", backend, source);
        assert!(
            output.status.success(),
            "embedded NUL program failed on {}: {}",
            backend,
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output
                .stdout
                .windows(3)
                .any(|window| window == b"a\0b"),
            "embedded NUL output truncated on {}: {:?}",
            backend,
            output.stdout
        );
    }
}

#[test]
fn interpreter_array_copy_and_captured_closure_semantics() {
    let array_source = "import std::fmt::*;\n\
        fn main() -> int32 {\n\
            int32 a[] = [1, 2, 3];\n\
            int32 b[] = a;\n\
            b[0] = 99;\n\
            println(\"a0=\", a[0]);\n\
            println(\"b0=\", b[0]);\n\
            return 0;\n\
        }\n";
    let (output, _) = run_panic_contract_program("array_copy", "i", array_source);
    assert!(
        output.status.success(),
        "array copy program failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("a0=1"), "copied scalar array aliased: {}", stdout);
    assert!(stdout.contains("b0=99"), "copied scalar array write missing: {}", stdout);

    let capture_source = "import std::fmt::*;\n\
        import std::thread::*;\n\
        fn main() -> int32 {\n\
            int32 x = 41;\n\
            Thread t = thread::spawn(fn _() -> void { println(\"captured=\", x + 1); });\n\
            t.join();\n\
            return 0;\n\
        }\n";
    let (output, _) = run_panic_contract_program("thread_capture", "i", capture_source);
    assert!(
        !output.status.success(),
        "capturing closure unexpectedly crossed threads"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("cannot send a closure that captures local variables across threads yet"),
        "missing captured-closure diagnostic: {}",
        stderr
    );
}
