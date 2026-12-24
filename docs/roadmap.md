# Roadmap and implementation status

Lama currently has C99, C++20, Cranelift, and interpreter backends. Their supported language surfaces are not identical, and the standalone interpreter does not yet cover the full language. Backend and language claims should be read with those limits in mind.

## Implemented

- Compile-time validation and expression services, including a target-aware `@compile::backend()` and context-aware `@compile::is_comptime()`.
- Pattern macros with syntax matching, AST injection, `$`-local hygiene, expansion provenance, and bounded pattern backtracking.
- C99 and C++ code generation, plus Cranelift and interpreter execution paths for their supported subsets.
- Project manifests, CLI commands, and generated Windows/Linux release installers.

## Planned / deferred

- Pass-2 type-directed macro dispatch for same-shape typed captures (`R5`).
- A redesign of macro import/export and controlled core-syntax overloading; current `public macro` imports remain available.
- Lightweight `requires` and bounds-check-elision contracts inspired by verification-first languages.
- Memory-management and borrow-checking improvements, plus broader diagnostic improvements.
- A cross-platform benchmark harness based on repeatable median measurements; the current helper is a small Windows PowerShell experiment, not a general benchmark result.
- Full standalone interpreter support and general definition-site resolution of free macro identifiers across modules.

These items are planned work, not current compiler guarantees. See the [macro reference](language/macros.md) for precise implemented and deferred macro behavior.

