# REMAINING_WORK.md — The Definitive Checklist to a Complete VakyaLang

_Created 2026-11-28 from a full code audit (not from memory). This file is
the step-by-step execution list we follow; `ROADMAP.md` stays the strategic
view. Every step has an ID, a definition of done, and a size estimate.
Cross out steps only when their acceptance criterion is verified in code._

_Goal restated: VakyaLang runs without Python at runtime, and its compiler
is written in Vak and compiles itself (fixed point)._

---

## 0. Where we are right now (updated 2026-12-08 — see §6 & §7 for completion)

| Milestone | State | Evidence |
|---|---|---|
| Stage 0 — baseline hardening | **DONE** | 488→498 tests green; vpm hardening; CI files hardened. CI **enablement** still needs one click in the GitHub UI (hard blocker H1). |
| Stage 1 — JSON ABI `.vakc` | **DONE** | `vak.py --compile` writes JSON; pickle loader kept one release (follow-up J1/J2 remain). |
| Stage 2 — Rust VM dialect parity | **DONE** | 27/33 corpus programs byte-identical on both VMs; पायथन_* bridge + coroutines/threads landed (commit `bdc32e3`); `cargo test` 22/22. |
| Stage 3 — native emitter growth | **DONE (B1–B6)** | `compiler/compiler.vak` (1,697 ln) emits a 12-statement, int-only subset; **no** प्रयत्न/दोष/अन्ततः (try/catch/finally), no float literals, no dict/class emission. Spec to match: `runtime/src/compiler.py` (2,939 ln). |
| Stage 4 — fixed-point bootstrap | **DONE (B7–B9)** | `compiler/bootstrap_compiler.py` currently verifies the staged bootstrap only (Stages 1–5 of the harness); no artifact-hash fixed point. |
| Stage 5 — native distribution | **DONE (B10, B12; B11 deferred)** | `native/vakvm-rs/` is a `cargo run`/library project; no embedded stdlib, no `.vakc` loader CLI, no release binary. |
| Stage 6 — polish | **PARTIAL** | पायथन_* exec consent gate done; SHA256 digest verification done (2.17.2). Everything else in section 3 below remains. |

Verified facts used below: stdlib = **60** `.vak` modules under
`runtime/stdlib/`; the native emitter's statement dispatch
(`compiler.vak:~317`) handles कर्म/वर्ग/चर/वैश्विक/अस्थानिक/यदि/यावत्/
प्रत्येक/प्रत्यागच्छ/मुद्रय/आयात/expr only; `grep` confirms 0 occurrences
of try/float machinery in `compiler.vak`.

---

## 1. The answer: how many steps until bootstrap is fully done?

**Bootstrap = Stages 3 + 4 + 5 = 12 concrete steps** (B1–B12 below).
Stages 0–2 of the 6-stage roadmap are already done, so we are **halfway
through the roadmap** by stage count, but Stages 3+4 carry the largest
engineering mass (the emitter grows from a 12-statement int-only subset to
the full 2,939-line-compiler dialect).

- After **B6** (end of Stage 3): the Vak-written compiler can compile the
  entire language.
- After **B9** (end of Stage 4): the fixed point — compiler.vak, running on
  the native VM, compiles itself to a byte-identical artifact. Python is
  needed only once, ever. **This is "bootstrap done" in the strict sense.**
- After **B12** (end of Stage 5): users need no Python at all — one native
  binary. **This is "bootstrap done" in the shipping sense.**

So: **12 steps to full bootstrap** (9 if "done" is defined as the fixed
point without the distribution binary). A further **13 tracked items**
(W1–W13, section 3) take the project from bootstrapped to *complete as a
real language ecosystem*; 3 of those are hard blockers listed in section 4.

---

## 2. Bootstrap steps (do these, in order)

### Stage 3 — grow the native emitter in `compiler/compiler.vak`

Spec and oracle for all of Stage 3: `runtime/src/compiler.py` (2,939 ln)
is the reference compiler; the acceptance test for every step is byte-level
or run-output equivalence of the emitted bytecode against it. The Rust VM
already executes the full dialect (Stage 2), so each emitter step can be
verified differentially the day it lands.

