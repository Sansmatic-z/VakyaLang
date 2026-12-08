# Feature Inventory — VakyaLang

_Last verified: 2026-12-08 (Session 14). Status legend: STABLE (tested, documented), EXPERIMENTAL (works, explicitly scoped/documented), DEFERRED/OPEN (tracked in REMAINING_WORK.md). Never remove or downgrade an existing capability._

## Language Core & Python Reference Runtime — STABLE

- **Devanagari-aware Lexer (`runtime/src/lexer.py`):** Devanagari digits `०–९`, mixed-digit normalization, indent/bracket-aware line structure (`()`/`[]`/`{}`), `|>` continuations, multiline strings, `#`/`टीका` comments, keyword-as-identifier context demotion (after `.`/decl tokens and before `(`).
- **Parser (`runtime/src/parser.py`):** Recursive-descent parser with multi-error aggregation, dual keyword-demotion, ternary expressions, walrus (`:=`), f-strings, pattern matching (`प्रत्यभिज्ञा`), slices (`[a:b:c]`), type hints, comprehensions, async/generators.
- **Compiler (`runtime/src/compiler.py`):** ~100 AST node methods, `सूत्र` macro expansion (`macro_expander`), constant folding (`optimize=True`), dead-code elimination, static/refinement type checker (`type_checker`), Sansmatic proof integration.
- **Bytecode & JSON-ABI Container (`runtime/src/bytecode.py`, `docs/BYTECODE_ABI_V1.md`):** 68 opcodes; JSON-ABI canonical `.vakc` + `.meta.json` sidecar; backward-compatible legacy pickle reader behind `DeprecationWarning` (pickle write path retired).
- **Python Stack VM (`runtime/src/vm.py`):** Classes/OOP (`वर्ग`/`प्रारम्भ`), closures with shared `Cell` upvalues (`अस्थानिक`/`वैश्विक`), generators, coroutines/async (`अतुल्यकालिक`/`प्रतीक्षा`, `EventLoop`), cooperative threads (`धागा_शुरू`), exceptions (`प्रयत्न`/`दोष`/`अन्ततः`/`उत्क्षिप`), context managers (`साथ` with `__enter__`/`__exit__` + legacy `बंद_कर` fallback), 4-path module imports, `प्रत्यभिज्ञा` match, vibhakti role keywords (`0x90`/`0x91`).
- **Bilingual Error Reporting (`runtime/src/errors.py`):** Devanagari/English diagnostics, source snippets, `CognitiveFixer` suggestions.

## Self-Hosting Bootstrap Compiler (`compiler/compiler.vak`) — STABLE (Fixed-Point Verified)

- **6,372-line pure-Vak compiler (`compiler/compiler.vak`):**
  - Full Devanagari/ASCII lexer & recursive-descent parser with context-sensitive keyword demotion.
  - Full 52-kind AST/statement/expression native emitter matching `runtime/src/compiler.py` 1:1 (B1–B6: floats, string escapes, slicing, unary ops, containers/comprehensions, membership/logical ops, compound assignment, `try/catch/finally/raise`, classes/OOP, closures/upvalues, `break/continue`, multi-value print, `const`, `nav`/new calls, `with`, generators/async, match/tagged unions, default args, varargs/unpacking).
  - Pure-Vak `spec → ABI` serializer, pure-Vak JSON writer, and pure-Vak SHA-256 (`B7–B9`).
  - Hoisted length checks and `list(source)` char indexing (`O(n)` instead of `O(n²)`).
  - Verified fixed point (`Gen1 == Gen2 == Gen3` on the Rust VM via `compiler/bootstrap_compiler.py` Stage 6) and 32/32 `examples/` differential parity (`tests/test_b6_examples_differential.py`).

## Native Rust VM & Single-Binary Distribution (`native/vakvm-rs`) — STABLE / SHIPPED (B10, B12)

- **Binaries (`src/bin/`):**
  - `vak` CLI (`vak run <program.vakc>` / `vak <program.vakc>`): runs precompiled `.vakc` artifacts with **zero Python** and **zero on-disk stdlib** required.
  - `vakvm_exec`: direct ABI runner used by parity & Stage-6 fixed-point harnesses.
  - `vakvm_inspect`: JSON-ABI bytecode inspector.
  - Dedicated **16 MiB VM execution thread stack** (`VM_STACK_SIZE_BYTES = 16 * 1024 * 1024`) preventing Windows 1 MiB main-thread stack overflow (`0xC00000FD`).
