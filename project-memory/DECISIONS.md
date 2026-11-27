# Decision Log (append-only)

Format: `YYYY-MM-DD — decision — rationale — consequences.` Newest at bottom.

- **2026-11-27 — Fork adopted as working repo (`math-logic-test/VakyaLang`,
  branch `main`).** Upstream stays `Sansmatic-z/VakyaLang`; original author
  attribution (Raj Mitra) preserved everywhere; fork maintained by Tamal
  Mitra, announced via README notice. Consequence: upstream may drift; sync
  consciously, never force-push over upstream history without a decision.

- **2026-11-27 — Project memory lives in-repo at `project-memory/`.**
  Rationale: guarantees any agent (with repo access only) can continue
  work; the fork is public so a "secret" store is not achievable in-repo.
  Consequence: memory is public — never put credentials or private keys in
  it. A private companion repo was considered; fine-grained PAT lacks
  repo-creation scope (verify if maintainer wants it later).

- **2026-11-27 — Dead VM dispatch code removed
  (`_execute_single_frame`, `_run_coroutine_until_yield`,
  `_execute_single_op`, `_create_frame`; 570 lines).** Verified zero live
  callers (quarantine copies in `dev/quarantine/legacy_tools/` are separate
  files and untouched). `create_coroutine` KEPT (public API). Consequence:
  any future coroutine-single-step feature must be rebuilt on `_execute`
  semantics, not the removed divergent loops.

- **2026-11-27 — Committed build artifacts removed: stale 0.1.0
  dist/ wheels, `native/vakvm-rs/dist/*.exe` (4.1 MB), stray
  `compiler.vakc.meta.json.v4jmpb2f.tmp`.** `compiler/compiler.vakc` +
  `.meta.json` KEPT: bootstrap harness verifies against them and
  regenerates on demand. Consequence: `.gitignore` now blocks `dist/`,
  `*.exe`, `*.tmp`, `.vak_cache/`, `वाक्_ग्रंथालय/`.

- **2026-11-27 — Rust smoke suite skips (not fails) without the
  `x86_64-pc-windows-gnu` toolchain.** Rationale: the suite is
  Windows-bound by design; on Linux CI it must not turn red. Consequence:
  Linux CI exercises the Python surface; Windows dev preserves full parity
  testing.

- **2026-11-27 — Bootstrap strategy fixed as staged fixed-point** (JSON-ABI
  first → Rust VM dialect parity → native emitter → fixed point → native
  distribution). Full rationale in ROADMAP. Consequence: pickle removal is
  now Stage 1 because it blocks both security and the Rust path.