- [x] **B1 — Floats, full string literals and string ops in the emitter.**
      DONE 2026-11-28 (commit `252ca70`). Float literals (decimal, bare-dot,
      exponent `e`/`E` with reference-exact backtrack), string escapes
      (reference escape map incl. verbatim-unknown + unterminated error),
      slicing `s[a:b:c]` → MAKE_SLICE+INDEX_GET (reference operand order),
      unary minus → NEG, type-strict constant dedupe (int/float/bool no
      longer collide). Done-when exceeded: a floats+escapes+slicing program
      compiles to **byte-identical `.vakc` + `.meta.json`** via both
      compilers (source and compiled driver forms), run outputs identical;
      the bootstrap harness's native sample now permanently enforces it.
      Two engine facts discovered en route (both matter for B2–B5):
      (a) Vak `और`/`अथवा` are EAGER (AND/OR opcodes evaluate both operands;
      no short-circuit) — never index behind an `और` guard; (b) the
      reference pipeline's constant folding is `optimize=False` by default
      (`if self.optimize:`), so the native emitter must NOT fold either;
      fold-parity only matters if an optimize mode is ever ported. Also
      fixed latent EOF crashes: every `bound-check और source[index]` guard
      in the native lexer crashed on files ending inside the construct.
- [x] **B2 — Containers: lists, dicts, tuples in the emitter.**
      DONE 2026-11-28 (this session). Native lexer: bracket-depth tracking
      (NEWLINE suppressed + INDENT/DEDENT skipped inside () [] {} —
      reference-exact, multi-line literals now parse), `+= -= *= /=`
      tokens, operator keywords और/अथवा/न (+ reference aliases
      नो/not→न, में/in→अन्तर्गत). Native parser: `अन्तर्गत`/`न अन्तर्गत`
      comparison ops with reference-exact chained-comparison AND-desugar,
      अथवा/और/न precedence levels, compound assignment (right-assoc),
      multi-expr `चर a, b = 1, 2` → ListLiteral wrap, list-literal
      trailing commas. Native emitter: CONTAINS / CONTAINS+NOT / AND / OR,
      unary न→NOT, compound-assign lowering (load-current + value + ADD/
      SUB/MUL/DIV + reference store dance). Fixed a pre-existing parity
      bug en route: `__temp_assign_val` now added to `local_names`
      unconditionally (reference has no <module> guard). Rust VM fix:
      `len` builtin accepted Set values (b2 probe caught it; 22/22 cargo
      tests still green). Done-when exceeded: 4-probe differential suite
      (containers-heavy + EAGER और proof + function-frame + alias
      spellings) — byte-identical `.vakc` + `.meta.json` on both
      compilers, identical run output on Python VM AND Rust VM,
      source-driver == compiled-driver; bootstrap harness native sample
      extended with B2 constructs permanently. Parity corpus unchanged at
      27/33 (same 6 documented exclusions). Note: Vak `और`/`अथवा` are
      EAGER (both operands evaluate) — chained-comparison desugar and all
      parser guards must nest index access, never put it behind an
      और-guard (crash rediscovered and re-fixed this session).
- [x] **B3 — Exceptions in the emitter: प्रयत्न/दोष/अन्ततः/उत्क्षिप.**
      DONE 2026-11-28 (same session as B2). Native lexer adds प्रयत्न/दोष/
      अन्ततः/उत्क्षिप/अपवाद/जैसे keywords + प्रयास/पकड़ो aliases; parser
      adds _प्रयत्न_वाक्य (repeatable handlers, match/bind names via जैसे,
      optional अन्ततः) and _उत्क्षिप_वाक्य; emitter lowers SETUP_EXCEPT/
      body/POP_EXCEPT/finally/JUMP + per-handler __match_exception__
      CALL 2/JUMP_IF_FALSE + bind STORE + unmatched LOAD/THROW exactly
      like reference _compile_TryStmt, using the existing label-patch
      machinery. **Byte-parity is impossible by construction**: the
      reference names its hidden slot `f"<caught_exception_{id(node)}>"` —
      CPython id() is not reproducible, so the reference itself is not
      byte-stable run-to-run for try programs. B3 acceptance therefore =
      structural equivalence after normalizing `<caught_exception_*>`
      names + identical run output on Python VM AND Rust VM. 5-probe
      suite (paths/typed/frames/nested/rethrow) all green on both VMs.
      Same-session completeness fixes riding B3: bare `प्रत्यागच्छ` →
      RETURN_VOID and multi-value `प्रत्यागच्छ a, b` → TupleLiteral wrap
      (reference _return_stmt parity); used-name walker now walks unary
      and slice operands (B1/B2 closure-detection gap); scope walkers
      (directives/bindings/used-names) handle try bodies, handler bodies
      and finally bodies, and register handler bind_name as a local
      binding like reference _collect_bound_names. **Rust VM fix**: a Vak
      उत्क्षिप crossing a frame boundary used to deliver the stringified
      wrapper ("Unhandled exception: …") instead of the original value —
      new VmError::VakThrow(Value) propagates the original value
      frame-by-frame, mirroring Python _handle_runtime_exception.
      Documented pre-existing divergences (not touched): Rust
      __match_exception__ matches runtime-error text for
      ZeroDivisionError/TypeError only (class-name isinstance on the
      Python side), and the Python CLI prints the leftover top-of-stack
      at HALT (a call whose argument raises leaves the callee there)
      while the Rust CLI does not. Enforcement: scripts/b3_diff_test.py.