- **Embedded Stdlib (`src/embedded_stdlib.rs`):** All 60 stdlib `.vak` modules embedded into the binary (machine-checked by `scripts/native_acceptance.sh`).
- **Full-Dialect & Subsystem Parity (`src/vm.rs`, `src/*.rs`):**
  - Closures/shared upvalues, `module_env` namespaces, OOP classes, exceptions, bitwise ops, `LOAD_CONST`/defaults RefCell memoization (`O(1)`), ASCII fast paths for `len`/string indexing.
  - Coroutines (`धारा`/`प्रतीक्षा` event loop) & cooperative threads (`धागा_शुरू`).
  - Ported native subsystems: `chitrakala.rs` (canvas + pure-Rust PNG), `sansmatic.rs` (proof engine), `atmalipi.rs`, `semantic.rs` (dharma/nyaya/karaka/padartha), `regex_engine.rs`, `http_client.rs` (`http://`), JSON, `_math_*` family.
  - Persistent `पायथन_*` bridge (`pybridge_driver.py`) for `पायथन_आयात` parity; CPython-exact `ZeroDivisionError` messages; `64-bit` signed `i64` arithmetic with explicit overflow errors.
- **Known Native Boundaries (documented honestly):**
  - **B11 Memory Collector:** `Rc<RefCell<...>>` cycles leak linearly (~650 B/cycle on cyclic closure stress); cycle collector/arena remains **DEFERRED** per `DECISIONS.md`.
  - **H2 Native TLS:** `https://` in `जाल_*` is unsupported without a TLS crate under the zero-third-party-runtime policy (`http://` works).

## Standard Library (`runtime/stdlib/`) — STABLE

- **60+ `.vak` modules:** File I/O, math (`गणित`), threads (`धागा`), async event loop, containers (`संग्रह`), color library (`रंग_पुस्तकालय`), geometry (`रेखा_गणित`), JSON, regex, time, HTTP (`जाल`), crypto/hashing (`कूटलेख`), `py_bridge` (`पायथन_चलाओ`/`पायथन_मूल्यांकन` gated by `VAK_ALLOW_PYTHON_EXEC=1`).

## Tooling, CLI, Package Manager & Extensions — STABLE

- **`vak.py` / `runtime/run.py`:** `run`, `--compile`, `--disassemble`, `--branch`, `--codex`, `--rupantar`, `--deep-meaning`, `--tui`, atomic `.vakc` writes.
- **`vpm.py` Package Manager:** `init`, `install`, `list`, `remove`, `search`, `info`, `update`; `vakya.json` manifest + `vakya.lock.json` lockfile + `.vak_cache/`; bundle builder (`dev/package_lib.py`); archive hardening (512 members / 64 MB / 16 MB per file, symlink rejection, path traversal rejection); SHA256 digest verification (aborts on mismatch, honest warnings when digest-less, honest HTTP 404 distinction vs empty search).
- **TUI (`runtime/src/tui.py`), REPL, LSP (`runtime/tooling/lsp_server.py`), Profiler (`runtime/tooling/profile_runtime.py`).**
- **Sansmatic Proof Engine (`sansmatic/`):** Forward/backward inference, proof obligations, certificates, kernel (`tests/test_sansmatic_kernel.py`).
- **Graphics (`branches/chitrakala`):** ~22 `_chitra_*` canvas builtins + pure-Python/Rust PNG encoder.
- **Codex & Rupantar (`runtime/src/codex/`, `runtime/src/rupantar.py`):** Conservative repair + multi-language translation pages (`english_vak`, `math_logic`, `sanskrit_notation`, `vak_legacy`, `vak_module`, plus `branches/universal_codex_lab`).
- **`sanskrit_coder/`:** Pāṇini Ashtadhyayi (`3,991` sutras, `ashtadhyayi.json`), Dhatupatha (`√भू → भवति`, `√पठ् → पठति`), Nyāya logic & Shulba math REPL.
- **Experimental JIT (`runtime/src/jit_compiler.py`):** Opcode-allowlisted bytecode→Python transpiler behind `VAK_EXPERIMENTAL_JIT=1` with explicit fallback.

## Infrastructure, CI/CD, Docs & Governance — STABLE

- **GitHub Actions Workflows (`.github/workflows/`):**
  - `python-reference-runtime.yml`: Ubuntu + Windows (`3.11`, `3.12`) tests + `sdist`/`wheel` build + `twine check`.
  - `sansmatic-production.yml`: Ubuntu + Windows (`3.11`, `3.12`, `3.13`) full `unittest` discovery + `master_test.py` + Docker build.
  - `docs/workflows/pages.yml` & `docs/workflows/release.yml`: Ready-to-enable GitHub Pages (`vak_website/`) and tag-triggered release workflows (awaiting `Workflows`/`Pages` token scope or 1-click UI copy into `.github/workflows/`, per `docs/WORKFLOW_SETUP.md`).
- **Community, Licensing & Versioning:** `LICENSE` / `LICENSE_AGPL` (AGPL-3.0), `LICENSE_APACHE` (Apache-2.0), `NOTICE` (Raj Mitra original author, Tamal Mitra maintainer), `CITATION.cff`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `SUPPORT.md`, `docs/VERSIONING.md`, `.github/ISSUE_TEMPLATE/`, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/CODEOWNERS`, `.github/dependabot.yml`.
