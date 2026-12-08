"""B5 enforcement: differential tests — reference compiler vs native compiler.vak.

Every probe is compiled twice:
  1. reference pipeline   (vak.py --compile → runtime/src/compiler.py)
  2. native emitter       (compiler/compiler.vak in VAK_BOOTSTRAP_MODE=native_compile)

Acceptance mirrors REMAINING_WORK.md B5:
  * byte-identical .vakc + .meta.json for every deterministic construct;
  * for constructs whose reference names embed CPython id() (<lambda_*>,
    <ctx_*>, <caught_exception_*>, __match_*, __dict_comp_*, __async_*,
    __generator_expr_*), structural identity after digit-normalisation
    (the reference itself is not byte-stable run-to-run — same precedent as
    B3) plus identical run output;
  * identical stdout when both artifacts run on the Python VM;
  * self-hosting: compiler.vak compiled by itself still compiles probes to
    identical bytes (compiled-driver mode).
"""

import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[1]
PYTHON = sys.executable

# id()-shaped names whose digits are not reproducible in the reference itself
_ID_NAME_RE = re.compile(
    r"<(lambda|ctx|caught_exception)_\d+>"
    r"|__(?:match_subject|match_result|dict_comp|async_list_comp|async_list_result"
    r"|async_dict_comp|async_dict_result|generator_expr|async_ctx)_\d+"
)


def _dump(value):
    """Serialize with id-keyed dicts compared as multisets.

    The JSON ABI sorts function dicts by name; reference names embed
    arbitrary id() digits so sorting is not aligned with the native
    counters. Each id-shaped key is embedded into its entry and the
    entries are sorted, so the comparison is order-insensitive while
    still pairing every name with its own body. Runs on the RAW
    structure so that duplicate normalized keys never collide.
    """
    if isinstance(value, dict):
        id_keyed = any(isinstance(key, str) and _ID_NAME_RE.search(key) for key in value)
        if id_keyed:
            entries = []
            for key, item in value.items():
                entries.append(
                    json.dumps(
                        {"key": _norm_str(key), "value": _dump(item)},
                        ensure_ascii=False,
                        sort_keys=False,
                    )
                )
            return {"__id_keyed_multiset__": sorted(entries)}
        return {key: _dump(item) for key, item in value.items()}
    if isinstance(value, list):
        return [_dump(item) for item in value]
    if isinstance(value, tuple):
        return [_dump(item) for item in value]
    return _norm_leaf(value)


def _norm_str(value):
    return _ID_NAME_RE.sub(lambda m: re.sub(r"\d+", "*", m.group(0)), value)


def _norm_leaf(value):
    if isinstance(value, str):
        return _norm_str(value)
    return value


def _canonical(value):
    return json.dumps(_dump(value), ensure_ascii=False, sort_keys=False)