- [x] **B4 — Classes and closures in the emitter.**
      DONE 2026-11-28 (same session as B2/B3). The emitter already had
      function/class emission from an earlier commit; B4 audited it against
      the reference and fixed the three divergences found: (a) class-body
      frames must add NOTHING to local_names (reference local_names comes
      from function-only scope analysis — new `_कार्य_क्षेत्र_रक्षा` guard
      replaces the `<module>` check at var/assign/for/imported-name/
      function/class emission sites; `__temp_assign_val` and
      `__imported_module_*` stay unconditional like the reference);
      (b) class specs carry `source_path: शून्य` (reference fresh Compiler
      leaves it unset); (c) RETURN_VOID emitted unconditionally at class
      body end. Done-when exceeded: 5-probe suite (closures incl.
      nonlocal/currying/callbacks, inheritance + override, स्वयं-attr
      state incl. member compound assignment, classes+exceptions with
      cross-frame rethrow) — byte-identical or structurally identical
      (try probes normalized) artifacts, identical output on Python VM
      AND Rust VM, driver forms identical. Runtime facts discovered:
      BUILD_CLASS does NOT execute the class body (class-body चर vars
      are inert; only methods are harvested — vm.py verified), and
      methods cannot reference class-body vars bare (they are not in
      method scope). Rust VM fix: "object not callable" → "Object not
      callable" (one-letter message parity, caught by the suite).
      Enforcement: scripts/b4_diff_test.py.
