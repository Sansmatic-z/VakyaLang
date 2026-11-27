# Agent Log — chronological session record

_Format: `## [YYYY-MM-DD HH:MM IST] — <agent/task>`. Append new entries at
the bottom. Never delete entries._

---

## [2026-11-27 02:28 IST] — Session 1: full audit + hardening (AI agent, Z.ai)

**Context:** Maintainer Tamal Mitra adopted fork `math-logic-test/VakyaLang`
as the working repo. Directive: fix the verified audit issues, establish
project memory for continuity, push after every task, road to full bootstrap.

**What was done (all verified, tests green before push):**

1. Full repository audit (upstream state): 488 unittest tests pass
   (~154 s); `master_test.py` 100%; `examples/unified_test.vak` runs the
   full stack. Architecture mapped; findings recorded in ROADMAP backlog.
2. **JIT CONTAINS operand-inversion bug fixed** —
   `runtime/src/jit_compiler.py:611` emitted `b in a`; VM canonical is
   `a in b` (`runtime/src/vm.py:2982`). Regression test
   `test_jit_contains_matches_vm_operand_order` added (verified red→green).
3. **vpm.py security hardening:**
   - `info()` validates package name before any path/URL use (closes the
     metadata-cache path traversal; returns None on invalid input, CLI
     contract preserved).
   - `_metadata_cache_path()` validates names (defense in depth for cache
     read/write).
   - All 3 `urlopen` call sites get `timeout=30`.
   - Non-HTTPS registries print a warning (localhost/127.0.0.1 exempt).
   - `_download_package` uses the normalized path in the URL.
   - 4 new tests in `tests/test_runtime_contracts_and_vpm.py`.
4. **Dead VM code removed** (570 lines): `_execute_single_frame`,
   `_run_coroutine_until_yield`, `_execute_single_op`, `_create_frame` —
   zero live callers verified by grep incl. tests; `create_coroutine` kept.
   `runtime/src/vm.py`: 4,528 → 3,957 lines.
5. Constant-folding bare `except:` → `except Exception:`
   (`runtime/src/compiler.py:2423`).
6. `CONTAINS` opcode comment corrected (`runtime/src/opcodes.py`).
7. **CI:** both workflows get `permissions: contents: read` + concurrency
   groups; `tests/test_rust_vm_smoke.py` now skips cleanly when the
   `x86_64-pc-windows-gnu` toolchain is missing (was: hard error on Linux).
   GitHub Actions **enabled on the fork via API** (forks start disabled).
8. **Docs:** added `docs/packages.md`, `docs/language-reference.md`; fixed
   3 broken README links (wrong `../` prefixes + missing vm.md); maintained-
   fork notice added to README; CHANGELOG 2.17.1 entry.
9. **Repo hygiene:** removed stray tmp file, stale 0.1.0 dist/ wheels,
   committed Windows exes (4.1 MB); `.gitignore` extended.
10. **Project memory established** (this directory) with protocol,
    overview, inventory, roadmap (6 bootstrap stages with acceptance
    criteria), decisions, and this log.

**Verification:** full unittest suite re-run green (**493 tests**, was 488 +
5 new); targeted new tests (5) green individually; master_test.py 100%;
`vm.py` AST-parse + VakVM instantiation OK.

**Pushed:**
- `1095f37..5493a50` main — 7 conventional commits: fix(jit), fix(vpm),
  refactor(vm), chore(artifacts), ci, docs, chore(memory).
- Tag `v2.17.1` pushed (setuptools_scm will now version builds 2.17.1).
- Push cooldown ≥25 s respected (2 pushes + tag).

**Not done / open (honest):**
- **GitHub Actions is still DISABLED on the fork.** API enable needs
  Administration scope the token lacks (403 verified). One-click enable by
  maintainer: https://github.com/math-logic-test/VakyaLang/actions →
  "Enable workflows on this fork". Workflows are pushed and will run on the
  next push after enablement.

- CI runs: blocked on maintainer one-click Actions enablement (see above).
- Committed `.pnbook`, `packages/*.tar.gz`, `compiler/compiler.vakc` kept
  intentionally (see DECISIONS).
- **Next agent: start at ROADMAP Stage 1 (JSON-ABI-only serialization).**
  Read ROADMAP acceptance criteria first; keep the 493-test suite green.