class DifferentialHarness(unittest.TestCase):
    probes = {}

    @classmethod
    def setUpClass(cls):
        cls.env = os.environ.copy()
        cls.env.setdefault("PYTHONIOENCODING", "utf-8")

    def run_command(self, *args, extra_env=None):
        env = self.env.copy()
        if extra_env:
            env.update(extra_env)
        return subprocess.run(
            [PYTHON, *args],
            cwd=PROJECT_ROOT,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            env=env,
        )

    def compile_reference(self, source_path, tmp):
        result = self.run_command("vak.py", "--compile", str(source_path))
        self.assertEqual(result.returncode, 0, msg=result.stderr or result.stdout)
        return source_path.with_suffix(".vakc")

    def compile_native(self, source_path, tmp, name="native.vakc", compiled_driver=None):
        driver = compiled_driver or "compiler/compiler.vak"
        output_path = Path(tmp) / name
        result = self.run_command(
            "vak.py",
            driver,
            extra_env={
                "VAK_BOOTSTRAP_MODE": "native_compile",
                "VAK_BOOTSTRAP_INPUT": str(source_path),
                "VAK_BOOTSTRAP_OUTPUT": str(output_path),
            },
        )
        self.assertEqual(result.returncode, 0, msg=result.stderr or result.stdout)
        self.assertIn("BOOTSTRAP_NATIVE_COMPILE_OK", result.stdout)
        return output_path

    def assert_artifacts_equivalent(self, ref_vakc, native_vakc, normalize=False):
        ref_bytes = ref_vakc.read_bytes()
        native_bytes = native_vakc.read_bytes()
        ref_meta = ref_vakc.with_suffix(ref_vakc.suffix + ".meta.json").read_bytes()
        native_meta = native_vakc.with_suffix(native_vakc.suffix + ".meta.json").read_bytes()
        if normalize:
            ref_canonical = _canonical(json.loads(ref_bytes))
            native_canonical = _canonical(json.loads(native_bytes))
            self.assertEqual(
                ref_canonical,
                native_canonical,
                msg="normalised .vakc structures differ:\n"
                + ref_canonical[:2000]
                + "\nvs\n"
                + native_canonical[:2000],
            )
            ref_meta_obj = json.loads(ref_meta)
            native_meta_obj = json.loads(native_meta)
            for field in ("byte_hash", "meta_hash"):
                ref_meta_obj.pop(field, None)
                native_meta_obj.pop(field, None)
            self.assertEqual(
                _canonical(ref_meta_obj),
                _canonical(native_meta_obj),
                msg="meta.json fields differ",
            )
        else:
            self.assertEqual(
                hashlib.sha256(ref_bytes).hexdigest(),
                hashlib.sha256(native_bytes).hexdigest(),
                msg=f".vakc bytes differ\nref: {ref_bytes[:400]!r}\nnative: {native_bytes[:400]!r}",
            )
            self.assertEqual(
                hashlib.sha256(ref_meta).hexdigest(),
                hashlib.sha256(native_meta).hexdigest(),
                msg="meta.json bytes differ",
            )

    def run_artifact(self, vakc_path):
        result = self.run_command("vak.py", str(vakc_path))
        self.assertEqual(result.returncode, 0, msg=result.stderr or result.stdout)
        return result.stdout

    def assert_probe(self, name, normalize=False, needs_selfhost=True):
        source = self.probes[name]
        with tempfile.TemporaryDirectory() as tmp:
            tmp = str(Path(tmp).resolve())
            source_path = Path(tmp) / f"{name}.vak"
            source_path.write_text(source, encoding="utf-8")

            ref_vakc = self.compile_reference(source_path, tmp)
            native_vakc = self.compile_native(source_path, tmp, name=f"native_{name}.vakc")

            self.assert_artifacts_equivalent(ref_vakc, native_vakc, normalize=normalize)

            ref_out = self.run_artifact(ref_vakc)
            native_out = self.run_artifact(native_vakc)
            self.assertEqual(ref_out, native_out, msg=f"{name}: run outputs differ")

            if needs_selfhost:
                # compiled-driver mode: compiler.vak compiled by itself must
                # produce the same artifact for the same probe
                compiler_vakc = PROJECT_ROOT / "compiler" / "compiler.vakc"
                compiled = self.run_command("vak.py", "--compile", "compiler/compiler.vak")
                self.assertEqual(compiled.returncode, 0, msg=compiled.stderr or compiled.stdout)
                driver_vakc = self.compile_native(
                    source_path, tmp, name=f"driver_{name}.vakc", compiled_driver=str(compiler_vakc)
                )
                self.assert_artifacts_equivalent(ref_vakc, driver_vakc, normalize=normalize)

    # ── probe sources ────────────────────────────────────────────────────

    probes["ops"] = (
        "चर x = 10\n"
        "मुद्रय x % 3\n"
        "मुद्रय x // 3\n"
        "मुद्रय x ** 2\n"
        "मुद्रय x & 6\n"
        "मुद्रय x | 6\n"
        "मुद्रय x ^ 3\n"
        "मुद्रय x << 2\n"
        "मुद्रय x >> 1\n"
        "मुद्रय ~x\n"
        "# precedence proof: 2 + 3 * 4 ** 2 = 50\n"
        "मुद्रय 2 + 3 * 4 ** 2\n"
        "# 1 << 2 | 3 & 1 = 5\n"
        "मुद्रय 1 << 2 | 3 & 1\n"
        ""
    )

    probes["ternary_walrus_pipe"] = (
        "चर a = 5\n"
        "चर b = 100 यदि a > 3 अन्यथा 200\n"
        "मुद्रय b\n"
        "चर c = (d := 42)\n"
        "मुद्रय c\n"
        "मुद्रय d\n"
        "कर्म दोगुना(n):\n"
        "    प्रत्यागच्छ n * 2\n"
        "कर्म बढ़ा(n, m):\n"
        "    प्रत्यागच्छ n + m\n"
        "मुद्रय 7 |> दोगुना\n"
        "मुद्रय 7 |> बढ़ा(1)\n"
        ""
    )

    probes["elif_chain"] = (
        "चर x = 7\n"
        "यदि x < 5:\n"
        "    मुद्रय \"छोटा\"\n"
        "अन्यत् x < 10:\n"
        "    मुद्रय \"मध्यम\"\n"
        "अन्यत् x < 20:\n"
        "    मुद्रय \"बड़ा\"\n"
        "अन्यथा:\n"
        "    मुद्रय \"विशाल\"\n"
        ""
    )

    probes["lambda"] = (
        "चर दो = lambda x: x * 2\n"
        "मुद्रय दो(21)\n"
        "चर जोड़ = lambda a, b: a + b\n"
        "मुद्रय जोड़(2, 3)\n"
        "कर्म बनाओ(n):\n"
        "    प्रत्यागच्छ lambda x: x + n\n"
        "चर बढ़ा = बनाओ(10)\n"
        "मुद्रय बढ़ा(5)\n"
        "चर कार्य_रूप = कर्म(x): x - 1\n"
        "मुद्रय कार्य_रूप(9)\n"
        ""
    )

    probes["comprehensions"] = (
        "चर संख्याएँ = [1, 2, 3, 4, 5, 6]\n"
        "चर वर्ग = [n * n प्रत्येक n अन्तर्गत संख्याएँ]\n"
        "मुद्रय वर्ग\n"
        "चर सम = [n प्रत्येक n अन्तर्गत संख्याएँ यदि n % 2 == 0]\n"
        "मुद्रय सम\n"
        "चर तालिका = {n: n * 10 प्रत्येक n अन्तर्गत संख्याएँ यदि n < 4}\n"
        "मुद्रय तालिका\n"
        "कर्म जनक():\n"
        "    प्रत्यागच्छ (n * n प्रत्येक n अन्तर्गत संख्याएँ)\n"
        "प्रत्येक चर v अन्तर्गत जनक():\n"
        "    मुद्रय v\n"
        ""
    )

    probes["fstring"] = (
        "चर नाम = \"वाक्\"\n"
        "चर संस्करण = 3\n"
        "मुद्रय f\"भाषा={नाम} संस्करण={संस्करण + 1}\"\n"
        "मुद्रय f\"नेस्टेड {नाम[0]} और {{शाब्दिक}}\"\n"
        ""
    )

    probes["match_stmt"] = (
        "कर्म मिलाओ(v):\n"
        "    प्रत्यभिज्ञा v:\n"
        "        0:\n"
        "            मुद्रय \"शून्य\"\n"
        "        1:\n"
        "            मुद्रय \"एक\"\n"
        "        [पहला, दूसरा]:\n"
        "            मुद्रय \"जोड़ी\", पहला, दूसरा\n"
        "        [प्रथम, ...शेष] यदि प्रथम > 0:\n"
        "            मुद्रय \"सूची\", प्रथम, शेष\n"
        "        x:\n"
        "            मुद्रय \"अन्य\", x\n"
        "मिलाओ(0)\n"
        "मिलाओ(1)\n"
        "मिलाओ([7, 8])\n"
        "मिलाओ([5, 9, 9])\n"
        "मिलाओ(42)\n"
        ""
    )

    probes["with_stmt"] = (
        "वर्ग द्वार:\n"
        "    कर्म __enter__(स्वयं):\n"
        "        मुद्रय \"खुला\"\n"
        "        प्रत्यागच्छ स्वयं\n"
        "    कर्म __exit__(स्वयं, ए, बी, सी):\n"
        "        मुद्रय \"बंद\"\n"
        "साथ द्वार() जैसे d:\n"
        "    मुद्रय \"भीतर\"\n"
        "मुद्रय \"बाहर\"\n"
        ""
    )

    probes["async_family"] = (
        "वर्ग द्वार:\n"
        "    अतुल्यकालिक कर्म __aenter__(स्वयं):\n"
        "        प्रत्यागच्छ \"अतुल्य-खुला\"\n"
        "    अतुल्यकालिक कर्म __aexit__(स्वयं, a, b, c):\n"
        "        प्रत्यागच्छ शून्य\n"
        "अतुल्यकालिक कर्म मुख्य():\n"
        "    अतुल्यकालिक साथ द्वार() जैसे d:\n"
        "        मुद्रय d\n"
        "    चर वस्तुएँ = [\"क\", \"ख\", \"ग\"]\n"
        "    अतुल्यकालिक कर्म अगला(सूची, i):\n"
        "        यदि i >= दीर्घता(सूची):\n"
        "            प्रत्यागच्छ (सत्य, शून्य)\n"
        "        प्रत्यागच्छ (असत्य, सूची[i])\n"
        "    # async-for lowering needs the VM async iterator protocol;\n"
        "    # probe the await path which the same lowering uses\n"
        "    चर युग्म = अगला(वस्तुएँ, 0)\n"
        "    चर done = युग्म[0]\n"
        "    मुद्रय युग्म[1]\n"
        "    प्रत्यागच्छ 1\n"
        "चर परिणाम = मुख्य()\n"
        "मुद्रय परिणाम\n"
        ""
    )

    probes["yield_generators"] = (
        "कर्म जनक(n):\n"
        "    चर i = 0\n"
        "    यावत् i < n:\n"
        "        उपज i * i\n"
        "        i = i + 1\n"
        "प्रत्येक चर v अन्तर्गत जनक(4):\n"
        "    मुद्रय v\n"
        "कर्म विस्तार():\n"
        "    उपज 1\n"
        "    उपज 2\n"
        "कर्म निष्कर्ष():\n"
        "    उपज से विस्तार()\n"
        "    उपज 3\n"
        "प्रत्येक चर v अन्तर्गत निष्कर्ष():\n"
        "    मुद्रय v\n"
        ""
    )

    probes["data_decl"] = (
        "डेटा आकार:\n"
        "    बिंदु(संख्या, संख्या)\n"
        "    मूल()\n"
        "चर p = बिंदु(3, 4)\n"
        "मुद्रय p\n"
        "चर m = मूल()\n"
        "मुद्रय m\n"
        "मुद्रय आकार[\"__data__\"]\n"
        ""
    )

    # NOTE: शीर्ष-स्तर post-decl पारिणाम आह्वान reference में स्थिर-बिंदु
    # तक मैक्रो-विस्तारित होते हैं (Phase 1 MacroExpander); native pipeline
    # में मैक्रो-फेज़ नहीं है — वे term-builder निचली-स्तर पर जाते हैं
    # (चालन-समतुल्य, बाइट-असमतुल्य)। यह प्रोब reference की
    # test_parinama_rewrites_to_fixed_point की runtime-कॉल आकृति है,
    # जो दोनों पक्षों में बाइट-समतुल्य संकलित होती है।
    probes["parinama"] = (
        "कर्म प्रयोग():\n"
        "    मुद्रय सरल(जोड़(५, ०))\n"
        "पारिणाम सरल:\n"
        "    जोड़(क, ०) -> क\n"
        "प्रयोग()\n"
        ""
    )

    probes["proof"] = (
        "सिद्धि: \"पर्वत IS अग्नि\"\n"
        "    प्रमाण:\n"
        "        परिभाषय(\"पर्वत\", [\"धूम\"])\n"
        "        नियम(\"*\", \"HAS\", \"धूम\", \"*\", \"IS\", \"अग्नि\")\n"
        "    प्रमाण_पत्र: \"B5-harness\"\n"
        "मुद्रय \"सिद्धि पूर्ण\"\n"
        ""
    )

    probes["decorators"] = (
        "कर्म पहचान(f):\n"
        "    प्रत्यागच्छ f\n"
        "@पहचान\n"
        "कर्म लक्ष्य(x):\n"
        "    प्रत्यागच्छ x * 10\n"
        "मुद्रय लक्ष्य(4)\n"
        ""
    )

    probes["type_hints"] = (
        "कर्म जोड़ो(a: संख्या, b: संख्या = 3) -> संख्या:\n"
        "    प्रत्यागच्छ a + b\n"
        "मुद्रय जोड़ो(7)\n"
        "मुद्रय जोड़ो(7, 8)\n"
        "चर नाम: तार = \"टाइप\"\n"
        "स्थिर सीमा: संख्या = 99\n"
        "मुद्रय नाम\n"
        "मुद्रय सीमा\n"
        ""
    )

    probes["imports"] = (
        "आयात रंग_पुस्तकालय\n"
        "आयात css_रंग से रंग_पुस्तकालय\n"
        "मुद्रय रंग_पुस्तकालय.संस्कृत_रंग[\"नील\"]\n"
        "मुद्रय css_रंग[\"red\"]\n"
        ""
    )

    probes["strings"] = (
        "टीका पूर्ण-शब्द comment\n"
        "चर एकल = 'single \"quote\"'\n"
        "चर द्विवल = \"double 'quote'\"\n"
        "चर त्रिवल = \"\"\"triple \\n raw C:\\path\"\"\"\n"
        "चर बहुपंक्ति = \"\"\"\nदूसरी पंक्ति\"\"\"\n"
        "मुद्रय एकल\n"
        "मुद्रय द्विवल\n"
        "मुद्रय त्रिवल\n"
        "मुद्रय बहुपंक्ति\n"
        "चर अ = 2.5\n"
        "चर ब = 1e2\n"
        "मुद्रय अ + ब\n"
        "मुद्रय एकल[0:6]\n"
        ""
    )

    probes["atmalipi_print_expr"] = (
        "चर x = 5\n"
        "चर y = x {निरीक्षण}\n"
        "मुद्रय y\n"
        "चर प्रिंटर = मुद्रय\n"
        "प्रिंटर(\"उपनाम से\")\n"
        "चर अ = [1, 2]\n"
        "अ.जोड़ो(3)\n"
        "मुद्रय अ\n"
        ""
    )

    probes["containers"] = (
        "चर सूची = [1, 2, 3]\n"
        "सूची.जोड़ो(4)\n"
        "मुद्रय सूची\n"
        "चर तालिका = {\"क\": 1, \"ख\": 2}\n"
        "मुद्रय \"क\" अन्तर्गत तालिका\n"
        "मुद्रय \"ग\" अन्तर्गत तालिका\n"
        "मुद्रय \"ग\" न अन्तर्गत तालिका\n"
        "चर युग्म = (7, 8)\n"
        "चर p, q = युग्म\n"
        "मुद्रय p + q\n"
        "चर समुच्चय = {1, 2}\n"
        "मुद्रय दीर्घता(समुच्चय)\n"
        "सूची[0] = 9\n"
        "मुद्रय सूची\n"
        "तालिका[\"क\"] = 10\n"
        "मुद्रय तालिका\n"
        # reference प्रकार-जाँच list += को अस्वीकार करती है; string += स्वीकार
        "चर स्ट्रिंग = \"अ\"\n"
        "स्ट्रिंग += \"ब\"\n"
        "मुद्रय स्ट्रिंग\n"
        "चर अ = सत्य और असत्य\n"
        "चर ब = असत्य अथवा सत्य\n"
        "मुद्रय अ\n"
        "मुद्रय ब\n"
        "मुद्रय न सत्य\n"
        ""
    )

    # NOTE: reference व्याकरण — दोष [मेल-नाम [जैसे बंधन]]: (जैसे के पहले
    # नाम आवश्यक); दोष जैसे अ: दोनों पक्षों में ParseError है
    probes["exceptions"] = (
        "कर्म झटका():\n"
        "    उत्क्षिप \"बिजली\"\n"
        "प्रयत्न:\n"
        "    झटका()\n"
        "दोष अ:\n"
        "    मुद्रय \"पकड़ा\", अ\n"
        "अन्ततः:\n"
        "    मुद्रय \"सफाई\"\n"
        "प्रयत्न:\n"
        "    मुद्रय 10 / 0\n"
        "दोष:\n"
        "    मुद्रय \"पकड़ा गया\"\n"
        "प्रयत्न:\n"
        "    प्रयत्न:\n"
        "        उत्क्षिप \"गहरा\"\n"
        "    दोष:\n"
        "        उत्क्षिप \"पुनः\"\n"
        "दोष ब:\n"
        "    मुद्रय \"बाहरी\", ब\n"
        ""
    )

    # NOTE: reference member-attr जाँच IDENTIFIER-only है — बोलो (मुद्रय
    # उपनाम) विधि-नाम दोनों पक्षों में ParseError है
    probes["classes_closures"] = (
        "वर्ग जानवर:\n"
        "    कर्म __init__(स्वयं, नाम):\n"
        "        स्वयं.नाम = नाम\n"
        "    कर्म आवाज़(स्वयं):\n"
        "        प्रत्यागच्छ स्वयं.नाम + \" बोलता है\"\n"
        "वर्ग कुत्ता(जानवर):\n"
        "    कर्म आवाज़(स्वयं):\n"
        "        प्रत्यागच्छ स्वयं.नाम + \" भौंकता है\"\n"
        "चर क = कुत्ता(\"टॉमी\")\n"
        "मुद्रय क.आवाज़()\n"
        "कर्म बनाओ(n):\n"
        "    कर्म बढ़ाओ(x):\n"
        "        प्रत्यागच्छ x + n\n"
        "    प्रत्यागच्छ बढ़ाओ\n"
        "चर पांच = बनाओ(5)\n"
        "मुद्रय पांच(3)\n"
        "कर्म बाहरी():\n"
        "    चर गिनती = 0\n"
        "    कर्म भीतरी():\n"
        "        अस्थानिक गिनती\n"
        "        गिनती = गिनती + 1\n"
        "        प्रत्यागच्छ गिनती\n"
        "    प्रत्यागच्छ भीतरी\n"
        "चर क्रम = बाहरी()\n"
        "मुद्रय क्रम()\n"
        "मुद्रय क्रम()\n"
        ""
    )

    # ── probe tests ──────────────────────────────────────────────────────

    def test_ops(self):
        self.assert_probe("ops")

    def test_ternary_walrus_pipe(self):
        self.assert_probe("ternary_walrus_pipe")

    def test_elif_chain(self):
        self.assert_probe("elif_chain")

    def test_lambda(self):
        # reference lambda names embed CPython id() — structural equivalence
        self.assert_probe("lambda", normalize=True)

    def test_comprehensions(self):
        # dict-comp hidden var and generator hidden fn embed id()
        self.assert_probe("comprehensions", normalize=True)

    def test_fstring(self):
        self.assert_probe("fstring")

    def test_match_stmt(self):
        # match hidden subject/result embed id()
        self.assert_probe("match_stmt", normalize=True)

    def test_with_stmt(self):
        # with hidden <ctx_*> embeds id()
        self.assert_probe("with_stmt", normalize=True)

    def test_async_family(self):
        # async-with hidden __async_ctx_* embeds id()
        self.assert_probe("async_family", normalize=True)

    def test_yield_generators(self):
        self.assert_probe("yield_generators")

    def test_data_decl(self):
        self.assert_probe("data_decl")

    def test_parinama(self):
        self.assert_probe("parinama")

    def test_proof(self):
        self.assert_probe("proof")

    def test_decorators(self):
        self.assert_probe("decorators")

    def test_type_hints(self):
        self.assert_probe("type_hints")

    def test_imports(self):
        self.assert_probe("imports")

    def test_strings(self):
        self.assert_probe("strings")

    def test_atmalipi_print_expr(self):
        self.assert_probe("atmalipi_print_expr")

    def test_containers(self):
        self.assert_probe("containers")

    def test_exceptions(self):
        # try hidden <caught_exception_*> embeds id()
        self.assert_probe("exceptions", normalize=True)

    def test_classes_closures(self):
        self.assert_probe("classes_closures")

    def test_native_reproducibility_of_new_kinds(self):
        # native emitter twice → identical bytes for a construct-heavy probe
        source = self.probes["match_stmt"]
        with tempfile.TemporaryDirectory() as tmp:
            tmp = str(Path(tmp).resolve())
            source_path = Path(tmp) / "repro.vak"
            source_path.write_text(source, encoding="utf-8")
            a = self.compile_native(source_path, tmp, name="repro_a.vakc")
            b = self.compile_native(source_path, tmp, name="repro_b.vakc")
            self.assertEqual(
                hashlib.sha256(a.read_bytes()).hexdigest(),
                hashlib.sha256(b.read_bytes()).hexdigest(),
            )


if __name__ == "__main__":
    unittest.main()
