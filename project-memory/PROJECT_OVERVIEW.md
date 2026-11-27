# Project Overview — VakyaLang

_Last verified: 2026-11-27 (session 1, full audit)._

VakyaLang (वाक्) is a Sanskrit/Devanagari programming language: lexer →
parser → bytecode compiler → stack VM, plus a package manager, proof engine
(Sansmatic), repair/translation system (Codex), TUI, LSP tooling, an
experimental JIT, and a native Rust VM subset. This repository
(`math-logic-test/VakyaLang`) is a maintained fork of
`Sansmatic-z/VakyaLang`; maintainer **Tamal Mitra**, original author
**Raj Mitra (Visionary RM)**.

## Verified status (2026-11-27)

- Full unittest suite: **488 tests, 0 failures** (2 skipped, ~154 s).
- `python master_test.py`: 100% pass, reports "PRODUCTION READY".
- `python vak.py examples/unified_test.vak`: full stack (core + Sansmatic +
  AtmaLipi + math stdlib) runs clean.
- Repo scale: ~600 tracked files; the Python VM alone is ~4.5k lines.

## Architecture (entry points → core)

```
vak.py (CLI 321 ln, also runtime/run.py)
  → runtime/src/interpreter.py (VakInterpreter, 571 ln) — pipeline orchestrator
    → runtime/src/code_transformer.py (English/Python source pre-rewrite)
    → runtime/src/lexer.py (419 ln, line/indent based, Devanagari-aware)
    → runtime/src/parser.py (1,819 ln, recursive descent, multi-error collect)
    → runtime/src/compiler.py (2,940 ln, ~100 per-node methods)
      pre-passes: macro_expander, constant folding, DCE, type_checker (2,266 ln)
    → runtime/src/bytecode.py (420 ln, 68 opcodes, pickle + JSON-ABI serializers)
    → runtime/src/vm.py (was 4,528 ln → 3,957 ln after dead-code removal)
```

Other major subsystems:

- **Package manager** `vpm.py` (~1,120 ln): manifest `vakya.json`, install
  into `वाक्_ग्रंथालय/`, lockfile `vakya.lock.json`, cache `.vak_cache/`.
- **Branch system** `branches/`: admission-validated plugin branches
  (chitrakala graphics, adaptive_rupantar, runtime_probe, tree_sentinel,
  universal_codex_lab). `branch.json` is data-only; entrypoint forced to
  `branches.<name>`; strict validation + quarantine.
- **Sansmatic proof engine** `sansmatic/` + `runtime/src/bridge/sansmatic.py`.
- **sanskrit_coder/** (~6.1k ln Python + 5.7 MB `ashtadhyayi.json` data):
  pure-stdlib REPL, entry `python -m sanskrit_coder.main`.
- **Native VM** `native/vakvm-rs` (Rust, serde/thiserror only, ~45 opcodes,
  reads JSON ABI): honest subset — no closures/async/vibhakti yet.
- **JIT** `runtime/src/jit_compiler.py` (881 ln): bytecode→Python transpiler
  behind an opcode allowlist; off unless `VAK_EXPERIMENTAL_JIT=1`.
- **Bootstrap** `compiler/bootstrap_compiler.py` + `compiler/compiler.vak`
  (1,713 ln Vak): staged bootstrap harness with SHA-verified artifacts.
  Currently delegates the full-language compile to Python via
  `पायथन_आयात("compiler.legacy_backend")`; native emitter covers a small
  subset (int literals, 15 keywords, loop caps ≤10,000). **Not yet genuine
  self-hosting** — see ROADMAP.

## Key conventions

- Language: Devanagari keywords with synonyms; English aliases for a few
  (`in`, `break`, …). Stdlib is 61 `.vak` modules under `runtime/stdlib/`.
- Versioning: setuptools_scm from git tags; fallback 2.17.0; CHANGELOG
  maintained per release.
- CI: two workflows (`.github/workflows/`) — full matrix suite + packaging;
  least-privilege `permissions`, concurrency groups. Actions were enabled on
  the fork on 2026-11-27 (forks start with Actions disabled).
- Tests: `python -m unittest discover -s tests -p "test_*.py"` (full),
  `python master_test.py` (end-to-end), `python vak_test_tree.py`.
