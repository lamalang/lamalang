use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use crate::frontend::lexer::scanner::Scanner;
use crate::frontend::lexer::token::TokenKind;
use crate::frontend::parser::ast::{Decl, Stmt, TypeMetadata};
use crate::frontend::parser::parser::{MacroDeclId, Parser};
use crate::project::{GlobalConfig, LamaManifest, resolve_and_fetch_dependency};
use crate::{extract_line_col_from_msg, report_visual_error};

mod embedded_std {
    include!(concat!(env!("OUT_DIR"), "/embedded_std.rs"));
}

/// Materialize the embedded standard library into a versioned cache directory.
///
/// The cache path includes the crate version and a content ID, so a new build
/// never reuses stale files. Existing complete caches are reused as-is.
fn materialize_embedded_std(cache_dir: &Path) -> Result<PathBuf, String> {
    if cache_dir.join(".complete").is_file() {
        return Ok(cache_dir.to_path_buf());
    }
    std::fs::create_dir_all(cache_dir)
        .map_err(|error| format!("Cannot create {}: {error}", cache_dir.display()))?;
    for (relative, bytes) in embedded_std::EMBEDDED_STD {
        let target = cache_dir.join(relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
        }
        // Another process may have written the same versioned file already.
        if !target.is_file() {
            std::fs::write(&target, bytes)
                .map_err(|error| format!("Cannot write {}: {error}", target.display()))?;
        }
    }
    std::fs::write(cache_dir.join(".complete"), embedded_std::EMBEDDED_STD_ID)
        .map_err(|error| format!("Cannot write cache marker: {error}"))?;
    Ok(cache_dir.to_path_buf())
}

fn embedded_std_cache_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("USERPROFILE")
                    .map(|home| PathBuf::from(home).join("AppData").join("Local"))
            })
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library").join("Caches"))
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
    }?;
    Some(base.join("lama").join(format!(
        "std-{}-{}",
        env!("CARGO_PKG_VERSION"),
        embedded_std::EMBEDDED_STD_ID
    )))
}

fn std_dir_has_library(dir: &Path) -> bool {
    dir.join("std.lc").is_file()
}

pub fn merge_metadata(
    target: &mut HashMap<String, TypeMetadata>,
    incoming: HashMap<String, TypeMetadata>,
) {
    for (k, v) in incoming {
        let entry = target.entry(k).or_insert_with(|| v.clone());
        entry.methods.extend(v.methods);
        entry.fields.extend(v.fields);
        entry.handles.extend(v.handles);
        entry.handle_signatures.extend(v.handle_signatures);
    }
}

#[derive(Debug, Clone)]
pub struct LoadedModule {
    pub name: String,
    pub path: String,
    pub ast: Vec<Stmt>,
}

pub struct Program {
    pub main_ast: Vec<Stmt>,
    pub modules: Vec<LoadedModule>,
    pub global_metadata: HashMap<String, TypeMetadata>,
    pub main_deps: Vec<ImportSpec>,
}

type ParsedFile = (
    Vec<Stmt>,
    HashMap<String, TypeMetadata>,
    Vec<(Decl, Option<MacroDeclId>)>,
);
type ParsedFileCache = HashMap<PathBuf, (SystemTime, Arc<ParsedFile>)>;

fn parsed_file_cache() -> &'static Mutex<ParsedFileCache> {
    static CACHE: OnceLock<Mutex<ParsedFileCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// One resolved `import` edge: target module plus how its symbols are exposed.
#[derive(Debug, Clone)]
pub struct ImportSpec {
    pub module: String,
    pub imports: Option<Vec<String>>,
    pub alias: Option<String>,
    pub glob: bool,
    pub is_public: bool,
}

pub struct ProjectLoader {
    pub include_paths: Vec<String>,
    pub project_root: Option<PathBuf>,
    pub packages_dir: Option<PathBuf>,
    pub global_libs: Vec<PathBuf>,
    pub manifest: Option<LamaManifest>,
    pub verbose: bool,
    pub macro_patterns: Vec<Decl>,
    pub macro_decl_ids: Vec<Option<MacroDeclId>>,
    pub loaded_macro_paths: HashSet<PathBuf>,
}

