# VakyaLang Language Reference

VakyaLang (वाक्) is a Sanskrit/Devanagari programming language. This page is
the practical reference; the full EBNF grammar lives in
[`runtime/spec/GRAMMAR.md`](../runtime/spec/GRAMMAR.md).

Run a program:

```bash
python vak.py program.vak          # run
python vak.py program.vak --compile   # compile to .vakc bytecode
python vak.py program.vakc         # run compiled bytecode
python vak.py                      # REPL
```

## Keywords

Devanagari keywords accept synonyms; a small set of English aliases (`in`,
`break`, `continue`, `global`, `not`) is also reserved.

| Devanagari       | Meaning        | English alias |
|------------------|----------------|---------------|
| चर / मान         | variable       | `var`         |
| स्थिर            | constant       | `const`       |
| कर्म             | function       | —             |
| वर्ग             | class          | —             |
| प्रारम्भ         | constructor    | `__init__`    |
| प्रत्यागच्छ / वापस | return        | —             |
| यदि / अन्यत् / अन्यथा | if / elif / else | —      |
| यावत्            | while          | —             |
| प्रत्येक … अन्तर्गत | for … in      | `in`          |
| विराम / अग्रे     | break / continue | —           |
| मुद्रय / बोलो     | print          | —             |
| प्रयत्न / दोष / अन्ततः / उत्क्षिप | try / catch / finally / throw | — |
| आयात / से        | import / from  | —             |
| नव / स्वयं / अभिभावक | new / self / super | —      |
| सत्य / असत्य / शून्य | true / false / null | —     |
| और / अथवा / न     | and / or / not | —             |
| सूत्र            | macro (Pāṇinian) | —           |

## Literals and identifiers

- Numbers: Devanagari digits `०–९`, ASCII `0–9`, decimals and exponents
  (`३.१४`, `2.5e3`) — mixed digits are normalized.
- Strings: quoted, with f-string interpolation; comments start with `#` or
  `टीका`.
- Identifiers: ASCII letters, `_`, and Devanagari (U+0900–U+097F).
- Blocks are indentation-scoped, opened with `:`; `|>` continues a line.

## Built-in functions

| Function | Meaning | Equivalent |
|---|---|---|
| `दीर्घता(x)` | length | `len(x)` |
| `प्रकार(x)` | type | `type(x)` |
| `पूर्णांक_कर(x)` / `दशमलव_कर(x)` / `पाठ_कर(x)` | int / float / str | — |
| `प्रवेश(prompt)` | input | `input()` |
| `परास(n)` / `परास(a,b)` | range | `range()` |
| `योग` / `अधिकतम` / `न्यूनतम` / `क्रमबद्ध` / `उलटो` | sum / max / min / sorted / reversed | — |
| `वर्गमूल(x)` / `परम(x)` | sqrt / abs | — |
| `जोड़ो(l, x)` | append | `l.append(x)` |
| `विभाजन(s, d)` / `संयोग(l, s)` | split / join | — |
| `कुंजियाँ(d)` / `मान(d)` | dict keys / values | — |
| `दृढ़ता(cond)` | assert | `assert` |
| `निर्गम(code)` | exit | `exit()` |

Constants: `पाई` (π), `प्रकृतिक_आधार` (e).

## Example

```vak
# Unified test excerpt (examples/unified_test.vak)
कर्म नमस्ते(नाम):
    प्रत्यागच्छ "नमस्ते, " + नाम + "!"

मुद्रय नमस्ते("संस्कृत कम्प्यूटिंग")

चर संख्याएँ = [३, १, ४, १, ५]
मुद्रय क्रमबद्ध(संख्याएँ), योग(संख्याएँ)

प्रत्येक चर इ अन्तर्गत परास(१, ६):
    मुद्रय इ
```

## Runtime surfaces

- **Python VM** (`runtime/src/vm.py`) — the reference runtime: closures,
  classes, generators, coroutines/async, exceptions, imports.
- **Bytecode** — 68 opcodes; `.vakc` binaries carry a JSON ABI sidecar
  (`docs/BYTECODE_ABI_V1.md`).
- **JIT (experimental)** — bytecode→Python transpiler for a validated opcode
  subset; enable with `VAK_EXPERIMENTAL_JIT=1`. Unsupported bytecode is
  rejected, never silently mis-compiled.
- **Rust VM** (`native/vakvm-rs`) — native subset VM; see its README for the
  honest parity status.

## Standard library

61 modules under `runtime/stdlib/`, written in Vak itself — file I/O, math,
threads, events, containers, colour/graphics and more. VM import order:
local directory → stdlib → global package directory → project package
directory (`docs/packages.md`).
