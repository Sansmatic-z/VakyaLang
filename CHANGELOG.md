# 📝 Changelog

All notable changes to **VakyaLang (वाक्)** will be documented in this file.

## [2.18.2] - 2026-12-08

### Windows Line-Ending Fixes, Active Workflows & Unified Author Attribution

- **Windows CRLF byte-parity fixes (`Sansmatic Production` green on Windows):**
  - `runtime/src/vm.py`: `लेखन` (`_write_file`) now opens text files with
    `newline=''`, preserving exact `
` line endings instead of silently
    converting `
` to `
` on Windows (restoring byte-exact `.vakc`
    and `.meta.json` parity with `vak.py`, `legacy_backend.py`, and Rust `fs::write`).
  - `vpm.py`: package file downloads now write raw HTTP response bytes (`'wb'`)
    so SHA256 verification does not break on Windows newline translation.
  - `tests/test_runtime_contracts_and_vpm.py`: test fixture writes `demo.vak`
    with `newline="\n"`.
  - `.gitattributes`: enforces LF (`eol=lf`) for source/data/config files and
    CRLF for `.bat`/`.ps1` scripts across OSes.
- **Workflows activated in `.github/workflows/`:**
  - Enabled `.github/workflows/pages.yml` (`vak_website/` GitHub Pages deploy),
    `.github/workflows/release.yml` (tag-triggered wheel/sdist + Linux/Windows
    native Rust binaries + GitHub Release), and updated
    `python-reference-runtime.yml` & `sansmatic-production.yml` (`fetch-depth: 0`,
    `workflow_dispatch`).
- **Unified Author Identity:** consolidated `Raj Mitra` and `Tamal Mitra`
  (`Raj Mitra (Tamal Mitra / Visionary RM)`) across `README.md`, `NOTICE`,
  `CITATION.cff`, `pyproject.toml`, and `project-memory/`.

## [2.18.1] - 2026-12-08

### Main Repository Consolidation, Cross-Platform CI Fixes, Pages & Release Automation

- **Merged upgrade line consolidated into `Sansmatic-z/VakyaLang`:** synced
  release tags (`v2.17.1`, `v2.17.2`, `v2.18.0-bootstrap`) from
  `math-logic-test/VakyaLang` and updated canonical repo identity, docs,
  and attribution (`Raj Mitra` original architect, `Tamal Mitra` maintainer).
- **Cross-platform CI fixes (Ubuntu & Windows):**
  - `tests/test_rust_vm_parity.py`: `test_pybridge_math_json_parity` now compares
    against host `repr(__import__("math"))` so dynamically-loaded `math`
    extensions on `actions/setup-python` pass cleanly alongside built-in builds.
  - `tests/test_runtime_contracts_and_vpm.py`: replaced `"file://" + reg_dir`
    with `Path(reg_dir).as_uri()` so Windows `file://` registry URIs work.
  - `tests/test_tui_environment.py`, `tests/test_b6_examples_differential.py`,
    `tests/test_native_emitter_differential.py`, `tests/test_bootstrap_compiler.py`,
    and `compiler/bootstrap_compiler.py`: resolved `TemporaryDirectory` paths
    (`.resolve()`) to eliminate Windows 8.3 short-path (`RUNNER~1` vs
    `runneradmin`) mismatches, and resolved `vakvm_exec.exe` on Windows.
  - `native/vakvm-rs/src/bin/vak.rs` & `vakvm_exec.rs`: spawned VM execution
    on a dedicated 16 MiB stack thread to prevent Windows 1 MiB main-thread
    stack overflow (`0xC00000FD`).
- **GitHub Governance, Workflows & Release Docs:**
  - Prepared `docs/workflows/pages.yml` (`vak_website/` GitHub Pages deploy),
    `docs/workflows/release.yml` (tag-triggered wheel/sdist + Linux/Windows
    native Rust binaries + GitHub Release), and updated workflow specs with
    `fetch-depth: 0` + `workflow_dispatch`, plus `docs/WORKFLOW_SETUP.md`
    (kept in `docs/workflows/` until `Workflows`/`Pages` PAT permissions are granted).
  - Added `.github/ISSUE_TEMPLATE/` (`bug_report.yml`, `feature_request.yml`,
    `config.yml`), `.github/PULL_REQUEST_TEMPLATE.md`, `.github/CODEOWNERS`,
    `.github/dependabot.yml`, `SUPPORT.md`, and `docs/VERSIONING.md`.