fn warn_legacy_source(path: &Path) {
    if let Some(ext @ ("fast" | "fs")) = path.extension().and_then(|ext| ext.to_str()) {
        static WARNED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
        if !WARNED
            .get_or_init(|| Mutex::new(HashSet::new()))
            .lock()
            .unwrap()
            .insert(path.to_path_buf())
        {
            return;
        }
        eprintln!(
            "Warning: source extension '.{ext}' is deprecated for '{}'; rename it to '.lc'",
            path.display()
        );
    }
}

pub fn get_std_dirs() -> Vec<PathBuf> {
    let config = GlobalConfig::load();
    get_std_dirs_with_config(config.std_path.as_deref())
}

fn get_std_dirs_with_config(configured: Option<&str>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(custom) = std::env::var("LAMA_STD_PATH") {
        let p = PathBuf::from(custom);
        if p.exists() {
            dirs.push(p);
        }
    }
    if std::env::var_os("LAMA_STD_PATH").is_none()
        && let Ok(custom) = std::env::var("FAST_STD_PATH")
    {
        let p = PathBuf::from(custom);
        if p.exists() {
            static WARNED: OnceLock<Mutex<bool>> = OnceLock::new();
            let mut warned = WARNED.get_or_init(|| Mutex::new(false)).lock().unwrap();
            if !*warned {
                eprintln!("Warning: FAST_STD_PATH is deprecated; use LAMA_STD_PATH instead");
                *warned = true;
            }
            dirs.push(p);
        }
    }
    if std::env::var_os("LAMA_STD_PATH").is_none()
        && std::env::var_os("FAST_STD_PATH").is_none()
        && let Some(configured) = configured
    {
        let path = PathBuf::from(configured);
        if path.exists() && !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    for installed in ["/usr/share/lama/std", "/usr/local/share/lama/std"] {
        let path = PathBuf::from(installed);
        if path.exists() && !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    for installed in ["/usr/share/fastlang/std", "/usr/local/share/fastlang/std"] {
        let path = PathBuf::from(installed);
        if path.exists() && !dirs.contains(&path) {
            static WARNED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
            if WARNED
                .get_or_init(|| Mutex::new(HashSet::new()))
                .lock()
                .unwrap()
                .insert(path.clone())
            {
                eprintln!(
                    "Warning: '{}' is deprecated; move the standard library to '/usr/share/lama/std'",
                    path.display()
                );
            }
            dirs.push(path);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut curr = exe.clone();
        for _ in 0..5 {
            if curr.pop() {
                let test_src_std = curr.join("src").join("std");
                if test_src_std.exists() && !dirs.contains(&test_src_std) {
                    dirs.push(test_src_std);
                }
                let test_std = curr.join("std");
                if test_std.exists() && !dirs.contains(&test_std) {
                    dirs.push(test_std);
                }
            }
        }
    }
    let local_src_std = PathBuf::from("src/std");
    if local_src_std.exists() && !dirs.contains(&local_src_std) {
        dirs.push(local_src_std);
    }
    let local_std = PathBuf::from("std");
    if local_std.exists() && !dirs.contains(&local_std) {
        dirs.push(local_std);
    }
    // Fallback: when no on-disk standard library exists (for example a lone
    // lama(.exe) copied to a USB drive), use the copy embedded at build time.
    if !dirs.iter().any(|dir| std_dir_has_library(dir)) {
        match embedded_std_cache_dir() {
            Some(cache_dir) => match materialize_embedded_std(&cache_dir) {
                Ok(path) => {
                    if !dirs.contains(&path) {
                        dirs.push(path);
                    }
                }
                Err(error) => {
                    static WARNED: OnceLock<Mutex<bool>> = OnceLock::new();
                    if !*WARNED.get_or_init(|| Mutex::new(false)).lock().unwrap() {
                        eprintln!("Warning: could not unpack embedded std: {error}");
                        *WARNED.get_or_init(|| Mutex::new(false)).lock().unwrap() = true;
                    }
                }
            },
            None => {
                static WARNED: OnceLock<Mutex<bool>> = OnceLock::new();
                if !*WARNED.get_or_init(|| Mutex::new(false)).lock().unwrap() {
                    eprintln!("Warning: could not find a cache directory for the embedded std");
                    *WARNED.get_or_init(|| Mutex::new(false)).lock().unwrap() = true;
                }
            }
        }
    }
    dirs
}

impl Default for ProjectLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectLoader {
    pub fn new() -> Self {
        let config = GlobalConfig::load();
        let global_libs = config.get_resolved_paths();
        let mut includes = vec![
            "src/".to_string(),
            "src/examples/".to_string(),
            "src/std/".to_string(),
        ];
        for s_dir in get_std_dirs_with_config(config.std_path.as_deref()) {
            let path_str = format!("{}/", s_dir.display());
            if !includes.contains(&path_str) {
                includes.push(path_str);
            }
        }
        ProjectLoader {
            include_paths: includes,
            project_root: None,
            packages_dir: None,
            global_libs,
            manifest: None,
            verbose: false,
            macro_patterns: Vec::new(),
            macro_decl_ids: Vec::new(),
            loaded_macro_paths: HashSet::new(),
        }
    }

    pub fn new_with_project(project_root: PathBuf, manifest: Option<LamaManifest>) -> Self {
        let mut loader = Self::new();
        loader.project_root = Some(project_root.clone());
        loader.manifest = manifest.clone();
        let pkg_dir = manifest
            .as_ref()
            .map(|m| m.get_packages_dir(&project_root))
            .unwrap_or_else(|| project_root.join("packages"));
        loader.packages_dir = Some(pkg_dir);

        if let Some(ref m) = manifest
            && let Some(ref paths) = m.paths
            && let Some(ref libs) = paths.libraries
        {
            for lib in libs {
                let p = PathBuf::from(lib);
                if p.exists() {
                    loader.global_libs.push(p);
                }
            }
        }

        let src_dir = project_root.join("src");
        if src_dir.exists() {
            loader
                .include_paths
                .insert(0, format!("{}/", src_dir.display()));
        }
        loader
            .include_paths
            .insert(0, format!("{}/", project_root.display()));
        loader
    }

    pub fn resolve_path(&self, mod_name: &str) -> Option<String> {
        let extensions = [".lc", ".fast", ".fs"];

        // 1. Relative paths (e.g. ./utils or ../shared)
        if mod_name.starts_with("./") || mod_name.starts_with("../") {
            for ext in &extensions {
                let test = format!("{}{}", mod_name, ext);
                if Path::new(&test).exists() {
                    warn_legacy_source(Path::new(&test));
                    return Some(test);
                }
                if let Some(ref root) = self.project_root {
                    let full = root.join(&test);
                    if full.exists() {
                        warn_legacy_source(&full);
                        return Some(full.to_string_lossy().to_string());
                    }
                }
            }
        }

        // 2. Standard library (std/...)
        let std_dirs = get_std_dirs();
        for ext in &extensions {
            if let Some(sub) = mod_name.strip_prefix("std/") {
                // Directory-entry modules win over legacy single files:
                // std/types/types.lc beats std/types.lc.
                for s_dir in &std_dirs {
                    let directory = s_dir.join(sub);
                    if let Some(name) = Path::new(sub).file_name() {
                        let entry = directory.join(format!("{}{}", name.to_string_lossy(), ext));
                        if entry.exists() {
                            warn_legacy_source(&entry);
                            return Some(entry.to_string_lossy().to_string());
                        }
                    }
                }
                for s_dir in &std_dirs {
                    let test = s_dir.join(format!("{}{}", sub, ext));
                    if test.exists() {
                        warn_legacy_source(&test);
                        return Some(test.to_string_lossy().to_string());
                    }
                }
                let test = format!("src/{}{}", mod_name, ext);
                if Path::new(&test).exists() {
                    warn_legacy_source(Path::new(&test));
                    return Some(test);
                }
                let test_nostd = format!("{}{}", mod_name, ext);
                if Path::new(&test_nostd).exists() {
                    warn_legacy_source(Path::new(&test_nostd));
                    return Some(test_nostd);
                }
            } else if mod_name == "std" {
                for s_dir in &std_dirs {
                    let test = s_dir.join(format!("std{}", ext));
                    if test.exists() {
                        warn_legacy_source(&test);
                        return Some(test.to_string_lossy().to_string());
                    }
                }
                let test = format!("src/std/std{}", ext);
                if Path::new(&test).exists() {
                    warn_legacy_source(Path::new(&test));
                    return Some(test);
                }
                let test_nostd = format!("std/std{}", ext);
                if Path::new(&test_nostd).exists() {
                    warn_legacy_source(Path::new(&test_nostd));
                    return Some(test_nostd);
                }
            }
        }

        // 3. Local packages/ directory (e.g. packages/<mod_name>/src/lib.lc or packages/<mod_name>.lc)
        if let Some(ref pkg_dir) = self.packages_dir
            && pkg_dir.exists()
        {
            for ext in &extensions {
                let candidates = [
                    pkg_dir
                        .join(mod_name)
                        .join("src")
                        .join(format!("lib{}", ext)),
                    pkg_dir
                        .join(mod_name)
                        .join("src")
                        .join(format!("main{}", ext)),
                    pkg_dir.join(mod_name).join(format!("lib{}", ext)),
                    pkg_dir.join(mod_name).join(format!("{}{}", mod_name, ext)),
                    pkg_dir.join(format!("{}{}", mod_name, ext)),
                ];
                for c in &candidates {
                    if c.exists() {
                        warn_legacy_source(c);
                        return Some(c.to_string_lossy().to_string());
                    }
                }
            }
        }

        // 4. Global registered library paths
        for lib_dir in &self.global_libs {
            if lib_dir.exists() {
                for ext in &extensions {
                    let candidates = [
                        lib_dir
                            .join(mod_name)
                            .join("src")
                            .join(format!("lib{}", ext)),
                        lib_dir.join(mod_name).join(format!("{}{}", mod_name, ext)),
                        lib_dir.join(format!("{}{}", mod_name, ext)),
                    ];
                    for c in &candidates {
                        if c.exists() {
                            warn_legacy_source(c);
                            return Some(c.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }

        // 5. Project root and include paths
        for ext in &extensions {
            for path in &self.include_paths {
                // Directory-entry modules win over single files (see std above).
                let module_path = Path::new(path).join(mod_name);
                if let Some(name) = Path::new(mod_name).file_name() {
                    let entry = module_path.join(format!("{}{}", name.to_string_lossy(), ext));
                    if entry.exists() {
                        warn_legacy_source(&entry);
                        return Some(entry.to_string_lossy().to_string());
                    }
                }
                let test = format!("{}{}{}", path, mod_name, ext);
                if Path::new(&test).exists() {
                    warn_legacy_source(Path::new(&test));
                    return Some(test);
                }
            }

            let local_test = format!("{}{}", mod_name, ext);
            if Path::new(&local_test).exists() {
                warn_legacy_source(Path::new(&local_test));
                return Some(local_test);
            }
        }
        None
    }

    pub fn collect_deps_from_ast(&self, ast: &[Stmt]) -> Vec<ImportSpec> {
        let mut deps = Vec::new();
        for stmt in ast {
            if let Stmt::Declaration(Decl::Import {
                module_path,
                imports,
                abi,
                alias,
                is_public,
                glob,
            }) = stmt
            {
                if abi.is_some()
                    || module_path
                        .first()
                        .is_some_and(|p| p.ends_with(".h") || p.ends_with(".hpp"))
                {
                    continue;
                }
                let mut path_clone = module_path.clone();
                let mod_name = path_clone.join("/");
                let spec = |module: String, imports: Option<Vec<String>>| ImportSpec {
                    module,
                    imports,
                    alias: alias.clone(),
                    glob: *glob,
                    is_public: *is_public,
                };

                if let Some(selected) = imports {
                    let mut found_submodule = false;
                    for sym in selected {
                        let sub_mod = format!("{}/{}", mod_name, sym);
                        if self.resolve_path(&sub_mod).is_some() {
                            deps.push(spec(sub_mod, Some(vec![sym.clone()])));
                            found_submodule = true;
                        }
                    }

                    if !found_submodule {
                        if self.resolve_path(&mod_name).is_some() {
                            deps.push(spec(mod_name, Some(selected.clone())));
                        } else if path_clone.len() > 1 {
                            let last = path_clone.pop().unwrap();
                            let parent_mod = path_clone.join("/");
                            if self.resolve_path(&parent_mod).is_some() {
                                deps.push(spec(parent_mod, Some(vec![last])));
                            }
                        }
                    }
                } else if self.resolve_path(&mod_name).is_some() {
                    deps.push(spec(mod_name, None));
                }
            }
        }
        deps
    }

    pub fn process_file_dependencies(&mut self, content: &str) {
        let mut idx = 0;
        while let Some(pos) = content[idx..].find("@dependency") {
            let start = idx + pos + "@dependency".len();
            if let Some(brace_open) = content[start..].find('{') {
                let inner_start = start + brace_open + 1;
                let mut depth = 1;
                let mut inner_end = None;
                for (byte_offset, ch) in content[inner_start..].char_indices() {
                    if ch == '{' {
                        depth += 1;
                    } else if ch == '}' {
                        depth -= 1;
                        if depth == 0 {
                            inner_end = Some(inner_start + byte_offset);
                            break;
                        }
                    }
                }
                if let Some(end) = inner_end {
                    let block_toml = &content[inner_start..end];
                    self.resolve_dependency_block(block_toml);
                    idx = end + 1;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }

    fn resolve_dependency_block(&mut self, block: &str) {
        let val_res: Result<toml::Value, _> = toml::from_str(block)
            .or_else(|_| toml::from_str(&format!("[dependencies]\n{}", block)));

        if let Ok(val) = val_res {
            let mut extracted = Vec::new();
            if let Some(table) = val.as_table() {
                for key in &["dependencies", "packages", "dependency", "package"] {
                    if let Some(arr) = table.get(*key).and_then(|v| v.as_array()) {
                        for item in arr {
                            if let Some(item_table) = item.as_table() {
                                if let Some(n) = item_table.get("name").and_then(|v| v.as_str()) {
                                    let ver = item_table
                                        .get("version")
                                        .and_then(|v| v.as_str())
                                        .map(|s| s.to_string());
                                    extracted.push((n.to_string(), ver));
                                }
                            } else if let Some(n) = item.as_str() {
                                extracted.push((n.to_string(), None));
                            }
                        }
                    } else if let Some(t) = table.get(*key).and_then(|v| v.as_table()) {
                        for (k, v) in t {
                            let ver = match v {
                                toml::Value::String(s) => Some(s.clone()),
                                toml::Value::Table(inner) => inner
                                    .get("version")
                                    .and_then(|x| x.as_str())
                                    .map(|s| s.to_string()),
                                _ => None,
                            };
                            extracted.push((k.clone(), ver));
                        }
                    }
                }

                for (k, v) in table {
                    if k == "dependencies" || k == "packages" || k == "dependency" || k == "package"
                    {
                        continue;
                    }
                    let ver = match v {
                        toml::Value::String(s) => Some(s.clone()),
                        toml::Value::Table(inner) => inner
                            .get("version")
                            .and_then(|x| x.as_str())
                            .map(|s| s.to_string()),
                        _ => None,
                    };
                    extracted.push((k.clone(), ver));
                }
            }

            let packages_dir = self.packages_dir.clone().unwrap_or_else(|| {
                if let Some(ref root) = self.project_root {
                    root.join("packages")
                } else {
                    PathBuf::from("packages")
                }
            });

            for (name, ver) in extracted {
                if let Some(ref mut m) = self.manifest {
                    let deps = m.dependencies.get_or_insert_with(HashMap::new);
                    if !deps.contains_key(&name) {
                        deps.insert(
                            name.clone(),
                            ver.clone().unwrap_or_else(|| "latest".to_string()),
                        );
                        if let Some(ref root) = self.project_root {
                            let _ = m.save_to_file(&root.join(LamaManifest::MANIFEST_FILENAME));
                        }
                    }
                }

                if let Ok(pkg_path) =
                    resolve_and_fetch_dependency(&name, ver.as_deref(), &packages_dir)
                {
                    let path_str = format!("{}/", pkg_path.display());
                    if !self.include_paths.contains(&path_str) {
                        self.include_paths.insert(0, path_str);
                    }
                }
            }
        }
    }

    fn resolve_import_deps(
        &mut self,
        deps: &[ImportSpec],
        loaded_names: &mut HashSet<String>,
        loaded_paths: &mut HashSet<PathBuf>,
        loaded_modules: &mut Vec<LoadedModule>,
        global_metadata: &mut HashMap<String, TypeMetadata>,
        visiting: &mut Vec<String>,
    ) -> Result<(), String> {
        for spec in deps {
            let mod_name = &spec.module;
            if visiting.contains(mod_name) {
                let mut cycle = visiting.clone();
                cycle.push(mod_name.clone());
                return Err(format!("Cyclic import detected: {}", cycle.join(" -> ")));
            }
            if loaded_names.contains(mod_name) {
                continue;
            }

            let actual_path = match self.resolve_path(mod_name) {
                Some(p) => p,
                None => return Err(format!("Module '{}' not found.", mod_name)),
            };
            let canonical_path = Path::new(&actual_path)
                .canonicalize()
                .unwrap_or_else(|_| Path::new(&actual_path).to_path_buf());

            if loaded_paths.contains(&canonical_path) {
                loaded_names.insert(mod_name.clone());
                continue;
            }

            if self.verbose {
                println!("Loading module {}...", mod_name);
            }
            let mod_ast = self.parse_file(&actual_path)?;
            merge_metadata(global_metadata, mod_ast.1);

            loaded_names.insert(mod_name.clone());
            loaded_paths.insert(canonical_path);
            visiting.push(mod_name.clone());

            let nested_deps = self.collect_deps_from_ast(&mod_ast.0);
            let result = self.resolve_import_deps(
                &nested_deps,
                loaded_names,
                loaded_paths,
                loaded_modules,
                global_metadata,
                visiting,
            );
            visiting.pop();
            result?;

            loaded_modules.push(LoadedModule {
                name: mod_name.clone(),
                path: actual_path,
                ast: mod_ast.0,
            });
        }

        Ok(())
    }

    pub fn preload_macros_from_file(&mut self, path: &str) {
        let p = Path::new(path);
        let canonical = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        if self.loaded_macro_paths.contains(&canonical) {
            return;
        }
        self.loaded_macro_paths.insert(canonical.clone());

        let Ok(contents) = std::fs::read_to_string(path) else {
            return;
        };

        let mut scanner = Scanner::new(contents);
        let mut tokens = Vec::new();
        let mut has_macro = false;
        let mut has_import = false;

        loop {
            let tok = scanner.next_token();
            let is_eof = tok.kind == TokenKind::EOF;
            if let TokenKind::Error(ref message) = tok.kind {
                eprintln!("Lexer Error in {}: {}", path, message);
                return;
            }
            if tok.kind == TokenKind::TypeMacro {
                has_macro = true;
            }
            if tok.kind == TokenKind::Import {
                has_import = true;
            }
            match tok.kind {
                TokenKind::InlineComment | TokenKind::MultiLineComment => {}
                _ => tokens.push(tok),
            }
            if is_eof {
                break;
            }
        }

        if has_import {
            for i in 0..tokens.len() {
                if tokens[i].kind == TokenKind::Import {
                    let mut parts = Vec::new();
                    let mut j = i + 1;
                    while j < tokens.len() {
                        match &tokens[j].kind {
                            TokenKind::Identifier(name) | TokenKind::LabelName(name) => {
                                parts.push(name.clone());
                            }
                            TokenKind::DoubleColon | TokenKind::Divide => {}
                            _ => break,
                        }
                        j += 1;
                    }
                    if !parts.is_empty() {
                        let mod_name = parts.join("/");
                        if let Some(mod_path) = self.resolve_path(&mod_name) {
                            self.preload_macros_from_file(&mod_path);
                        }
                    }
                }
            }
        }

        if has_macro {
            let mut parser = Parser::new(tokens)
                .with_macro_patterns_and_ids(
                    self.macro_patterns.clone(),
                    self.macro_decl_ids.clone(),
                )
                .with_source_file(Some(canonical.clone()));
            if parser.parse_program().is_ok() {
                for (decl, id) in parser.current_file_macros() {
                    self.register_macro_decl(decl, id);
                }
            }
        }
    }

    fn parse_file(
        &mut self,
        path: &str,
    ) -> Result<(Vec<Stmt>, HashMap<String, TypeMetadata>), String> {
        let cache_path = Path::new(path)
            .canonicalize()
            .unwrap_or_else(|_| PathBuf::from(path));
        let modified = std::fs::metadata(&cache_path)
            .and_then(|metadata| metadata.modified())
            .map_err(|_| format!("Could not stat '{}'. Make sure the file exists.", path))?;
        if let Some(cached) = parsed_file_cache()
            .lock()
            .map_err(|_| "stdlib/parser cache is poisoned".to_string())?
            .get(&cache_path)
            .filter(|(cached_mtime, _)| *cached_mtime == modified)
            .map(|(_, parsed)| Arc::clone(parsed))
        {
            self.register_cached_macros(&cached.2);
            return Ok((cached.0.clone(), cached.1.clone()));
        }

        let contents = std::fs::read_to_string(path)
            .map_err(|_| format!("Could not read '{}'. Make sure the file exists.", path))?;

        self.process_file_dependencies(&contents);

        let mut scanner = Scanner::new(contents.clone());
        let mut tokens = Vec::new();

        loop {
            let tok = scanner.next_token();
            let is_eof = tok.kind == TokenKind::EOF;

            if let TokenKind::Error(ref msg) = tok.kind {
                return Err(format!("Lexer Error in {}: {}", path, msg));
            }
            match tok.kind {
                TokenKind::InlineComment | TokenKind::MultiLineComment => {}
                _ => tokens.push(tok),
            }

            if is_eof {
                break;
            }
        }

        // Preload macros from imported modules
        for i in 0..tokens.len() {
            if tokens[i].kind == TokenKind::Import {
                let mut parts = Vec::new();
                let mut j = i + 1;
                while j < tokens.len() {
                    match &tokens[j].kind {
                        TokenKind::Identifier(name) | TokenKind::LabelName(name) => {
                            parts.push(name.clone());
                        }
                        TokenKind::DoubleColon | TokenKind::Divide => {}
                        _ => break,
                    }
                    j += 1;
                }
                if !parts.is_empty() {
                    let mod_name = parts.join("/");
                    if let Some(mod_path) = self.resolve_path(&mod_name) {
                        self.preload_macros_from_file(&mod_path);
                    }
                }
            }
        }

        let normalized_path = cache_path.to_string_lossy().replace('\\', "/");
        let file_id = crate::frontend::lexer::token::register_source_file(&normalized_path);
        for tok in &mut tokens {
            tok.span.file = file_id;
        }
        let mut parser = Parser::new(tokens)
            .with_macro_patterns_and_ids(self.macro_patterns.clone(), self.macro_decl_ids.clone())
            .with_source_file(Some(cache_path.clone()));
        let prog = parser.parse_program();

        match prog {
            Ok(program) => {
                let file_macros = parser.current_file_macros();
                for (decl, id) in &file_macros {
                    self.register_macro_decl(decl.clone(), id.clone());
                }
                let metadata = parser.metadata.clone();
                let stmts = program.statements;
                let parsed = Arc::new((stmts, metadata, file_macros));
                if let Ok(mut cache) = parsed_file_cache().lock() {
                    cache.insert(cache_path, (modified, Arc::clone(&parsed)));
                }
                Ok((parsed.0.clone(), parsed.1.clone()))
            }
            Err(err_msg) => {
                let err_msg = if let TokenKind::Unknown { text, .. } = &parser.peek().kind {
                    format!(
                        "Syntax Error in {}: unknown token '{}' outside a balanced #{{...}} TokenStream",
                        path, text
                    )
                } else {
                    err_msg
                };
                // The parser may accumulate several syntax errors in one
                // run (one per line). Report each with its own location.
                let mut reported = false;
                for single in err_msg.lines() {
                    let single = single.trim();
                    if single.is_empty() {
                        continue;
                    }
                    let (line_opt, col_opt) = extract_line_col_from_msg(single);
                    let clean_msg = if let Some(line_idx) = single.find("at line ") {
                        single[..line_idx]
                            .trim()
                            .trim_end_matches('(')
                            .trim()
                            .to_string()
                    } else {
                        single.to_string()
                    };
                    if let Some(l) = line_opt {
                        report_visual_error(&contents, path, l, col_opt.unwrap_or(1), &clean_msg);
                        reported = true;
                    } else if !reported {
                        eprintln!("\n\x1b[31;1merror:\x1b[0m {}\n", clean_msg);
                        reported = true;
                    } else {
                        eprintln!("\n\x1b[31;1merror:\x1b[0m {}\n", clean_msg);
                    }
                }
                if !reported {
                    eprintln!("\n\x1b[31;1merror:\x1b[0m {}\n", err_msg);
                }

                Err(err_msg)
            }
        }
    }

    fn register_macro_decl(&mut self, decl: Decl, id: Option<MacroDeclId>) {
        self.macro_decl_ids.resize(self.macro_patterns.len(), None);
        if let Some(id) = &id
            && let Some(pos) = self
                .macro_decl_ids
                .iter()
                .position(|existing| existing.as_ref() == Some(id))
        {
            self.macro_patterns[pos] = decl;
            self.macro_decl_ids[pos] = Some(id.clone());
            return;
        }
        let is_override = match &decl {
            Decl::MacroDecl { attributes, .. } => attributes.iter().any(|a| a.name == "override"),
            _ => false,
        };
        if is_override {
            let replace_pos = self.macro_patterns.iter().position(|existing| {
                matches!(
                    (existing, &decl),
                    (
                        Decl::MacroDecl { name: a, pattern: pa, .. },
                        Decl::MacroDecl { name: b, pattern: pb, .. },
                    ) if a == b && pa == pb
                )
            });
            if let Some(pos) = replace_pos {
                self.macro_patterns[pos] = decl;
                self.macro_decl_ids[pos] = id;
                return;
            }
        }
        self.macro_patterns.push(decl);
        self.macro_decl_ids.push(id);
    }

    fn register_cached_macros(&mut self, macros: &[(Decl, Option<MacroDeclId>)]) {
        for (decl, id) in macros {
            self.register_macro_decl(decl.clone(), id.clone());
        }
    }

    pub fn load(&mut self, path: &str, target_module: Option<&str>) -> Result<Program, String> {
        let entry_path = if let Some(target) = target_module {
            self.resolve_path(target)
                .ok_or_else(|| format!("Target module '{}' not found in include paths.", target))?
        } else {
            path.to_string()
        };

        if target_module.is_none() {
            warn_legacy_source(Path::new(&entry_path));
        }

        if target_module.is_none() {
            warn_legacy_source(Path::new(&entry_path));
        }

        if !Path::new(&entry_path).exists() {
            return Err(format!("Entry file '{}' not found.", entry_path));
        }

        if let Some(std_file) = self.resolve_path("std") {
            self.preload_macros_from_file(&std_file);
        }
        if self.verbose {
            println!("Compiling {}...", entry_path);
        }
        let mut global_metadata = HashMap::new();
        let (main_ast, main_metadata) = self.parse_file(&entry_path)?;
        merge_metadata(&mut global_metadata, main_metadata);

        let deps = self.collect_deps_from_ast(&main_ast);

        let canonical_entry = Path::new(&entry_path)
            .canonicalize()
            .unwrap_or_else(|_| Path::new(&entry_path).to_path_buf());

        let mut loaded_modules = Vec::new();
        let mut loaded_names = HashSet::new();
        let mut loaded_paths = HashSet::new();
        loaded_paths.insert(canonical_entry);

        // Auto-load standard library prelude if available.
        if let Some(std_file) = self.resolve_path("std") {
            let canonical_std = Path::new(&std_file)
                .canonicalize()
                .unwrap_or_else(|_| Path::new(&std_file).to_path_buf());
            if Path::new(&std_file).exists() && !loaded_paths.contains(&canonical_std) {
                let std_ast = self.parse_file(&std_file)?;
                merge_metadata(&mut global_metadata, std_ast.1);
                loaded_names.insert("std".to_string());
                loaded_paths.insert(canonical_std);

                let nested_deps = self.collect_deps_from_ast(&std_ast.0);
                self.resolve_import_deps(
                    &nested_deps,
                    &mut loaded_names,
                    &mut loaded_paths,
                    &mut loaded_modules,
                    &mut global_metadata,
                    &mut Vec::new(),
                )?;
                loaded_modules.push(LoadedModule {
                    name: "std".to_string(),
                    path: std_file,
                    ast: std_ast.0,
                });
            }
        }

        self.resolve_import_deps(
            &deps,
            &mut loaded_names,
            &mut loaded_paths,
            &mut loaded_modules,
            &mut global_metadata,
            &mut Vec::new(),
        )?;

        Ok(Program {
            main_ast,
            modules: loaded_modules,
            global_metadata,
            main_deps: deps,
        })
    }
}