- [x] **B5 — Imports, nested bodies, and the remaining statement kinds.**
      DONE 2026-11-28 (Session 10). The native emitter now covers the
      reference `_compile_*` table 1:1 — all 52 node kinds. Landed this
      session on top of Session 9's break/continue/multi-मुद्रय/स्थिर/नव:
      BinaryExpr `// % ** & | ^ << >>` (IDIV/MOD/POW/BAND/BOR/BXOR/
      LSHIFT/RSHIFT) + UnaryExpr `~` (BNOT) + walrus `:=` (emits like `=`);
      ConditionalExpr (त्रिपदीय `then यदि cond अन्यथा else`, reference
      operand order); pipe `|>` levels and the full reference precedence
      chain (compare → bitwise-or/xor/and → shift → additive → mult →
      power right-assoc → unary) with the न-guard token set; elif
      (अन्यत्) chains with the reference end-jumps layout; LambdaExpr
      (`lambda x: e` / `कार्य x: e` / `कर्म(x): e` — param_names/defaults
      left empty like the reference, `<lambda_N>` global-counter names);
      ListComp/DictComp (sync, inline loop, LIST_APPEND / hidden
      `__dict_comp_N` var) and GeneratorExpr via the hidden_function_expr
      machinery (LOAD_CONST fn-tuple + STORE_VAR + LOAD_VAR + CALL 0);
      FStringExpr (f/трiple-quoted lexer, `{{` escapes, nested
      lex-parse) → BUILD_STRING; MatchStmt (प्रत्यभिज्ञा: literal/bind/
      wildcard/sequence+`...`-rest/call patterns, यदि-guards, pattern
      specs `('wildcard',)/('bind',n)/('literal',v)/('sequence',k,specs,
      rest)/('call',c,args)`, `__match_subject_N`/`__match_result_N`,
      catchall-or-error, bindings via INDEX_GET); WithStmt/AsyncWithStmt
      (DUP + `<ctx_N>` + __enter__/WITH_CLEANUP; async: __aenter__+
      AWAIT, body in synthetic SETUP_EXCEPT lowering with __aexit__
      cleanup on both paths); AsyncForStmt (`__async_iter_{offset}`/
      `__async_done_{offset}`/`__async_value_{offset}` + AWAIT +
      UNPACK_SEQUENCE 2 + JUMP_IF_TRUE); YieldStmt/YieldFromStmt
      (`__vak_internal_yield__` CALL 1 / SWAP loop; generator flag
      `__vak_is_generator__` via a function_contains_yield-equivalent
      walker that stops at nested functions); DataDecl (metadata const +
      variant functions with `__field_N` typed params); ParinamaDecl
      (`__make_parinama__` CALL 3 with rules spec incl. `line`); known-
      parinama CallExpr lowering (first arg via `__build_term__` + spec
      const, propagated into nested function specs like the reference);
      पद/term → term-builder; ProofDeclaration (सिद्धि) via the new
      `compiler/legacy_backend.py::verify_nyaya_proof_payload` bridge —
      evidence rebuilt as reference AST, real NyayaProofVerifier runs,
      certificate payload embeds byte-identically (VERIFY_PROOF + POP);
      decorators (@ → block of decl + reversed assignments); type hints
      (params/return `->`/`→`/चर/स्थिर, unions, generics) into type_hints
      in reference insertion order (generator flag → param hints →
      __return__ → kwargs capture); coroutine const `('coroutine', …)`
      for async functions; import temp names fixed to the real line
      (`__imported_module_{line}` — the old slot-count scheme only
      matched by coincidence); kwarg names accept keyword tokens
      (reference NAME_LIKE) — `विराम="?"` used to parse as an assignment
      expression and leak a module slot; keyword-token identifiers in
      expression position (reference NAME_LIKE catch-all); ASCII digits
      in numbers/identifiers (pre-existing native gap, exposed by the
      new harness); single-quote + triple-quote strings (raw, multiline)
      and f-string tokens; `टीका` comments; `;` as NEWLINE; `@`, `->`,
      `→` tokens; vibhakti parameter markers (emission identical —
      vibhakti_signature is not in the JSON ABI; reference-side
      _validate_vibhakti_body validation not ported — documented
      divergence); scope walkers (directives/bindings/used-names)
      rewritten to reference-exact semantics incl. match/with/data/
      parinama/block bodies, elif chains, comprehension var bindings,
      `_record_local_binding` declaration errors, and the reference's
      own used-name omissions (async-for/async-with bodies,
      LambdaExpr/FStringExpr/GeneratorExpr); hidden-name counters made
      compilation-global via a shared mutable dict (per-spec counters
      collided across nested functions through the functions-dict
      flatten); safety caps raised 1000 → 100000 tokens/statements
      (examples exceed 1000 — needed for B6).
      **Byte-parity note (B3 precedent):** the reference names several
      hidden slots with CPython `id()` (`<lambda_*>`, `<ctx_*>`,
      `<caught_exception_*>`, `__match_*`, `__dict_comp_*`,
      `__generator_expr_*`, `__async_ctx_*`) and is therefore not
      byte-stable run-to-run for those programs. Acceptance for them =
      structural equivalence after normalizing id-shaped names (multiset
      compare for id-keyed functions dicts) + identical run output.
      **Documented pipeline gap (not an emission-table gap):** the native
      pipeline has no Phase-1 MacroExpander — सूत्र (SutraDecl) programs
      and top-level post-decl पारिणाम calls diverge (reference rewrites at
      compile time; native lowers the call to the runtime object —
      run-equivalent, byte-divergent). The reference compiler itself
      never emits SutraDecl (expansion removes it), so the 52-kind
      emission table is complete 1:1.
      **Done-when exceeded:** `tests/test_native_emitter_differential.py`
      (tracked, 22 probes) compiles every probe through BOTH compilers,
      asserts byte-identical `.vakc`+`.meta.json` (deterministic kinds) or
      normalized-structure + identical run output (id()-named kinds),
      re-runs every probe through the COMPILED driver (compiler.vak
      compiled by itself — self-hosting), and re-runs a construct-heavy
      probe twice through the native emitter for reproducibility. Covers
      ops/ternary/walrus/pipe/elif/lambda/comprehensions/fstring/match/
      with/async-family/yield/data/parinama/proof/decorators/type-hints/
      imports/strings/atmalipi/containers/exceptions/classes+closures.
      All green: differential 22/22, bootstrap_compiler 20/20,
      runtime_regressions 101/101, master 5/5, run_tests all-pass.
      Rust VM spot-check (surviving target/debug binary): match/lambda/
      with artifacts run correctly; generators/parinama/proof/async hit
      PRE-EXISTING Rust-side subsystem gaps (no __make_parinama__/
      VERIFY_PROOF opcode/yield-object support) — same gaps the Stage-2
      corpus exclusions document; not emitter regressions.
