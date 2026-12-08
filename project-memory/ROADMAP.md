# Roadmap — Road to a Real, Fully-Bootstrapped Language

_Goal: VakyaLang runs without Python at runtime, and its compiler is written
in Vak and compiles itself (fixed point). Maintainer: Tamal Mitra._

_Execution view: the step-by-step checklist we actively work is
`REMAINING_WORK.md` (B1–B12 bootstrap steps + W1–W13 ecosystem items +
H1–H3 hard blockers). Update it, not just this file, as work lands._

## Stage 0 — Baseline (DONE 2026-11-27)
- [x] Full audit; 488 tests green; verified determinism harness works.
- [x] Verified correctness bugs fixed (JIT CONTAINS), dead VM code removed.
- [x] vpm hardening pass 1 (name validation, timeouts, HTTPS warning).
- [x] CI hardened (permissions/concurrency/skip logic); **enablement pending**
      — forks ship with Actions disabled and the maintainer's token lacks
      Administration scope, so the one-click enable must be done in the UI:
      https://github.com/math-logic-test/VakyaLang/actions
- [x] Docs gaps filled; project memory established; v2.17.1 tagged.

## Stage 1 — JSON-ABI-only serialization (DONE 2026-11-27)
Replace pickle as the primary `.vakc` format (pickle = arbitrary-code-
execution on load; also blocked the Rust VM path).
- [x] Implement `Bytecode.from_abi_json` if absent; make JSON the canonical
      on-disk format (pickle loader kept one release for compatibility).
- [x] `vak.py --compile` writes `.vakc` as JSON; loader auto-detects format
      (`Bytecode.to_bytes` → JSON; `from_bytes` detects `{` vs pickle).
- [x] Migrate `compiler/legacy_backend.py` and `export_abi.py`
      (both were already going through `to_bytes`/`to_abi_json`; no change
      needed beyond the flip).
- [x] Update `compiler/compiler.vakc` + bootstrap tests to regenerate
      (regenerated as JSON; bootstrap harness compares fresh artifacts, so
      no hash pins existed).
- [x] Regression test: old pickle `.vakc` still loads; JSON `.vakc`
      round-trips byte-identically through `to_abi_json`/`from_abi_json`.
      Plus: standalone `.vakc` runs without source/sidecar; legacy pickle
      artifact without sidecar still reports missing nested bodies.
- **Acceptance met:** full suite green (498 tests); `vak.py
  examples/unified_test.vak --compile` then run of the compiled file
  produces identical output (covered by `test_cli_compile_then_run_compiled_file_identical_output`
  and the corpus).
- Follow-up (next release): stop writing the `.meta.json` sidecar (it is
  byte-identical to `.vakc` now) and drop the pickle read path.

## Stage 2 - Rust VM "compiler dialect" parity (DONE 2026-11-27)
The native VM executes everything the self-hosted compiler needs.
- [x] Compiler dialect defined explicitly: `docs/compiler-dialect.md`
      (values, arithmetic, bitwise, control flow, functions + closures,
      classes, exceptions, imports, builtins incl. file I/O; async /
      vibhakti / sansmatic / codex / graphics / python-bridge excluded).
- [x] Rust VM parity work (all verified against the Python VM):
      closures/upvalues (shared cells + abi.rs `closure_names` /
      `nonlocal_names` / `local_names`), nonlocal write-through, module_env
      namespace for imported functions (Python `module_env` mirror),
      BUILD_CLASS namespace snapshots, bitwise opcodes 0x18-0x1d, file I/O
      builtins (exists/read/write/delete/listdir/mkdir), floor division +
      divisor-signed modulo, float `//`, string-repeat semantics,
      bool-numeric equality, operand-returning and/or, last-wins
      BUILD_DICT, repr() quoting inside containers, Python
      `list.pop(index)` semantics for the Sanskrit pop names, numeric-aware
      sort, int overflow guards, `VAKVM_TRACE` opcode tracing, partial
      output on native errors, imported-module output suppression (Python
      `suppress_output` parity), `chr`-builtin Sanskrit alias, global-name-
      first LOAD order (global counters).
- [x] Python VM fix found by the differential harness: BUILD_DICT inserted
      dict literals in REVERSED source order (pop-order); now source order.
      `compiler/compiler.vakc` regenerated (loop-cap removal changes it).
- [x] Removed the 10,000-iteration loop caps in `compiler.vak` (7 caps +
      digit-scan cap; every loop keeps its structural position bound).
- [x] Parity tests: `tests/test_rust_vm_parity.py` (13-file dialect corpus
      + closure/bitwise/file-IO unit parity) wired into CI
      (python-reference-runtime workflow); harness builds the host
      toolchain, skips gracefully without cargo; differential corpus
      runner kept in the workspace (`scripts/parity_check.py`).