- **Project Memory Continuity:** updated `project-memory/` (`FEATURE_INVENTORY.md`,
  `PROJECT_OVERVIEW.md`, `DECISIONS.md`, `REMAINING_WORK.md`, `AGENT_LOG.md`)
  with full B1–B12 + Session 13 + Session 14 timestamped records.

## [2.18.0-bootstrap] - 2026-11-30

### Self-Hosting Compiler Fixed Point (B2–B10, B12) & External Audit Fixes

- **Full native compiler emitter (`compiler/compiler.vak`):** expanded from B1
  across B2–B6 to cover the full 52-kind AST/statement/expression emitter table,
  exceptions, classes, closures, comprehensions, async, and match statements,
  verified byte-identical/run-equivalent across the `examples/` corpus (32/32).
- **Fixed-point self-hosting (B7–B9):** `compiler/compiler.vak` compiles itself
  on the native Rust VM (`Gen1 == Gen2 == Gen3` hash-identical artifacts).
- **Single-binary native distribution (B10, B12):** `native/vakvm-rs` embeds
  all 60 stdlib modules (`embedded_stdlib.rs`) and ships `vak run <program.vakc>`
  with zero Python or on-disk stdlib dependencies.
- **External audit & performance fixes:** resolved `assemble` defaults parity,
  B6 `run_artifact` path handling, Python VM `CALL_METHOD` stack underflow,
  `with`/`साथ` `__exit__` cleanup, `√भू → भवति` conjugation, `vak --branch list`,
  VPM 404 reporting, and quadratic O(n²) string/constant-pool bottlenecks in the
  Rust VM and `compiler.vak`.

## [2.18.0] - 2026-11-28
### Stage 3 begins: the native emitter grows floats, strings, slicing (B1)
The Vak-written bootstrap compiler (`compiler/compiler.vak`) now handles a
wider slice of the language, verified byte-identical against the reference
Python compiler (`vak.py --compile`):
- **Float literals:** decimal parts (`३.१४`), bare-dot (`३.`), and exponent
  forms (`२.५e२`, `1E3`) lex exactly like `runtime/src/lexer.py` — same
  float-vs-int decision rule, same e/E backtrack when no digits follow.
- **String escapes:** `\n \t \r \\ \" \'` decoded in literals with the
  reference's exact escape map; unknown escapes keep the backslash verbatim;
  unterminated strings now raise the reference's
  `अपूर्ण तार (unterminated string)` error instead of silently swallowing
  the rest of the file.
- **String/list slicing:** `s[०:३]`, `s[१:]`, `s[::२]` parse into slice
  nodes and emit `MAKE_SLICE` + `INDEX_GET` with the reference's exact
  operand order (missing parts become null constants).
- **Unary minus:** `-४.२` parses (`--x` nests correctly) and emits
  `LOAD_CONST` + `NEG` like `_compile_UnaryExpr`.
- **Type-strict constant dedupe:** `add_constant`'s
  `type(existing) is type(value)` rule is now mirrored — `३` (int) and
  `३.०` (float) and `सत्य` (bool) no longer collide in the constant pool
  (previously `==` alone decided, so `सत्य` reused the `1` slot).
- **EOF crash fixes in the native lexer:** Vak's `और`/`अथवा` are eager
  (no short-circuit — verified by probe), so every
  `bound-check और source[index]` guard crashed with `string index out of
  range` when the file ended inside the scanned construct (digit at EOF,
  comment at EOF, unterminated string, dangling `< > = ! *`). All boundary
  guards now nest the index access inside the bound check. Programs without
  a trailing newline compile correctly through the native driver.
- Byte-parity: a program exercising floats, escapes, slicing, unary minus
  and arithmetic compiles to **byte-identical `.vakc` and `.meta.json`** via
  the native driver (source and compiled driver forms) and the reference
  compiler; run outputs are identical. `compiler.vakc` regenerated (harness
  re-verified: staged bootstrap complete). Note: the reference pipeline's
  constant folding is `optimize=False` by default, so the native emitter
  deliberately does not fold either — fold parity belongs to a later step if
  an optimize mode is ever ported.

