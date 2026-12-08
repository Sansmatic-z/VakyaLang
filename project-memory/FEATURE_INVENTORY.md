# Feature Inventory — VakyaLang

_Status legend: STABLE (tested, documented), EXPERIMENTAL (works but flagged
in docs), PLANNED (in roadmap). Never remove an entry; update its status._

## Language core — STABLE
- Devanagari-aware lexer: Devanagari digits ०–९, mixed-digit normalization,
  indent/bracket-aware line structure, `|>` continuations, multiline strings,
  comments `#`/`टीका`.
- Recursive-descent parser with multi-error aggregation; keyword-as-identifier
  demotion (lexer + parser dual mechanism).
- Compiler: ~100 node methods, macro expansion (`सूत्र`), constant folding,
  dead-code elimination, type-checker pass (2,266 ln).
- Bytecode: 68 opcodes; `.vakc` (pickle) + JSON ABI sidecar; ABI v1 documented
  in `docs/BYTECODE_ABI_V1.md`.
- VM: classes/OOP (`वर्ग`/`प्रारम्भ`), closures via Cell upvalues, generators,
  coroutines/async (`अतुल्यकालिक`/`प्रतीक्षा`, EventLoop 560 ln), exceptions
  (`प्रयत्न`/`दोष`/`अन्ततः`/`उत्क्षिप`), imports (4-path resolution), match
  (`प्रत्यभिज्ञा`), walrus, f-strings, vibhakti role keywords (0x90/0x91).
- Bilingual error reporting (`runtime/src/errors.py`): Devanagari/English,
  source snippets, "CognitiveFixer" suggestions.

## Standard library — STABLE
- 61 modules in `runtime/stdlib/` written in Vak: file I/O, math (`गणित`),
  threads (`धागा`), event loop, containers (`संग्रह`), colour library, JSON,
  regex, time, network, py_bridge (`पायथन_चलाओ`/`पायथन_मूल्यांकन`/
  `पायथन_आयात` — arbitrary host access, no gating: known security debt).

## Tooling — STABLE
- `vpm.py` package manager: init/install/list/remove/search/info/update,
  lockfile, cache, bundle builder (`dev/package_lib.py`), archive hardening
  (512 members / 64 MB / 16 MB per file, symlink rejection), name validation
  on all path/URL uses (hardened 2026-11-27).
- TUI (`runtime/src/tui.py`, `vak --tui`), REPL, LSP server
  (`runtime/tooling/lsp_server.py`), profiling (`runtime/tooling/`).
- `vak.py` CLI: run/compile/disassemble/branch/codex/rupantar/deep-meaning
  modes, atomic `.vakc` writes.

## Proof engine — STABLE
- Sansmatic: proofs, proof obligations, certificates, kernel
  (`tests/test_sansmatic_kernel.py` 56 tests). Integrated into compiler
  refinement checks.

## Graphics — STABLE (branch: chitrakala, default-on)
- ~22 `_chitra_*` canvas builtins; PNG encoder in pure Python
  (`runtime/src/bridge/chitrakala/`); sample art in repo root + `runtime/`.

## Translation/Codex — STABLE core, EXPERIMENTAL lab
- Codex pages: english_vak, math_logic, sanskrit_notation, vak_legacy,
  vak_module + `--codex` transform CLI. Branch-only pages in
  `universal_codex_lab` (20+ page modules).

## JIT — EXPERIMENTAL
- Opcode-allowlisted bytecode→Python transpiler; rejects unsupported
  bytecode; `VAK_EXPERIMENTAL_JIT=1`. CONTAINS operand bug fixed +
  regression-tested 2026-11-27.

## Rust VM — EXPERIMENTAL
- ~45 opcodes, JSON ABI input, exceptions partially, imports via Python
  fallback shell-out; no closures/async/vibhakti; README states parity
  honestly. Windows-bound smoke tests (skip cleanly on Linux CI since
  2026-11-27).

## Bootstrap compiler — EXPERIMENTAL
- Staged harness, SHA-verified determinism (5 stages); compiler.vak
  (1,713 ln) lexes/parses a subset natively, delegates full compile +
  serialization to Python. Loop caps 10,000. True fixed-point bootstrap:
  PLANNED (see ROADMAP).

## sanskrit_coder — STABLE (separate surface)
- Pāṇini/Nyāya REPL (`python -m sanskrit_coder.main`); ashtadhyayi.json
  (247,711 lines) + dhatupatha.json data; 6.1k ln Python.

## Infrastructure
- 2 GitHub Actions workflows (matrix 3.11–3.13 × ubuntu/windows, packaging,
  docker build), least-privilege permissions + concurrency (2026-11-27).
- Docker: python:3.12-slim, CMD master_test.py (CI-style container).
- Docs: 24 markdown files incl. GRAMMAR.md EBNF, packages.md,
  language-reference.md, runtime_status.md (honest stability matrix).
