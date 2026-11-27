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

PROJECT_ROOT = Path(__file__).resolve().parent.parent
if str(PROJECT_ROOT) not in sys.path:
    sys.path.insert(0, str(PROJECT_ROOT))

from runtime.export_abi import compile_file  # noqa: E402
from runtime.src.interpreter import VakInterpreter  # noqa: E402

CRATE_DIR = PROJECT_ROOT / "native" / "vakvm-rs"

# Dialect programs with verified identical output on both VMs. Every entry
# must avoid the out-of-dialect features documented in
# docs/compiler-dialect.md (async, vibhakti, sansmatic, codex, graphics,
# python bridge).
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
        for relative in DIALECT_CORPUS:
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


if __name__ == "__main__":
    unittest.main()