## [2.17.3] - 2026-11-27
### Stage 2: Native VM scheduler and Python bridge (compiler-dialect parity)
- **Coroutines on the native VM:** `धारा`/`प्रतीक्षा` (MAKE_COROUTINE/AWAIT)
  materialize coroutines at async calls and run on a Python-parity event
  loop (tasks, timers, sleeps, waiter resolution, `run_until_complete`).
  Escaping exceptions propagate through nested awaits with Python's exact
  message and stack-trace shapes.
- **Cooperative threads on the native VM:** `धागा_शुरू` spawns green threads
  whose bodies are resumable coroutines; sleep interleaving matches the
  GIL-serialized order, and threads join at program end. The VM object graph
  stays `Rc`-based because the threads are cooperative, not OS threads.
- **Python bridge on the native VM:** `पायथन_आयात`, `पायथन_चलाओ`,
  `पायथन_मूल्यांकन` drive a persistent child Python interpreter
  (`native/vakvm-rs/pybridge_driver.py`, JSON lines, spawned lazily). Values
  cross as opaque object handles; wrapper kinds, error strings, `str`/`repr`
  forms, and the `VAK_ALLOW_PYTHON_EXEC` consent gate match
  `runtime/stdlib/py_bridge.py` exactly (verified by dedicated parity tests
  on both VMs).
- **CALL parity fix (both VMs now match):** the Python VM wraps every
  exception escaping a Python-callable callee as `Error calling builtin: …`
  — the native VM did not, so caught builtin errors differed between VMs.
  The native VM now applies the same wrap to builtin and bridge calls (Vak
  function frames, classes and bound methods stay unwrapped, as in Python).
- **Robustness:** `python3` joined the interpreter search candidates for the
  native import/bridge paths.

## [2.17.2] - 2026-11-27
### Stage 1: Safe `.vakc` Containers and Package Integrity
- **`pickle` is no longer written:** `vak.py --compile`, `vpm`'s bootstrap
  backend, and every other producer now emit `.vakc` as the JSON bytecode
  ABI (UTF-8, sorted keys, 2-space indent). JSON is safe to parse — the old
  pickle container meant loading an untrusted `.vakc` could execute
  arbitrary code.
- **Standalone-complete compiled files:** the JSON container embeds the
  nested `functions` map, so a compiled `.vakc` runs with no source file and
  no `.meta.json` sidecar (previously it needed the source or sidecar to
  rehydrate nested function bodies).
- **Legacy compatibility:** `Bytecode.from_bytes` auto-detects the container
  format; old pickle `.vakc` files still load for one release (with a
  `DeprecationWarning`) — recompile with `vak.py --compile` to migrate.
  The `.meta.json` sidecar is still written; it is now identical to the
  `.vakc` payload and scheduled for removal in the next release.
- **vpm download integrity:** registry-published SHA256 digests
  (package-level `sha256` map, or the `हैश` digest of single-file packages)
  are verified after download; installation aborts and cleans up on
  mismatch. Registries without digests produce an explicit warning.
  Declared files that fail to download now abort the install instead of
  silently producing a partial package.
- **Packager publishes digests:** `dev/package_lib.py` embeds a per-file
  `sha256` map in packaged metadata, and the stdlib bundle now declares its
  full file list so bundle installs are complete and verifiable.
- **Python-bridge exec gate:** `पायथन_चलाओ` (exec) and `पायथन_मूल्यांकन`
  (eval) execute arbitrary Python and are now disabled unless
  `VAK_ALLOW_PYTHON_EXEC=1` is set. Nothing in the standard library, the
  examples, or the test corpus uses them; `पायथन_आयात` stays available
  because the stdlib itself depends on it.
- **README security section** rewritten to match reality (no more
  "sandboxed execution" claim; documents the gate, digest verification, and
  the trust model).
- New regression tests: JSON container round-trip (byte-identical), legacy
  pickle loading, CLI compile-then-run parity, standalone `.vakc` execution,
  legacy-artifact error path, digest verification (match / mismatch /
  missing / incomplete), and the exec-consent gate.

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
