# The VakyaLang Compiler Dialect (Stage 2 definition)

_What the self-hosted compiler (`compiler/compiler.vak`) and the stdlib subset
it needs are allowed to use. The Rust VM (`native/vakvm-rs`) must execute this
dialect with output parity against the Python VM (`runtime/src/vm.py`)._

## In the dialect (must run identically on both VMs)

- **Values:** null, bool, int, float, str, list, set, tuple, dict (insertion
  ordered, last-wins literal overwrite), slices.
- **Arithmetic:** `+ - * / // % **`, unary minus; Python semantics: floor
  division, divisor-signed modulo, `/` always yields float, string
  concatenation via `+`, string repetition via `*` (n <= 0 yields "").
- **Bitwise:** `& | ^ ~ << >>` (bools act as 0/1; bool&bool stays bool).
- **Comparisons:** `== != < > <= >=` plus membership `अन्तर्गत` (`in`); bools
  compare numerically (`True == 1`).
- **Logic:** `और`/`अथवा` return operands (Python `a and b` / `a or b`
  semantics), `नहीं` returns bool.
- **Control flow:** if/elif/else, while (`यावत्`), for (`प्रत्येक` over
  lists/sets/tuples/strings/dict keys/range).
- **Functions:** definitions, positional/keyword args, defaults, `*args`,
  nested functions with closure capture (shared mutable cells),
  `चर global`, `अस्थानिक` (nonlocal writes through cells), recursion.
- **Classes:** definitions, inheritance, methods, instance attributes.
- **Exceptions:** try/except/finally-style handling (`उत्क्षिप` throw),
  handler entry receives the exception value on the stack.
- **Imports:** `आयात module` and `आयात नाम से module`; module functions carry
  their defining module's namespace (module_env) so sibling references
  resolve; imported modules run with output suppressed.
- **Builtins:** `पाठ_कर/str`, `परास/range`, `दीर्घता/len`, `प्रकार/type`,
  `संख्या/int`, `दशमलव/float`, `मुद्रय/print`, `संयोग`, `विभाजन`, `छाँटो`,
  `उच्च`, `निम्न`, `क्रमबद्ध/sorted`, `योग/sum`, `अधिकतम/max`, `न्यूनतम/min`,
  `कुंजियाँ`, `मान`, `वर्गमूल`, `परम/abs`, `अक्षर_मान/ord`, `अक्षर_कर/chr`,
  `bool`, `list`, `dict`, `set`, `callable`, `hasattr`, `isinstance`, `all`,
  `any`, `__match_exception__`, and the file-I/O family `अस्तित्व`, `पठन`,
  `लेखन`, `मिटाओ`, `सूची_निर्देशिका`, `बनाओ_निर्देशिका`.
- **List methods:** `जोड़ो` (append), `निकालो`/`हटाओ` (pop[index], negative
  index from end), `स्वच्छ`, `विस्तार`, `गणना`, `अनुक्रमणिका`, `विपरीत`,
  `क्रमबद्ध` (numeric-aware sort). Dict methods: `कुंजियाँ`, `मान`, `get`.

## Explicitly outside the dialect (may error on the native VM)

- **Vibhakti semantic roles and proof opcodes** (`CHECK_VIBHAKTI`,
  `LOAD_VIBHAKTI`, `VERIFY_PROOF`, `LOAD_PROOF`).
- **Codex subsystem:** `कोडेक्स*` — output validation needs a full Vak
  lexer/parser/compiler inside the native VM (Stage-3-scale port).
- **Rupantar subsystem:** `रूपान्तर*` — same front-end dependency.
- **HTTPS in जाल_*:** `http://` URLs are fully supported by a hand-rolled
  HTTP/1.1 client; `https://` returns the Python error-string shape (the
  dependency-free VM has no TLS stack).

## Bridge and scheduler subsystems (ported after the Stage 2 parity pass)

- **Coroutines:** `धारा`/`प्रतीक्षा` (MAKE_COROUTINE/AWAIT) — coroutine
  materialization at async calls, a Python-parity event loop (tasks, timers,
  sleeps, waiter resolution, `run_until_complete`), escaping-error
  propagation through nested awaits. Coroutines are resumable frames on the
  native VM; `async_sleep`/`सेट_टाइमआउट`/`सेट_इंटरवल`/`क्लियर_टाइमआउट` behave
  like Python's Timer/event-loop pair.
- **Threads:** `धागा_शुरू` — cooperative green threads (bodies are resumable
  coroutines), virtual-clock sleep interleaving matching the GIL-serialized
  order, non-daemon join at program end. The VM object graph stays `Rc`-based
  because the threads are cooperative, not OS threads.
- **Python bridge:** `पायथन_आयात`, `पायथन_चलाओ`, `पायथन_मूल्यांकन` — the
  native VM drives a persistent child Python interpreter
  (`native/vakvm-rs/pybridge_driver.py`, JSON lines, spawned lazily on the
  first bridge call). Values cross as opaque object handles; every error
  string, wrapper kind (module/function/class), `str`/`repr` form and the
  exec/eval consent gate (`VAK_ALLOW_PYTHON_EXEC=1`) match py_bridge exactly.
  Documented divergences (same class as Python-vs-Python across runs):
  ints beyond 64 bits are rejected by the native VM, `str`/`repr` of
  WrappedCallable/PythonClassWrapper render a stable form instead of a
  memory address, wrapper-attribute caching is not observable, and values
  with no Python-side representation pass through as empty tuples (as the
  reference VM's raw values do when Python cannot use them).

## Ported subsystems (supported since the Stage 2 parity pass)

- **Graphics:** `_chitra_*` (pixel engine, primitives, bitmap font with
  Devanagari attaching marks, effects, PNG save/load with a full inflate).
- **Sansmatic proof engine:** `परिभाषय`, `दावा`, `नियम`, `मूल्यांकन`,
  `सिद्ध_है`, `पश्च_सिद्ध_है`, `प्रमाण_*`, `प्रमेय_*` — forward/backward
  chaining, obligations, contradictions, theorems, traces, snapshots.
- **AtmaLipi:** `आत्म_*`, `भाव_पढ़ो`, `अवस्था_पढ़ो`, `सभी_भाव`, `सभी_अवस्था`.
- **Dharma/nyaya/karaka/padartha:** `धर्म_*`, `कारक_*`, `न्याय_*`,
  `पदार्थ_वर्गीकरण`.
- **Pattern matching / tagged unions:** `__match_pattern__` (sequence/call/
  literal/bind/wildcard specs), `डेटा` constructors, result tuples
  `सिद्ध/असिद्ध/फल_*`.
- **HTTP (http://), regex subset, JSON, time/env/platform/cwd/system
  builtins, enumerate/zip/map/filter, the `_math_*` family.**

## Parity corpus

`tests/test_rust_vm_parity.py` runs every `examples/*.vak` and
`tests/master_test.vak` through both VMs and diffs stdout; the differential
harness (`scripts/parity_check.py` in the workspace) covers all 33 files.
Current acceptance: 27/33 corpus programs run byte-identically. Of the 6
excluded files, 4 (ecosystem_full_stack, tooling_diagnostics, vak_self_check,
mission_control) need the codex/rupantar Vak front-end above, and 2
(`py_bridge_udaharan`, `kootlekh_udaharan`) are non-deterministic in the
Python VM itself (random/timestamps/subprocess output), so byte-parity is
not achievable for them even between two Python runs. The bridge itself is
verified by four dedicated parity units (math/json values, error paths,
consent gate, consented exec/eval).
