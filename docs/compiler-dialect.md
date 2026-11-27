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

- **Async:** `धारा`, `प्रतीक्षा`, coroutines (`MAKE_COROUTINE`/`AWAIT`).
- **Vibhakti semantic roles and proof opcodes** (`CHECK_VIBHAKTI`,
  `LOAD_VIBHAKTI`, `VERIFY_PROOF`, `LOAD_PROOF`).
- **Python bridge:** `पायथन_आयात`, `पायथन_चलाओ`, `पायथन_मूल्यांकन` (a native
  runtime must not depend on Python).
- **Sansmatic proof engine:** `परिभाषय`, `दावा`, `नियम`, `मूल्यांकन`,
  `सिद्ध_है`, `पश्च_सिद्ध_है`, `प्रमाण_*`, `प्रमेय_*`.
- **AtmaLipi/codex subsystems:** `कोडेक्स_*`, `आत्म_*`, `भाव_*`,
  `अवस्था_*`.
- **Dharma/inference subsystems:** `धर्म_*`, `न्याय_*`, `पदार्थ_*`,
  `रूपान्तर*`.
- **Graphics:** `_chitra_*` canvas builtins.
- **HTTP/threading/timing builtins:** `जाल_*`, `धागा_शुरू`, `निद्रा`, `समय`.

## Parity corpus

`python scripts under tests/` run every `examples/*.vak` and
`tests/master_test.vak` through both VMs and diff stdout. The Stage 2
acceptance line: every corpus program that uses only dialect features passes
byte-identically; programs touching out-of-dialect features are expected to
be unsupported on the native VM (explicit builtin error, never silent
divergence) and are excluded until their subsystem is ported.