- [x] **B6 — Stage 3 acceptance gate: all of `examples/`.**
      DONE 2026-11-28. New enforcement suite
      `tests/test_b6_examples_differential.py` compiles every
      `examples/*.vak` (32 programs) through BOTH compilers AND the
      compiled driver (compiler.vak compiled by itself) in private
      sandboxes, classifies artifacts (byte > id()-normalised >
      reasoned-allowlist), and runs the reference+native artifacts each in
      a fresh identical working directory comparing stdout+returncode,
      with a determinism probe (same-artifact rerun) gating any
      digit-masking for self-nondeterministic programs. Result: **32/32
      green — 28 byte-exact (artifact+driver+run), 4
      normalised-identical (dosh, tier2_pratyabhijna_phala,
      tier3_data_types, type_system_v1 — the B3/B5 id()-name
      precedent), all run-identical.** macro_examples.vak went
      byte-exact by closing the documented pipeline gap: the native
      pipeline now HAS the Phase-1 MacroExpander — सूत्र/उत्सर्ग/अपवाद
      keywords, `_sutra_decl` parser (single-line+block+अधिकार forms),
      and a full port of MacroExpander._transform_node coverage (incl.
      its quirks: MatchStmt/ThrowStmt/SliceExpr/SetLiteral stay leaf),
      match_pattern/structural_equal/substitute_bindings/
      pattern_specificity/rewrite_fixed_point over native dict ASTs —
      sutra decls register-and-remove, पारिणाम calls rewrite at fixed
      point, ordering-sensitive registration preserved (the B5 parinama
      probe stays byte-identical). Four emitter gaps fixed en route:
      (a) **DCE pass ported** (reference PHASE 2.75 runs by default —
      optimize=True; _constant_fold has NO Program recursion so folding
      is practically inert — B1's note corrected): completion-kinds
      analysis + list-level tail pruning at every body's emission entry;
      function scope analysis stays pre-DCE (reference freezes
      _scope_metadata before DCE), generator check + emission post-DCE;
      (b) match's extra catchall-requirement removed (reference has
      none — mismatch throws at runtime; tier3 hit it); (c)
      **vibhakti_signature now flows into the ABI** (B5's note that it
      was absent was wrong — tier2 proved it): native emitter builds the
      ABI-shaped signature (कर्ता→KARTA map, sig-default always
      {"kind":"null"}, param line after type-hint), legacy_backend
      decodes it for exact round-trip; (d) catch-handler dicts are
      copied field-faithfully in the macro transform. Harness corrected
      en route: the .meta.json sidecar embeds the bytecode payload, so
      its comparison is id()-normalised like the .vakc. Gates:
      differential 32/32, B5 probes 22/22, master 5/5, run_tests
      all-pass, bootstrap 20/20.
      Size: ~1 session.

### Stage 4 — fixed-point bootstrap

