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

- **2026-11-27 — `.vakc` container flipped to JSON-ABI; pickle write path
  removed (`to_bytes` → `to_abi_json().encode()`), pickle read path kept
  one release behind a DeprecationWarning.** Rationale: pickle loads are
  arbitrary-code execution; JSON also carries the nested `functions` map so
  compiled files are standalone-complete. Consequence: `.vakc` equals the
  `.meta.json` sidecar byte-for-byte — sidecar removal scheduled next
  release; any third-party tooling reading `.vakc` as pickle must switch to
  the ABI JSON (documented in `docs/BYTECODE_ABI_V1.md`).

- **2026-11-27 — vpm download integrity enforced:** SHA256 digests are
  verified when the registry publishes them (abort + cleanup on mismatch);
  installs abort when declared files fail to download (previously partial
  installs reported success). Consequence: remote installs from
  digest-less registries print an explicit warning — the upstream
  `vak-packages` repo should publish a `sha256` map per package
  (format documented in CHANGELOG 2.17.2).

- **2026-11-27 — `पायथन_चलाओ`/`पायथन_मूल्यांकन` gated behind
  `VAK_ALLOW_PYTHON_EXEC=1`; `पायथन_आयात` left open.** Verified zero usage
  of the exec/eval primitives in stdlib, examples, tests, and root .vak
  files. Rationale: they are direct RCE primitives reachable from any
  package; import gating would break `py_bridge.vak`/`kootlekh.vak` which
  import Python at load time. Consequence: allowlist-gating `आयात` is a
  Stage 6 follow-up requiring a stdlib refactor.

- **2026-11-27 — Push hygiene:** pushes via explicit token URL do not
  update `origin/main`, making pushed work look unpushed. Always `git
  fetch origin` (or push via the named remote) before trusting
  ahead/behind counts, and verify with the GitHub API when in doubt.

- **2026-12-08 — Main repository consolidation (`Sansmatic-z/VakyaLang`).**
  Upgrades developed and verified in `math-logic-test/VakyaLang` (PR #1 + tags
  `v2.17.1`, `v2.17.2`, `v2.18.0-bootstrap`) are consolidated onto
  `Sansmatic-z/VakyaLang` `main`. Original attribution to Raj Mitra (Visionary RM)
  is preserved across `NOTICE`, `CITATION.cff`, `LICENSE*`, `CONTRIBUTING.md`,
  and `README.md`, with Tamal Mitra recorded as active maintainer.
- **2026-12-08 — Cross-platform CI parity & 16 MiB Rust VM thread stack.**
  Windows GitHub Actions runners expose 8.3 short `%TEMP%` paths (`RUNNER~1` vs
  `runneradmin`) and a 1 MiB default main-thread stack (`0xC00000FD` on debug
  builds). Decision: `.resolve()` temporary paths in differential/TUI/bootstrap
  tests, use `Path.as_uri()` for `file://` registry tests, compare `math` repr
  dynamically against host `sys.executable`, and spawn `vak`/`vakvm_exec` VM
  execution on a 16 MiB stack thread (`VM_STACK_SIZE_BYTES = 16 * 1024 * 1024`).
- **2026-12-08 — Public repo memory boundary confirmed.** `Sansmatic-z/VakyaLang`
  is a public repository and the repo-scoped fine-grained PAT (`contents`,
  `workflows`, `pages`, `actions`) cannot create private repositories or gists.
  Consequence: `project-memory/` remains the canonical continuity store inside
  the repo and must NEVER contain tokens or private credentials; if an
  external private mirror is desired, the account owner must create a separate
  private repository in GitHub UI.
- **2026-12-08 — GitHub Workflows & Pages staged in `docs/workflows/`.**
  GitHub rejected pushing `.github/workflows/` (`refusing to allow a Personal
  Access Token to create or update workflow without workflow scope`) and
  returned `403` on `POST /pages`. Decision: never force invalid workarounds;
  keep the two existing CI workflows untouched in `.github/workflows/` so
  cross-platform CI fixes run immediately on push, stage `pages.yml`,
  `release.yml`, and upgraded CI YAML files in `docs/workflows/`, and document
  1-click enablement in `docs/WORKFLOW_SETUP.md`.

- **2026-12-08 — Author identity unified (`Raj Mitra = Tamal Mitra`).**
  Maintainer confirmed Raj Mitra and Tamal Mitra are the same person. Updated
  `README.md`, `NOTICE`, `CITATION.cff`, `pyproject.toml`, and `project-memory/`
  to `Raj Mitra (Tamal Mitra / Visionary RM)` while keeping every existing
  `Raj Mitra` copyright/test reference intact.
- **2026-12-08 — Exact LF byte preservation in `लेखन` (`vm.py`) and `vpm.py` downloads.**
  Python text mode without `newline=''` translated `
` → `
` on Windows,
  breaking byte-exact `.vakc` parity (24 tests) and `vpm.py` SHA256 verification
  on downloaded packages. Fixed at the runtime/package-manager source (`vm.py`
  `newline=''`, `vpm.py` binary write `'wb'`, `.gitattributes` LF policy).
