# 📝 Changelog

All notable changes to **VakyaLang (वाक्)** will be documented in this file.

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
