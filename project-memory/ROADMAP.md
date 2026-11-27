# Roadmap — Road to a Real, Fully-Bootstrapped Language

_Goal: VakyaLang runs without Python at runtime, and its compiler is written
in Vak and compiles itself (fixed point). Maintainer: Tamal Mitra._

## Stage 0 — Baseline (DONE 2026-11-27)
- [x] Full audit; 488 tests green; verified determinism harness works.
- [x] Verified correctness bugs fixed (JIT CONTAINS), dead VM code removed.
- [x] vpm hardening pass 1 (name validation, timeouts, HTTPS warning).
- [x] CI hardened (permissions/concurrency/skip logic); **enablement pending**
      — forks ship with Actions disabled and the maintainer's token lacks
      Administration scope, so the one-click enable must be done in the UI:
      https://github.com/math-logic-test/VakyaLang/actions
- [x] Docs gaps filled; project memory established; v2.17.1 tagged.

## Stage 1 — JSON-ABI-only serialization (NEXT)
Replace pickle as the primary `.vakc` format (pickle = arbitrary-code-
execution on load; also blocks the Rust VM path).
- [ ] Implement `Bytecode.from_abi_json` if absent; make JSON the canonical
      on-disk format (pickle loader kept one release for compatibility).
- [ ] `vak.py --compile` writes `.vakc` as JSON; loader auto-detects format.
- [ ] Migrate `compiler/legacy_backend.py` and `export_abi.py`.
- [ ] Update `compiler/compiler.vakc` + bootstrap tests to regenerate.
- [ ] Regression test: old pickle `.vakc` still loads; JSON `.vakc` round-trips
      byte-identically through `to_abi_json`/`from_abi_json`.
- **Acceptance:** full suite green; `vak.py examples/unified_test.vak --compile`
  then run of the compiled file identical output.

## Stage 2 — Rust VM "compiler dialect" parity
The native VM must execute everything the self-hosted compiler needs.
- [ ] Define the **compiler dialect** explicitly (the subset the compiler is
      written in): lists, dicts, strings, ints+floats, while/for, if,
      functions, exceptions (try/throw), file I/O builtins. NO async, NO
      vibhakti, NO macros needed.
- [ ] Rust VM: closures/upvalues (extend `abi.rs` model first), full
      exception handler stack semantics, float ops parity, string ops,
      BUILD_STRING, file I/O builtins, FOR_ITER robustness.
- [ ] Remove the 10,000-iteration loop caps in `compiler.vak` (they exist
      only because of the Python-hosted VM).
- [ ] Parity tests: run `tests/master_test.vak` corpus on both VMs.
- **Acceptance:** every `.vak` file in `compiler/` + stdlib subset needed by
  the compiler runs identically on Python VM and Rust VM.

## Stage 3 — Grow the native emitter in `compiler.vak`
- [ ] Extend the Vak-written emitter from the 15-keyword/int-only subset to
      the full compiler dialect (floats, strings, lists/dicts, try/throw,
      classes if needed).
- [ ] Compiler written in Vak compiles the **full language** bytecode ISA —
      the Python compiler (2,940 ln) is the spec to match.
- **Acceptance:** for every example in `examples/`, compiler.vak output
  bytecode is functionally equivalent (same run output) to Python compiler
  output.

## Stage 4 — Fixed-point bootstrap (the milestone)
- [ ] compiler.vak compiled once by Python runs on the Rust VM, compiles
      compiler.vak source itself, artifact hash == Python-compiler artifact
      hash (extend `_assert_matching_artifacts`).
- [ ] Reproducible: 3 consecutive generations all hash-identical.
- **Acceptance:** `python compiler/bootstrap_compiler.py` extended with
  Stage 6 fixed-point check passes; Python needed only once, ever.

## Stage 5 — Native distribution (users leave Python)
- [ ] Ship single binary: Rust VM + embedded stdlib (61 .vak modules) +
      `.vakc` loader; `vak run program.vakc` with no Python installed.
- [ ] Memory-management decision for long-running processes (Rc/RefCell
      cycle leaks today): cycle collector or arena.
- **Acceptance:** fresh machine (no Python) runs unified_test from `.vakc`.

## Stage 6 — "Real language" polish (parallel track)
- [ ] vpm: SHA256 verification against registry metadata + lockfile
      enforcement; real `^`/`~`/`*` constraint resolution (currently pins are
      decorative for remote packages).
- [ ] Gate `पायथन_*` builtins behind explicit consent flag (breaking-change
      flag to maintainer before doing it).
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