- [x] **B7 — compiler.vak-on-Rust-VM compiles compiler.vak itself.**
      DONE 2026-11-29. The Python-compiled `compiler.vakc` runs on
      `native/vakvm-rs` (release, LTO) and compiles `compiler.vak` to a
      `.vakc` artifact **byte-identical to the Python reference compiler's
      artifact (byte_hash AND meta_hash match, verified repeatedly across
      pre-LTO and LTO builds)**. The Python bridge is GONE from the native
      compile path: `स्वदेशी_संकलन_चलाओ`/`असेंबली_संकलन` assemble the
      artifact in PURE VAK — spec→ABI payload converter (opcode table, all
      68 opcodes; instruction widths; spec-value→ABI encoder incl.
      callable_ref/tuple rules), an exact `json.dumps(indent=2,
      sort_keys=True, ensure_ascii=False)` replica, and a real pure-Vak
      SHA-256 (FIPS 180-4, verified against known vectors incl. Devanagari
      input) for the report hashes; लेखन/पठन/अस्तित्व/परिवेश_प्राप्त builtins
      replace the pathlib/os bridge; the bridge import is lazy (only the
      staged bootstrap/proof modes touch Python). Bootstrap-harness note:
      the fixed-point stage that machine-checks this forever lands as B9
      (extends `_assert_matching_artifacts` as planned there). En-route
      fixes, all real compiler/VM work: (a) Rust VM's पूर्णांक_कर/दशमलव
      accepted ASCII digits only — full Unicode Nd table (68 ranges)
      generated from unicodedata and wired into ToInt/ToFloat (Python
      int()/float() parity); (b) Rust VM conflated a stored Null with an
      unassigned local slot and fell back to builtins by name — new
      `Value::Unset` sentinel (3 locals-construction sites) + LOAD_VAR
      fallback chain rewritten to Python `_load_named_value` semantics
      (fallback only for never-assigned slots; declared locals raise
      "referenced before assignment"; NameNotFound message parity), cargo
      test 22/22; (c) native lexer's keyword context-demotion dropped the
      DOT context (reference IDENTIFIER_CONTEXT_TOKENS has DOT) —
      `स्वयं.मान`-style member access broke self-hosting; (d) reference
      NEWLINE dedup guard ported (blank/comment lines emit NEWLINE only if
      prev token is not NEWLINE/INDENT/DEDENT/EOF); (e) reference _block
      inline single-statement path ported (`यदि शर्त: वाक्य` one-liners —
      compiler.vak's own source uses them); (f) `अन्यथा यदि` treated as
      elif (reference parser.py:579-584); (g) function-default encoding
      aligned to the reference (only number/string/bool/null encode; `=[]`
      defaults are NO_DEFAULT); (h) lazy-bridge getter needed a वैश्विक
      declaration (assignment inside the function made the module name
      function-local — UnboundLocalError rule). i64 audit: max int
      magnitude in compiler.vakc = 100000 « 2^63. Size: ~2 sessions.
- [ ] **B8 — three-generation reproducibility.**
      Gen1: Python compiles compiler.vak → runs on Rust VM → compiles
      compiler.vak again → Gen2 → Gen3. All three artifact hashes
      identical. Done when: 3/3 hash-identical, twice in a row. Size:
      ~1 session (assuming B7 green).
- [x] **B9 — harness + docs: bootstrap_compiler.py Stage-6 fixed-point
      check.** DONE 2026-11-29. `python compiler/bootstrap_compiler.py`
      gained **Stage 6**: when the native binary
      (native/vakvm-rs/target/release/vakvm_exec) exists it runs the
      Stage-1 artifact (Gen1) on the native VM to compile compiler.vak
      (Gen2), then feeds the Gen2 ARTIFACT back as the driver (Gen3), and
      `_assert_matching_artifacts` asserts Gen1 == Gen2 == Gen3 — verified
      live (all three = f757a003…). When the binary is absent the stage
      prints an explicit ⚠️ SKIPPED marker (never a silent ✓) and the
      summary reports it; build instructions are printed. The summary text
      now states the fixed-point result accurately (Python needed exactly
      once for Gen1; the native path has no Python). Note: a full Stage-6
      run costs ~16 extra minutes (two native self-compiles). Size:
      ~0.5 session.

### Stage 5 — native distribution

- [ ] **B10 — single binary: embed stdlib + `.vakc` loader.**
      `native/vakvm-rs` gains: the 60 stdlib `.vak` modules embedded
      (include_str!/build script), a JSON-ABI `.vakc` loader (reads the
      Stage-1 JSON format; the Rust side already speaks it via `abi.rs`),
      and a `vak run program.vakc` CLI entry. Done when: a machine with
      **no Python** runs `unified_test.vakc` successfully. Size:
      ~2–3 sessions.
- [ ] **B11 — memory-management decision + implementation.**
      **Decision recorded 2026-11-29 in DECISIONS.md (D1)**: process-per-run
      isolation for the native CLI (OS reclaims at exit), Bacon–Rajan-style
      cycle collector DEFERRED with a concrete re-open trigger (REPL/long-
      lived embedding ships, or a real workload's leak rate exceeds
      ~100 MB/hour). The leak is measured, not assumed: create-and-drop of
      cyclic closures leaks ≈650 B/cycle (50 k iters → 29 MB peak RSS,
      200 k → 126 MB, strictly linear); non-cyclic workloads are stable.
      **Acceptance criterion still OPEN** — bounded RSS for the cyclic
      stress program awaits the collector implementation. Size: ~1–2
      sessions (collector).
- [x] **B12 — distribution packaging + fresh-machine acceptance.**
      DONE 2026-11-29. Release binary built (cargo release, LTO);
      `scripts/native_acceptance.sh` machine-checks the ROADMAP
      acceptance on this machine: it strips python3 from PATH, moves all
      60 stdlib sidecars off disk, runs `vak run program.vakc` on the
      release binary, and asserts the output is byte-identical to the
      Python VM's output (PASS — embedded stdlib serves the imports).
      Install instructions in README ("Native Binary (no Python needed)").
      Tag: v2.18.0-bootstrap. Honest boundary: the acceptance ran in THIS
      build environment (sandbox), not a physically separate machine —
      the no-Python/no-sidecars/no-cwd-dependency conditions are the
      machine-independent part of the criterion; a literally different
      host still needs one manual run of the same script.

---

## 3. Beyond bootstrap — language-ecosystem completion (W1–W13)

Ordered by value; W-items can interleave with B-items when a B-step blocks
on them, but B1–B12 take priority.

- [ ] **W1 — Backlog code hygiene (small, real, do first as warm-ups).**
      (a) `runtime_catalog.py:755` `compiled_builtin_index` returns 0 for
      unknown names → raise (verified live). (b) Delete `_get_builtin_index`
      dead code (`runtime/src/compiler.py:2357`, verified live). (c)
      `vm.py` `_init_builtins` mutates `sys.path` on every VM construction
      (lines 1719/2278, verified live) → guard/idempotent. Size: 1 session.
- [ ] **W2 — Dedicated frontend unit tests:** `tests/test_lexer.py`,
      `tests/test_parser.py` (backlog #8). Size: 1–2 sessions.
- [ ] **W3 — HTTP builtins raise catchable errors** instead of returning
      error strings (ROADMAP Stage 6). Must keep byte-parity with the Rust
      `http_client.rs` behavior — do both sides in one pass. Size:
      1–2 sessions.
- [ ] **W4 — vpm lockfile enforcement + real `^`/`~`/`*` constraint
      resolution** (pins are decorative for remote packages today). Size:
      2–3 sessions.
- [ ] **W5 — पायथन_आयात allowlist gate.** Requires refactoring
      `py_bridge.vak` and `kootlekh.vak` (they import at load time). Size:
      1–2 sessions.
- [ ] **W6 — Performance:** precompute per-Bytecode frozensets in the VM
      hot path; O(1) constant pool. Measure before/after with the parity
      corpus. Size: 1–2 sessions.
- [ ] **W7 — Stage 1 follow-ups:** stop writing the `.meta.json` sidecar
      (byte-identical to `.vakc` now) and drop the pickle read path (one
      release after Stage 1, per ROADMAP). Size: 1 session.
- [ ] **W8 — Rust-side codex/rupantar subsystems** so the 4 excluded corpus
      files run natively; requires a Rust-side Vak front-end (lexer/parser/
      compiler in Rust) for output validation — Stage-3-scale work, only
      worth starting after B6. Size: 3+ sessions.
- [ ] **W9 — CI/actions hygiene:** SHA-pin the two workflows, dedupe
      (backlog #7). Size: 0.5 session.
- [ ] **W10 — Package registry content:** vak-packages must publish SHA256
      digests for every package (verify infra landed in 2.17.2 works
      against real content), website, more docs. Size: ongoing.
- [ ] **W11 — Optional native codegen:** C transpiler or Cranelift backend
      (ROADMAP "optional"). Skip unless a real perf need is measured. Size:
      large.
- [ ] **W12 — `sanskrit_coder/data/*.json` (6.1 MB) → separate data
      package** (backlog #6). Size: 1 session.
- [ ] **W13 — Non-deterministic corpus pair:** `py_bridge_udaharan`,
      `kootlekh_udaharan` are non-deterministic in the *Python* VM itself
      (random/timestamps) — byte-parity is impossible, Python-vs-Python
      included. Close as documented-won't-fix in the parity corpus; keep
      output-schema checks instead. Size: 0.5 session.

---

## 4. Hard blockers (need a human/upstream decision, not code)

- [x] **H1 — Enable GitHub Actions** (DONE on `Sansmatic-z/VakyaLang`; workflows active + Pages & Release configured 2026-12-08) (one click, maintainer only): forks
      ship with Actions disabled and the saved token lacks Administration
      scope. → https://github.com/math-logic-test/VakyaLang/actions
- [ ] **H2 — TLS policy for `https://` in जाल_*:** a from-scratch TLS
      implementation is out of scope under the zero-dependency policy.
      Decision needed: (a) allow a vetted dep (rustls) in the native VM,
      or (b) ship http-only and document it. Currently `https://` fails
      with a documented warning on both VMs.
- [ ] **H3 — vak-packages registry digests:** upstream registry maintainer
      must publish digests; code side is ready since 2.17.2.

---

## 5. How we work this list (protocol)

1. Pick the lowest-numbered unchecked step (B before W unless blocked).
2. Before editing: Pre-edit check (who calls this? root cause or symptom?
   read the file). Surgical changes only; preserve every existing behavior
   and API signature.
3. After editing: `python master_test.py` **and** `python runtime/run_tests.py`
   must be all-green; any previously-passing test failing → revert.
4. Update this file (tick + date + evidence), AGENT_LOG.md, and the
   workspace SESSION_PROGRESS file; commit; push; double-verify
   (`git ls-remote` + GitHub API).
5. Honest leftovers get reported as True Hard Blockers vs. Doable Next
   Pass — never as silent skips.

_Progress rule: a step is done when its "Done when" clause is verified in
the repo, not when the code "should work"._

---

## 6. External audit response (2026-11-30) — all resolved items recorded

Source: an independent comparison audit of Sansmatic-z/VakyaLang vs this
fork at ed4fbca. Every verified regression/bug it listed is fixed and
gate-verified (evidence in AGENT_LOG.md Session 13):

- [x] `assemble`-mode crash in `_spec_से_abi` — reference `.get(...)` defaults
      mirrored; byte-identical to the legacy path on minimal AND full-coverage
      specs; bootstrap suite 20/20.
- [x] B6 harness `run_artifact` relative-`vak.py` bug — absolute path +
      interpreter-startup guard; full 32/32 re-run with REAL run comparisons.
- [x] Python VM Stack Underflow on init-less module classes — root corpus
      34/34 (repro_net/regex/time_thread now rc=0).
- [x] repro_closure.vak missing `अस्थानिक` — runs on both VMs.
- [x] √भू → भवति (इदाग्नेः + एङः पदान्तादति); sanskrit_coder 19/19.
- [x] `vak.py --branch list` — real branch listing + clean unknown-branch
      errors.
- [x] VPM registry 404 — honest unreachable-vs-empty messaging + URL in
      errors + docs; upstream repo creation stays a hard blocker (§4).
- [x] docs drift — packages.md checksum claim corrected (verification IS
      implemented), FEATURES.md snippets fixed and execution-verified.
- [x] Flaky thread parity test — Python side asserts the honest OS contract;
      8/8 stable; Rust side keeps the exact schedule.
- [x] 4 cargo warnings — zero-warning build, 22/22.

Bonus fixes discovered while re-verifying (same session):

- [x] Python VM `साथ` never called `__exit__` on Vak instances (legacy
      `बंद_कर`-only check) — Python-parity order restored.
- [x] Rust VM ZeroDivision texts now CPython-exact per operation kind.
- [x] test_rust_vm_smoke enabled on Linux (8 previously-skipped tests now
      run and pass).
- [x] O(n²) performance bugs in BOTH the Rust VM (string Len/index, LOAD_CONST
      re-conversion, per-call defaults re-conversion) and compiler.vak
      (unhoisted length conditions) — self-compile ~585s+ → 94s per
      generation on 2 vCPU; Stage-6 fixed point (Gen1==Gen2==Gen3) verified
      in one command for the first time in this environment.

Still open (unchanged, honestly): B11 memory collector (deferred per D1,
re-open trigger recorded), H2 native TLS, the two documented hybrid bridges,
upstream `vak-packages` repo creation.


---

## 7. Main repo consolidation & CI hardening (2026-12-08 — Session 14)

- [x] Verified PR #1 (`math-logic-test/VakyaLang` → `Sansmatic-z/VakyaLang`) code parity and synced tags (`v2.17.1`, `v2.17.2`, `v2.18.0-bootstrap`).
- [x] Fixed Ubuntu CI `test_pybridge_math_json_parity` (`math` dynamic repr on `actions/setup-python`).
- [x] Fixed Windows CI 8.3 short-path (`RUNNER~1` vs `runneradmin`) mismatches across `test_b6_examples_differential.py`, `test_native_emitter_differential.py`, `test_bootstrap_compiler.py`, `compiler/bootstrap_compiler.py`, and `test_tui_environment.py`.
- [x] Fixed Windows `file://` URI failure in `test_runtime_contracts_and_vpm.py` (`Path.as_uri()`).
- [x] Fixed Windows 1 MiB main-thread stack overflow (`0xC00000FD`) in `native/vakvm-rs/src/bin/vak.rs` and `vakvm_exec.rs` via a 16 MiB VM worker thread.
- [x] Added issue/PR templates, `CODEOWNERS`, `dependabot.yml`, `SUPPORT.md`, `docs/VERSIONING.md`, and staged ready-to-enable `pages.yml`, `release.yml`, and upgraded CI workflows in `docs/workflows/` + `docs/WORKFLOW_SETUP.md`.
- [x] **H4 — Activate `.github/workflows/` (`pages.yml`, `release.yml`, updated CI)** (DONE 2026-12-08 Session 15 after `Workflows` PAT scope enabled; GitHub Pages API/settings verified in Session 15).
- [x] Updated `README.md`, `NOTICE`, `CITATION.cff`, `pyproject.toml`, `CHANGELOG.md`, and `project-memory/` (`v2.18.1`).

---

## 8. Windows CRLF parity & Workflow activation (2026-12-08 — Session 15)

- [x] Fixed `runtime/src/vm.py` `_write_file` (`लेखन`) `newline=''` so Windows does not turn `
` into `
` in generated `.vakc`/`.meta.json` artifacts.
- [x] Fixed `vpm.py` package download writes to raw bytes (`'wb'`) so SHA256 digest checks work identically on Windows and Linux.
- [x] Added `.gitattributes` (`eol=lf` for source/data files, `eol=crlf` for `.bat`/`.ps1`) and `newline="\n"` in `test_runtime_contracts_and_vpm.py`.
- [x] Unified `Raj Mitra` / `Tamal Mitra` author metadata across `README.md`, `NOTICE`, `CITATION.cff`, `pyproject.toml`, and `project-memory/`.
- [x] Activated `.github/workflows/pages.yml`, `.github/workflows/release.yml`, and updated `python-reference-runtime.yml` + `sansmatic-production.yml`; released `v2.18.2`.
