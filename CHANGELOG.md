# 📝 Changelog

All notable changes to **VakyaLang (वाक्)** will be documented in this file.

## [2.17.1] - 2026-11-27
### Correctness, Package Manager Hardening, and Repo Hygiene
- **Fixed a JIT correctness bug:** the JIT tier emitted `CONTAINS` with
  inverted operands (`b in a` instead of `a in b`), so membership tests
  returned wrong results under `VAK_EXPERIMENTAL_JIT=1`. Regression test added.
- **VakPack security hardening:** package names are now validated before
  touching any filesystem path or URL (fixes a metadata-cache path traversal
  reachable via `vpm info`); all registry requests carry a 30 s timeout;
  non-HTTPS registries are warned about (local test endpoints exempt); the
  package-file download URL uses the normalized path.
- Removed ~570 lines of dead VM dispatch code (`_execute_single_frame`,
  `_run_coroutine_until_yield`, `_execute_single_op`, `_create_frame`) that
  had silently diverged from the canonical interpreter loop.
- Constant folding no longer catches `KeyboardInterrupt`/`SystemExit`.
- Corrected the `CONTAINS` opcode documentation comment.
- CI: both workflows declare least-privilege `permissions` and job
  concurrency; the Windows-bound Rust VM smoke suite skips cleanly when the
  `x86_64-pc-windows-gnu` toolchain is unavailable instead of failing.
- Docs: added `docs/packages.md` and `docs/language-reference.md`; fixed
  broken README links; added maintained-fork notice.
- Repo hygiene: removed stray temp file, stale 0.1.0 distributions, and
  committed Windows executables from git; extended `.gitignore`.
- Added `project-memory/` — chronological engineering memory and bootstrap
  roadmap for agent continuity.

## [2.17.0] - 2026-04-01
### Architecture, Verification, and Language Integration
- Added a protected branch admission/runtime model so optional systems can integrate without weakening the Vak trunk.
- Hardened Sansmatic trust boundaries, added a real additive kernel foundation, and connected refinement constraints into compile-time type checking.
- Enforced runtime contracts in the Python VM for typed parameters, returns, and Sansmatic-backed refinement checks.
- Improved Vak-facing error reporting, REPL behavior, VPM package safety/import reliability, and Chitrakala Devanagari text rendering.
- Expanded the example and verification surface with graphics showcases, manual negative checks, and tree-wide regression coverage.

## [0.1.0] - 2026-03-08
### Initial Research & Core Release
- **Vāk Language Runtime:**
  - Full Devanagari-aware Lexer and recursive descent Parser.
  - Tree-walk Interpreter with lexical scope and closures.
  - Initial implementation of stack-based Virtual Machine and Bytecode Compiler.
  - Support for Classes (`वर्ग`), OOP, and Error Handling (`दोष`).
  - System bridge for File I/O and OS access.
- **Sanskrit Coder Engine:**
  - Arithmetic and algebraic execution through natural Sanskrit commands.
  - Formula lookup database (Physics, Geometry).
  - Nyāya logic engine (*Pañcāvayava* syllogism).
  - Pāṇinian grammar lookup (*Vibhakti*, *Lakāra*).
- **Documentation & Examples:**
  - Formal EBNF Grammar specification (`GRAMMAR.md`).
  - 10+ example programs demonstrating functional and OOP features.
  - 100% test pass rate for Sanskrit Coder core modules.

---
**Author:** Raj Mitra (Visionary RM)