- **Acceptance:** 27/33 corpus programs run byte-identically on Python VM
  and Rust VM (2026-11-27, session 5 completion pass): the whole pure
  dialect + the ported subsystems — graphics `_chitra_*` (incl. PNG with a
  hand-rolled inflate), sansmatic proof engine, AtmaLipi, dharma/nyaya/
  karaka/padartha, tagged unions + `__match_pattern__`, result tuples, the
  pure-Vak event loop, macros, HTTP (`http://`), regex subset, JSON, the
  `_math_*` family. The 6 excluded files need the codex/rupantar subsystems
  (which require a Rust-side Vak front-end for output validation — Stage-3
  scale) or are non-deterministic in the Python VM itself (py_bridge,
  kootlekh use random/timestamps; byte-parity impossible even Python-vs-
  Python). See AGENT_LOG session 5 for the complete list.
- Known native limitation: i64 ints (no bigint); overflow raises instead
  of silently wrapping. Documented in `docs/compiler-dialect.md`.

## Stage 3 — Grow the native emitter in `compiler.vak` (DONE 2026-11-29; re-verified 2026-11-30)
- [x] Extend the Vak-written emitter from the 15-keyword/int-only subset to
      the full compiler dialect (floats, strings, lists/dicts, try/throw,
      classes, closures, comprehensions, async, match).
- [x] Compiler written in Vak compiles the **full language** bytecode ISA —
      full 52-kind table matching `runtime/src/compiler.py` 1:1.
- **Acceptance met:** 32/32 `examples/` pass differential compile & run equivalence
  (`tests/test_b6_examples_differential.py`).

## Stage 4 — Fixed-point bootstrap (DONE 2026-11-29; re-verified 2026-11-30)
- [x] `compiler.vak` compiled once by Python runs on the Rust VM, compiles
      `compiler.vak` source itself, artifact hash == Python-compiler artifact hash.
- [x] Reproducible: `Gen1 == Gen2 == Gen3` hash-identical on the native Rust VM.
- **Acceptance met:** `python compiler/bootstrap_compiler.py` Stage 6 passes.

## Stage 5 — Native distribution (B10 + B12 DONE 2026-11-29; B11 deferred per D1)
- [x] Ship single binary: Rust VM + embedded 60-module stdlib + `.vakc` loader;
      `vak run program.vakc` with no Python installed (`scripts/native_acceptance.sh` PASS).
- [ ] Memory-management collector for cyclic `Rc/RefCell` objects (B11 —
      decision documented in `REMAINING_WORK.md`, cycle collector deferred until
      long-running daemon workload requires it).

## Stage 6 — "Real language" polish (parallel track)
- [ ] vpm: lockfile enforcement + real `^`/`~`/`*` constraint resolution
      (currently pins are decorative for remote packages). SHA256
      verification of registry-published digests landed in 2.17.2; the
      upstream `vak-packages` registry must now publish digests for every
      package.
- [x] Gate `पायथन_चलाओ`/`पायथन_मूल्यांकन` behind `VAK_ALLOW_PYTHON_EXEC=1`
      (done 2026-11-27, zero stdlib/example/test impact). Follow-up: gate
      `पायथन_आयात` with an allowlist — requires refactoring `py_bridge.vak`
      and `kootlekh.vak`, which import Python modules at load time.
- [ ] HTTP builtins: stop returning error strings; raise catchable errors.
- [ ] Performance: precompute per-Bytecode frozensets in VM hot path;
      O(1) constant pool.
- [ ] Optional: C transpiler or Cranelift backend for native codegen.
- [ ] Package registry content (vak-packages repo), website, more docs.

## Backlog (from 2026-11-27 audit, priority order)
1. Stage 1 (above) — also closes the pickle security hole.
2. `runtime_catalog.py:756` builtin-index returns 0 for unknown names —
   make it raise; currently masked because CALL_BUILTIN is never emitted.
3. `_get_builtin_index` dead code in compiler.py.
4. `vm.py` `_init_builtins` mutates sys.path on every VM construction.
5. Committed artifacts still tracked: `compiler/compiler.vakc(.meta.json)`
   (kept intentionally — bootstrap harness expects it), `packages/*.tar.gz`,
   `.pnbook` (dev-log; keep or move into project-memory).
6. `sanskrit_coder/data/*.json` (6.1 MB) → separate data package.
7. SHA-pin GitHub Actions; dedupe the two workflows.
8. Frontend unit tests: dedicated `tests/test_lexer.py`, `tests/test_parser.py`.
