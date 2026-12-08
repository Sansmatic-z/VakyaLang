# Project Overview — VakyaLang

_Last verified: 2026-12-08 (Session 14 — main repo consolidation & CI hardening)._

VakyaLang (वाक्) is a Sanskrit/Devanagari programming language: lexer →
parser → bytecode compiler → stack VM, plus a self-hosting Vak-written
bootstrap compiler (`compiler/compiler.vak`), a single-binary native Rust VM
(`native/vakvm-rs`, `vak run`), package manager (`vpm.py`), proof engine
(Sansmatic), repair/translation system (Codex / वाक्य-रूपान्तर), TUI, LSP
tooling, an experimental JIT, and the Pāṇinian/Nyāya `sanskrit_coder` engine.

Canonical repository: [`Sansmatic-z/VakyaLang`](https://github.com/Sansmatic-z/VakyaLang)
(upgraded runtime, self-hosting bootstrap, and native VM parity merged from
`math-logic-test/VakyaLang`). Original architect: **Raj Mitra (Visionary RM)**;
maintainer: **Tamal Mitra**.

## Verified status (2026-12-08)

- `python3 master_test.py`: **5/5 suites PASS** (Bytecode VM 33/33 + CLI flags,
  Sanskrit Coder namespace check, `test_sanskrit_coder.py` 19/19,
  `examples/unified_test.vak` 4-layer integration, `sanskrit_coder.universal`).
- `python3 runtime/run_tests.py`: **33/33 `.vak` examples + CLI flags PASS**.
- Self-hosting bootstrap (B1–B10, B12): `compiler/compiler.vak` (6,372 ln)
  compiles the full 52-kind AST/emitter table and achieves a genuine fixed
  point on the Rust VM (`Gen1 == Gen2 == Gen3`, `bootstrap_compiler.py` Stages
  1–6). `native/vakvm-rs` embeds all 60 stdlib `.vak` modules and runs
  `.vakc` programs via `vak run` with zero Python installation required.
- Version & Release: tags synced (`v0.1.0`..`v2.18.0-bootstrap`), `v2.18.1`
  ready with cross-platform Windows/Linux CI fixes, GitHub Pages deployment
  (`vak_website/`), and automated tag-based Releases (`.github/workflows/release.yml`).

## Architecture (entry points → core)

```
vak.py (CLI, also runtime/run.py)
  → runtime/src/interpreter.py (VakInterpreter) — pipeline orchestrator
    → runtime/src/code_transformer.py (English/Python source pre-rewrite)
    → runtime/src/lexer.py (line/indent based, Devanagari digits ०–९)
    → runtime/src/parser.py (recursive descent, multi-error aggregation)
    → runtime/src/compiler.py (~100 per-node methods)
      pre-passes: macro_expander, constant folding, DCE, type_checker
    → runtime/src/bytecode.py (68 opcodes, JSON-ABI canonical .vakc + legacy pickle read)
    → runtime/src/vm.py (VakVM — stack VM, closures, async EventLoop, OOP, exceptions)

Self-hosting & Native Path:
compiler/compiler.vak (6,372 ln pure Vak compiler driver + 52-kind native emitter)
  → JSON-ABI .vakc (pure-Vak spec→ABI, JSON serializer, pure-Vak SHA-256)
  → native/vakvm-rs (Rust VM: vak + vakvm_exec + vakvm_inspect; 16 MiB stack thread;
                     60 embedded stdlib modules; full dialect + Chitrakala + Sansmatic +
                     AtmaLipi + regex + HTTP + JSON + cooperative threads + EventLoop + पायथन_* bridge)
```

Other major subsystems:
- **Package manager** `vpm.py`: manifest `vakya.json`, install into
  `वाक्_ग्रंथालय/`, lockfile `vakya.lock.json`, `.vak_cache/`, SHA256 digest
  verification, archive traversal/symlink/size hardening.
- **Branch system** `branches/`: admission-validated plugin branches
  (`chitrakala`, `adaptive_rupantar`, `runtime_probe`, `tree_sentinel`,
  `universal_codex_lab`). `branch.json` is data-only; entrypoint forced to
  `branches.<name>`; strict validation + quarantine.
- **Sansmatic proof engine** `sansmatic/` + `runtime/src/bridge/sansmatic.py` +
  Rust native `sansmatic.rs`.
- **sanskrit_coder/**: Pāṇinian Ashtadhyayi (`3,991` sutras) + Dhatupatha +
  Nyāya logic engine & REPL (`python -m sanskrit_coder.main`).
- **JIT** `runtime/src/jit_compiler.py`: opcode-allowlisted bytecode→Python
  transpiler; off unless `VAK_EXPERIMENTAL_JIT=1`.

## Key conventions

- Language: Devanagari keywords with synonyms + English aliases (`in`, `break`, etc.).
  Stdlib has 60+ `.vak` modules under `runtime/stdlib/`.
- Versioning: SemVer Git tags (`vX.Y.Z`) read by `setuptools_scm` (`pyproject.toml`);
  documented in `docs/VERSIONING.md`.
- CI/CD: 2 active GitHub Actions workflows in `.github/workflows/`
  (`python-reference-runtime.yml`, `sansmatic-production.yml`), plus
  ready-to-enable `pages.yml` and `release.yml` in `docs/workflows/`.
- Tests: `python master_test.py`, `python runtime/run_tests.py`,
  `python -m unittest discover -s tests -p "test_*.py"`, `python vak_test_tree.py`.
