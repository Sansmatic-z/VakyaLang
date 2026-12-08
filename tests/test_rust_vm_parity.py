"""Stage 2 parity tests: run compiler-dialect programs on both VMs and diff stdout.

Each source is executed by the Python VM (VakInterpreter) and the Rust VM
(vakvm_exec over the JSON ABI), each in a fresh working directory, and their
stdout streams must match byte for byte.

Rust VM tests skip when the cargo toolchain is unavailable (same policy as
test_rust_vm_smoke.py); they build the host target — no cross toolchain
needed on Linux CI.
"""

import contextlib
import io
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

PROJECT_ROOT = Path(__file__).resolve().parent.parent
if str(PROJECT_ROOT) not in sys.path:
    sys.path.insert(0, str(PROJECT_ROOT))

from runtime.export_abi import compile_file  # noqa: E402
from runtime.src.interpreter import VakInterpreter  # noqa: E402

CRATE_DIR = PROJECT_ROOT / "native" / "vakvm-rs"

# Programs with verified identical output on both VMs. The first block is the
# pure compiler dialect (docs/compiler-dialect.md); the second block uses the
# subsystems ported after Stage 2 (graphics, pattern matching / tagged
# unions, the sansmatic proof engine, AtmaLipi, semantic guards, the pure-Vak
# event loop, and macros). The remaining corpus files (codex, rupantar,
# python bridge, non-deterministic demos) are documented exclusions in
# docs/compiler-dialect.md.
DIALECT_CORPUS = [
    "examples/data.vak",
    "examples/data_sangrah_udaharan.vak",
    "examples/dosh.vak",
    "examples/fibonacci.vak",
    "examples/namaste.vak",
    "examples/rang_pustakalaya_demo.vak",
    "examples/rekha_ganit_udaharan.vak",
    "examples/tasks.vak",
    "examples/todo_manager_demo.vak",
    "examples/varg.vak",
    "examples/vyapak.vak",
    "examples/webgen.vak",
    "tests/master_test.vak",
]

SUBSYSTEM_CORPUS = [
    "examples/async_library_demo.vak",
    "examples/chitrakala_example.vak",
    "examples/chitrakala_flag.vak",
    "examples/chitrakala_geometric_showcase.vak",
    "examples/chitrakala_mandala.vak",
    "examples/chitrakala_star_weave.vak",
    "examples/chitrakala_yantra.vak",
    "examples/gudhartha_semantic_demo.vak",
    "examples/logical_inference_showcase.vak",
    "examples/macro_examples.vak",
    "examples/tier2_pratyabhijna_phala.vak",
    "examples/tier3_data_types.vak",
    "examples/type_system_v1.vak",
    "examples/unified_test.vak",
]


@contextlib.contextmanager
def _fresh_cwd():
    previous = os.getcwd()
    workdir = tempfile.mkdtemp(prefix="vakparity-")
    os.chdir(workdir)
    try:
        yield
    finally:
        os.chdir(previous)
        shutil.rmtree(workdir, ignore_errors=True)


def _run_python_vak(source_path: Path) -> str:
    source = source_path.read_text(encoding="utf-8")
    buffer = io.StringIO()
    with _fresh_cwd():
        with contextlib.redirect_stdout(buffer):
            VakInterpreter().run(source, filename=str(source_path))
    return buffer.getvalue()


class RustVmParityTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cargo = shutil.which("cargo") or str(Path.home() / ".cargo" / "bin" / "cargo")
        cls.cargo = Path(cargo)
        if not cls.cargo.exists():
            raise unittest.SkipTest("cargo toolchain not found; Rust VM parity skipped")
        try:
            subprocess.run(
                [str(cls.cargo), "build"],
                cwd=CRATE_DIR,
                check=True,
                capture_output=True,
                text=True,
            )
        except (subprocess.CalledProcessError, FileNotFoundError) as error:
            raise unittest.SkipTest(f"cargo build failed: {error}") from error
        exe_name = "vakvm_exec.exe" if os.name == "nt" else "vakvm_exec"
        cls.executable = CRATE_DIR / "target" / "debug" / exe_name
        if not cls.executable.exists():
            raise unittest.SkipTest("vakvm_exec binary missing after build")

    def _run_rust_vak(self, source_path: Path) -> str:
        with tempfile.TemporaryDirectory() as td:
            abi_path = Path(td) / "program.abi.json"
            abi_path.write_text(compile_file(source_path), encoding="utf-8")
            env = os.environ.copy()
            env["VAK_PROJECT_ROOT"] = str(PROJECT_ROOT)
            env["VAK_PYTHON"] = sys.executable
            with _fresh_cwd():
                completed = subprocess.run(
                    [str(self.executable), str(abi_path)],
                    cwd=os.getcwd(),
                    check=False,
                    capture_output=True,
                    text=True,
                    encoding="utf-8",
                    errors="replace",
                    env=env,
                    timeout=180,
                )
            if completed.returncode != 0:
                self.fail(
                    f"native VM exited {completed.returncode} for {source_path.name}: "
                    f"{completed.stderr.strip()[:300]}"
                )
            return completed.stdout

    def test_dialect_corpus_output_parity(self):
        for relative in DIALECT_CORPUS + SUBSYSTEM_CORPUS:
            with self.subTest(source=relative):
                source_path = PROJECT_ROOT / relative
                self.assertTrue(source_path.exists(), f"missing corpus file {relative}")
                python_output = _run_python_vak(source_path)
                rust_output = self._run_rust_vak(source_path)
                self.assertEqual(rust_output, python_output, f"output mismatch for {relative}")

    def test_closure_capture_and_shared_cells(self):
        source = (
            "कर्म गुणक_बनाओ(क):\n"
            "    कर्म गुणक(गण):\n"
            "        वापस गण * क\n"
            "    वापस गुणक\n"
            "चर दोगुना = गुणक_बनाओ(२)\n"
            "चर तिगुना = गुणक_बनाओ(३)\n"
            "मुद्रय दोगुना(५)\n"
            "मुद्रय तिगुना(७)\n"
            "मुद्रय दोगुना(६)\n"
        )
        expected = "10\n21\n12\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "closures.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_bitwise_operators_match_python(self):
        # Note: bitwise ops on bools are rejected by the reference type
        # checker ("'&' के लिए पूर्णांक चाहिए"), so only int expressions are
        # in the language contract; both VMs only ever see checked bytecode.
        source = (
            "मुद्रय ६ & ३\n"
            "मुद्रय ६ | ३\n"
            "मुद्रय ६ ^ ३\n"
            "मुद्रय ~६\n"
            "मुद्रय १ << ४\n"
            "मुद्रय २० >> २\n"
            "मुद्रय -७ // २\n"
            "मुद्रय -७ % २\n"
        )
        expected = "2\n7\n5\n-7\n16\n5\n-4\n1\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "bitwise.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_file_io_builtins_match_python(self):
        source = (
            "लेखन(\"परीक्षा.txt\", \"नमस्ते\")\n"
            "मुद्रय अस्तित्व(\"परीक्षा.txt\")\n"
            "मुद्रय पठन(\"परीक्षा.txt\")\n"
            "लेखन(\"परीक्षा.txt\", \" जगत्\", \"a\")\n"
            "मुद्रय पठन(\"परीक्षा.txt\")\n"
            "बनाओ_निर्देशिका(\"उप\")\n"
            "मुद्रय अस्तित्व(\"उप\")\n"
            "मिटाओ(\"परीक्षा.txt\")\n"
            "मुद्रय अस्तित्व(\"परीक्षा.txt\")\n"
        )
        expected = "True\nनमस्ते\nनमस्ते जगत्\nTrue\nFalse\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "fileio.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)


    def test_bool_arithmetic_matches_python(self):
        # Python bools are int subclasses; macros like `x * (-1 + 2*(x>=0))`
        # rely on it (Session 5 regression for macro_examples.vak).
        source = (
            "चर a = २ * (असत्य)\n"
            "मुद्रय a\n"
            "चर b = सत्य + १\n"
            "मुद्रय b\n"
            "चर c = (३ >= ५) * ७\n"
            "मुद्रय c\n"
            "मुद्रय सत्य == १\n"
        )
        expected = "0\n2\n0\nTrue\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "bool_arith.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_pattern_matching_and_result_tuples(self):
        # Tagged unions (डेटा), प्रत्यभिज्ञा patterns, सिद्ध/असिद्ध result
        # tuples — tier2/tier3/type_system subsystem.
        source = (
            "डेटा विकल्प[T]:\n"
            "    कुछ(T)\n"
            "    रिक्त\n"
            "कर्म भाग(क, ख):\n"
            "    यदि ख == ०:\n"
            "        वापस असिद्ध(\"शून्य\")\n"
            "    वापस सिद्ध(क // ख)\n"
            "कर्म शीर्ष_मान(मान: विकल्प[संख्या]) → संख्या:\n"
            "    प्रत्यभिज्ञा मान:\n"
            "        कुछ(x):\n"
            "            वापस x\n"
            "        रिक्त():\n"
            "            वापस ०\n"
            "मुद्रय शीर्ष_मान(कुछ(५))\n"
            "मुद्रय शीर्ष_मान(रिक्त())\n"
            "चर परिणाम = भाग(१०, २)\n"
            "प्रत्यभिज्ञा परिणाम:\n"
            "    सिद्ध(उत्तर):\n"
            "        मुद्रय \"सफल:\"\n"
            "        मुद्रय उत्तर\n"
            "    असिद्ध(त्रुटि):\n"
            "        मुद्रय \"विफल:\"\n"
            "        मुद्रय त्रुटि\n"
        )
        expected = "5\n0\nसफल:\n5\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "patterns.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_sansmatic_proof_engine_matches_python(self):
        # परिभाषय / नियम / मूल्यांकन / सिद्ध_है — forward + backward chaining.
        source = (
            "परिभाषय(\"अग्नि\", {\"ताप\"})\n"
            "नियम(\"*\", \"HAS\", \"ताप\", \"*\", \"IS\", \"तेज\")\n"
            "मुद्रय मूल्यांकन(\"अग्नि\", \"IS\", \"तेज\")\n"
            "मुद्रय सिद्ध_है(\"अग्नि\", \"IS\", \"तेज\")\n"
            "मुद्रय मूल्यांकन(\"जल\", \"IS\", \"तेज\")\n"
        )
        # The engine's verbose log writes to stdout AND मुद्रय prints the
        # returned message, so each मूल्यांकन line appears twice (Python-verified).
        expected = (
            "[परिभाषा] अग्नि = {ताप}\n"
            "[नियम] * HAS ताप ⇒ * IS तेज\n"
            "[मूल्यांकन✔] अग्नि IS तेज — सिद्ध (derivable) ✓\n"
            "[मूल्यांकन✔] अग्नि IS तेज — सिद्ध (derivable) ✓\n"
            "True\n"
            "[मूल्यांकन✗] जल IS तेज — असिद्ध (not derivable)\n"
            "[मूल्यांकन✗] जल IS तेज — असिद्ध (not derivable)\n"
        )
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "sansmatic.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_dharma_karaka_nyaya_matches_python(self):
        # गूढार्थ semantic guards (runtime/src/semantic_guards.py port).
        source = (
            "चर धर्म = धर्म_निर्माण(\"धनात्मक_संख्या\", \"संख्या\", [\"धनात्मक\", \"सम\"])\n"
            "मुद्रय धर्म_मान्य_है(धर्म, ४२)\n"
            "मुद्रय धर्म_मान्य_है(धर्म, -३)\n"
            "मुद्रय पदार्थ_वर्गीकरण(\"है\")\n"
            "मुद्रय पदार्थ_वर्गीकरण(शून्य)\n"
            "चर रिपोर्ट = न्याय_सिद्धि_रिपोर्ट(\"प\", \"ह\", \"उ\", \"उप\", \"प\")\n"
            "मुद्रय रिपोर्ट[\"valid\"]\n"
        )
        expected = "True\nFalse\nद्रव्य\nअभाव\nTrue\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "guards.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_atmalipi_metadata_matches_python(self):
        source = (
            "चर मूल्य = आत्म_मूल्य(\"शांत है\", \"शान्त\", \"स्वयं_बोध\")\n"
            "मुद्रय मूल्य\n"
            "मुद्रय भाव_पढ़ो(\"शान्त\")\n"
            "मुद्रय अवस्था_पढ़ो(\"LEARNING\")\n"
            "मुद्रय आत्म_भाव(मूल्य)\n"
            "मुद्रय आत्म_मूल(मूल्य)\n"
            "मुद्रय आत्म_है(मूल्य)\n"
            "मुद्रय दीर्घता(सभी_भाव())\n"
        )
        expected = "शांत है {शान्त} [स्वयं_बोध]\nशान्त (CALM)\nसीख_रहा (LEARNING)\nशान्त\nशांत है\nTrue\n16\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "atma.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_chitrakala_canvas_matches_python(self):
        # Graphics: pixel-level canvas operations + colors list parity.
        source = (
            "कैनवास = _chitra_canvas(४, ४, \"श्वेत\")\n"
            "_chitra_line(कैनवास, ०, ०, ३, ३, \"rakta\")\n"
            "_chitra_circle(कैनवास, २, २, १, \"nila\", सत्य)\n"
            "मुद्रय _chitra_width(कैनवास)\n"
            "मुद्रय _chitra_height(कैनवास)\n"
            "मुद्रय कैनवास\n"
            "मुद्रय दीर्घता(_chitra_colors())\n"
            "मुद्रय _chitra_pixel_get(कैनवास, ०, ०)\n"
            "_chitra_save(कैनवास, \"परीक्षा.png\")\n"
            "मुद्रय अस्तित्व(\"परीक्षा.png\")\n"
        )
        expected = "4\n4\nChitraCanvas(4x4)\n50\nChitraColor(255, 0, 0, 255)\nTrue\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "chitra.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_iteration_and_json_builtins_match_python(self):
        source = (
            "मुद्रय enumerate([\"a\", \"b\"])[०]\n"
            "मुद्रय zip([१, २, ३], [४, ५])[१]\n"
            "मुद्रय map(कर्म(x): x * २, [१, २, ३])\n"
            "मुद्रय filter(कर्म(x): x > १, [१, २, ३])\n"
            "मुद्रय जेसन_लिखो({\"नाम\": \"राज\", \"संख्या\": ७})\n"
            "चर विश्लेषित = जेसन_पढ़ो('{\"अ\": 1, \"ब\": [2, 3]}')\n"
            "मुद्रय विश्लेषित[\"अ\"] + विश्लेषित[\"ब\"][१]\n"
            "मुद्रय _math_floor(३.७)\n"
            "मुद्रय _math_degrees(३.१४१५९२६५३५८९७९३)\n"
        )
        expected = "(0, 'a')\n(2, 5)\n[2, 4, 6]\n[2, 3]\n{\"नाम\": \"राज\", \"संख्या\": 7}\n4\n3\n180.0\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "iter_json.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_regex_builtins_match_python(self):
        source = (
            "मुद्रय रेगेक्स_खोज(\"\\\\d+\", \"123abc\")\n"
            "मुद्रय रेगेक्स_खोज(\"^[a-z]+$\", \"Hello\")\n"
            "मुद्रय रेगेक्स_बदलो(\"\\\\d+\", \"#\", \"a1b22\")\n"
            "मुद्रय रेगेक्स_बदलो(\"\\\\s+\", \"_\", \"a b c\")\n"
        )
        expected = "True\nFalse\na#b#\na_b_c\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "regex.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_coroutines_await_and_event_loop_match_python(self):
        # Stage 2 leftover closed: अतुल्यकालिक कर्म + प्रतीक्षा + async_sleep +
        # timers drive the same event-loop schedule on both VMs (probes 1/2/5
        # from the differential harness, byte-verified).
        source = (
            "अतुल्यकालिक कर्म पृष्ठभूमि():\n"
            "    मुद्रय \"bg-1\"\n"
            "    प्रतीक्षा async_sleep(0.03)\n"
            "    मुद्रय \"bg-2\"\n"
            "\n"
            "अतुल्यकालिक कर्म कार्य():\n"
            "    मुद्रय \"task-1\"\n"
            "    प्रतीक्षा async_sleep(0.05)\n"
            "    मुद्रय \"task-2\"\n"
            "\n"
            "अतुल्यकालिक कर्म जोड़():\n"
            "    प्रत्यागच्छ ४० + २\n"
            "\n"
            "सेट_टाइमआउट(पृष्ठभूमि, 10)\n"
            "चर परिणाम = प्रतीक्षा कार्य()\n"
            "मुद्रय \"result \" + पाठ_कर(परिणाम)\n"
            "चर योग = प्रतीक्षा जोड़()\n"
            "मुद्रय \"sum \" + पाठ_कर(योग)\n"
        )
        expected = "task-1\nbg-1\nbg-2\ntask-2\nresult None\nsum 42\n"
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "coroutines.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_coroutine_error_propagation_matches_python(self):
        # Uncaught throws crossing an await boundary carry Python's exact
        # message shape (VMError + attached stack-trace header), and errors
        # propagate through nested awaits unchanged.
        source = (
            "कर्म गहरा():\n"
            "    उत्क्षिप \"deep-boom\"\n"
            "\n"
            "अतुल्यकालिक कर्म विफल():\n"
            "    मुद्रय \"fail-start\"\n"
            "    प्रतीक्षा async_sleep(0.01)\n"
            "    गहरा()\n"
            "\n"
            "अतुल्यकालिक कर्म बाहरी():\n"
            "    प्रतीक्षा विफल()\n"
            "\n"
            "कर्म रक्षक():\n"
            "    प्रयत्न:\n"
            "        प्रतीक्षा बाहरी()\n"
            "    दोष त्रुटि:\n"
            "        मुद्रय \"caught: \" + पाठ_कर(त्रुटि)\n"
            "\n"
            "रक्षक()\n"
            "मुद्रय \"after-guard\"\n"
        )
        expected = (
            "fail-start\n"
            "caught: Unhandled exception: deep-boom\n"
            "वाक् आवाहन-पथ (Vak Stack Trace):\n"
            "after-guard\n"
        )
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "coroutine_errors.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_threads_match_python_schedule(self):
        # धागा_शुरू bodies interleave with the main program exactly as
        # Python's GIL-serialized threads do for sleep-synchronized programs
        # (both threads' first prints, then both wakes, in wake order).
        source = (
            "कर्म धागा_कार्य(नाम):\n"
            "    मुद्रय \"thread: \" + नाम\n"
            "    निद्रा(0.02)\n"
            "    मुद्रय \"thread-done: \" + नाम\n"
            "\n"
            "मुद्रय \"main-start\"\n"
            "चर t1 = धागा_शुरू(धागा_कार्य, [\"अ\"])\n"
            "चर t2 = धागा_शुरू(धागा_कार्य, [\"बी\"])\n"
            "निद्रा(0.1)\n"
            "मुद्रय \"main-end\"\n"
        )
        expected = (
            "main-start\n"
            "thread: अ\n"
            "thread: बी\n"
            "thread-done: अ\n"
            "thread-done: बी\n"
            "main-end\n"
        )
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "threads.vak"
            source_path.write_text(source, encoding="utf-8")
            # The Rust VM's cooperative green-thread clock is deterministic:
            # equal sleeps always wake in start order, so the exact schedule
            # is assertable there.
            self.assertEqual(self._run_rust_vak(source_path), expected)
            # CPython's OS threads guarantee nothing about interleaving for
            # equal sleeps — the GIL hands control to whichever thread the
            # OS picked, so अ may run to completion before बी starts, the
            # wake order may reverse, or the audit's exact order may appear.
            # The only Python-side contract: the same six lines, with
            # main-start first (printed before धागा_शुरू spawns anything).
            # The exact deterministic schedule is asserted on the Rust side
            # above.
            python_out = _run_python_vak(source_path)
            python_lines = python_out.strip().splitlines()
            self.assertEqual(python_lines[0], "main-start", msg=python_out)
            self.assertEqual(
                sorted(python_lines),
                sorted(expected.strip().splitlines()),
                msg=python_out,
            )

    # ── पायथन_* bridge (native VM drives a persistent Python session) ──────

    def test_pybridge_math_json_parity(self):
        source = (
            "चर गणित = पायथन_आयात(\"math\")\n"
            "मुद्रय गणित.sqrt(१६)\n"
            "मुद्रय गणित.pi\n"
            "मुद्रय गणित.factorial(५)\n"
            "मुद्रय गणित.gcd(४८, १८)\n"
            "चर जे = पायथन_आयात(\"json\")\n"
            "चर प = जे.loads('{\"a\": 1, \"b\": [2, 3]}')\n"
            "मुद्रय प[\"a\"]\n"
            "मुद्रय प[\"b\"]\n"
            "मुद्रय जे.dumps({\"x\": १, \"y\": [२, ३]})\n"
            "मुद्रय गणित\n"
        )
        expected = (
            "4.0\n"
            "3.141592653589793\n"
            "120\n"
            "6\n"
            "1\n"
            "[2, 3]\n"
            '{"x": 1, "y": [2, 3]}\n'
            f"{repr(__import__('math'))}\n"
        )
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "pybridge_math.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_pybridge_error_parity(self):
        source = (
            "चर ग = पायथन_आयात(\"math\")\n"
            "प्रयत्न:\n"
            "    चर ख = पायथन_आयात(\"no_such_mod_12345\")\n"
            "दोष ई:\n"
            "    मुद्रय \"caught:\", ई\n"
            "प्रयत्न:\n"
            "    चर य = ग.bogus_attr\n"
            "दोष ई:\n"
            "    मुद्रय \"caught:\", ई\n"
            "प्रयत्न:\n"
            "    चर प = ग._pi\n"
            "दोष ई:\n"
            "    मुद्रय \"caught:\", ई\n"
            "प्रयत्न:\n"
            "    ग()\n"
            "दोष ई:\n"
            "    मुद्रय \"caught:\", ई\n"
        )
        expected = (
            "caught: Error calling builtin: Cannot import module 'no_such_mod_12345': "
            "No module named 'no_such_mod_12345'\n"
            "caught: Attribute 'bogus_attr' not found in math\n"
            "caught: Object has no attribute '_pi'\n"
            "caught: Error calling builtin: Object math is not callable\n"
        )
        with tempfile.TemporaryDirectory() as td:
            source_path = Path(td) / "pybridge_errors.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_pybridge_exec_gate_blocks_by_default(self):
        source = (
            "प्रयत्न:\n"
            "    पायथन_चलाओ(\"value = 42\")\n"
            "दोष ई:\n"
            "    मुद्रय \"caught:\", ई\n"
            "प्रयत्न:\n"
            "    पायथन_मूल्यांकन(\"1 + 2\")\n"
            "दोष ई:\n"
            "    मुद्रय \"caught:\", ई\n"
        )
        gate_message = (
            "Error calling builtin: पायथन_चलाओ executes arbitrary Python code and is "
            "disabled by default for safety. Set VAK_ALLOW_PYTHON_EXEC=1 to enable it. "
            "(पायथन_चलाओ स्वैच्छिक Python कोड चलाता है; सहमति देने के लिए "
            "VAK_ALLOW_PYTHON_EXEC=1 सेट करें।)"
        )
        eval_gate_message = gate_message.replace("पायथन_चलाओ", "पायथन_मूल्यांकन")
        expected = f"caught: {gate_message}\ncaught: {eval_gate_message}\n"
        with tempfile.TemporaryDirectory() as td, mock.patch.dict(
            os.environ, {}, clear=False
        ):
            os.environ.pop("VAK_ALLOW_PYTHON_EXEC", None)
            source_path = Path(td) / "pybridge_gate.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)

    def test_pybridge_consented_exec_eval_parity(self):
        # exec injects __builtins__ into the fresh globals dict, so the
        # wrapper's str() is environment-dependent — keys() is the stable
        # observable (insertion order: __builtins__ first, then the code's).
        source = (
            "चर परिणाम = पायथन_चलाओ(\"value = 42\")\n"
            "मुद्रय परिणाम.keys()\n"
            "प्रयत्न:\n"
            "    चर ख = परिणाम.value\n"
            "दोष ई:\n"
            "    मुद्रय \"caught:\", ई\n"
            "मुद्रय पायथन_मूल्यांकन(\"1 + 2\")\n"
        )
        expected = (
            "dict_keys(['__builtins__', 'value'])\n"
            "caught: Attribute 'value' not found in exec\n"
            "3\n"
        )
        with tempfile.TemporaryDirectory() as td, mock.patch.dict(
            os.environ, {"VAK_ALLOW_PYTHON_EXEC": "1"}, clear=False
        ):
            source_path = Path(td) / "pybridge_exec.vak"
            source_path.write_text(source, encoding="utf-8")
            self.assertEqual(self._run_rust_vak(source_path), expected)
            self.assertEqual(_run_python_vak(source_path), expected)


if __name__ == "__main__":
    unittest.main()
