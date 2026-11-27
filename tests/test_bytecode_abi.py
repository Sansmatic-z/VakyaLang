import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


PROJECT_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if PROJECT_ROOT not in sys.path:
    sys.path.insert(0, PROJECT_ROOT)

from runtime.export_abi import compile_file
from runtime.src.bytecode import ABI_FORMAT, ABI_VERSION, Bytecode
from runtime.src.interpreter import VakInterpreter
from runtime.src.vm import VakVM


class BytecodeAbiTests(unittest.TestCase):
    def compile_source(self, source: str, filename: str = "<test>") -> Bytecode:
        interpreter = VakInterpreter()
        return interpreter.compile_only(source, filename=filename)

    def run_bytecode(self, bytecode: Bytecode) -> tuple[object, str]:
        vm = VakVM()
        buffer = io.StringIO()
        with contextlib.redirect_stdout(buffer):
            result = vm.run(bytecode)
        return result, buffer.getvalue()

    def test_abi_roundtrip_preserves_nested_functions_and_defaults(self):
        source = """
कर्म बनाओ(a):
    कर्म भीतर(b):
        वापस a + b
    वापस भीतर

मान plus = बनाओ(१०)
मुद्रय plus(५)

मान दुगुना = lambda n: n * २
मुद्रय दुगुना(७)

कर्म जोड़ो(a, b=३):
    वापस a + b

मुद्रय जोड़ो(१)
"""
        bytecode = self.compile_source(source)
        roundtripped = Bytecode.from_abi_json(bytecode.to_abi_json())

        _, original_output = self.run_bytecode(bytecode)
        _, roundtrip_output = self.run_bytecode(roundtripped)

        self.assertEqual(roundtrip_output, original_output)
        self.assertEqual(roundtrip_output.splitlines(), ["15", "14", "4"])

    def test_abi_dict_contains_versioned_envelope_and_metadata(self):
        source = """
कर्म योग(a, b):
    वापस a + b
"""
        bytecode = self.compile_source(source, filename="examples/demo.vak")
        abi = bytecode.to_abi_dict()

        self.assertEqual(abi["format"], ABI_FORMAT)
        self.assertEqual(abi["version"], ABI_VERSION)
        self.assertEqual(abi["bytecode"]["source_path"], "examples/demo.vak")
        self.assertIn("योग", abi["bytecode"]["functions"])

    def test_abi_keeps_booleans_distinct_from_integers(self):
        source = """
मुद्रय १
मुद्रय सत्य
मुद्रय ०
मुद्रय असत्य
"""
        bytecode = self.compile_source(source)
        constants = bytecode.to_abi_dict()["bytecode"]["constants"]
        kinds = [item["kind"] for item in constants]

        self.assertGreaterEqual(kinds.count("int"), 2)
        self.assertGreaterEqual(kinds.count("bool"), 2)

    def test_to_bytes_writes_json_abi_container(self):
        bytecode = self.compile_source("मुद्रय २ + ३\n")
        raw = bytecode.to_bytes()

        self.assertTrue(raw.lstrip().startswith(b"{"))
        parsed = json.loads(raw.decode("utf-8"))
        self.assertEqual(parsed["format"], ABI_FORMAT)
        self.assertEqual(parsed["version"], ABI_VERSION)

    def test_bytes_roundtrip_is_byte_identical(self):
        bytecode = self.compile_source(
            "कर्म योग(a):\n    वापस a + १\nमुद्रय योग(५)\n"
        )
        raw = bytecode.to_bytes()

        roundtripped = Bytecode.from_bytes(raw)
        self.assertEqual(roundtripped.to_abi_json(), bytecode.to_abi_json())
        self.assertEqual(roundtripped.to_bytes(), raw)

    def test_from_bytes_auto_detects_json_and_legacy_pickle(self):
        import pickle

        source = "कर्म योग(a):\n    वापस a + १\nमुद्रय योग(५)\n"
        bytecode = self.compile_source(source)

        json_loaded = Bytecode.from_bytes(bytecode.to_bytes())
        _, json_output = self.run_bytecode(json_loaded)
        self.assertEqual(json_output.strip(), "6")
        self.assertIn("योग", json_loaded.functions)

        legacy = pickle.dumps({
            'name': bytecode.name,
            'code': bytes(bytecode.code),
            'constants': bytecode.constants,
            'var_names': bytecode.var_names,
            'param_names': bytecode.param_names,
            'defaults': bytecode.defaults,
            'varargs_name': bytecode.varargs_name,
            'num_params': bytecode.num_params,
            'global_names': bytecode.global_names,
            'nonlocal_names': bytecode.nonlocal_names,
            'local_names': bytecode.local_names,
            'closure_names': bytecode.closure_names,
            'type_hints': bytecode.type_hints,
            'source_path': bytecode.source_path,
        })
        with self.assertWarns(DeprecationWarning):
            legacy_loaded = Bytecode.from_bytes(legacy)
        self.assertEqual(legacy_loaded.code, bytecode.code)
        self.assertEqual(legacy_loaded.var_names, bytecode.var_names)
        self.assertEqual(legacy_loaded.source_path, bytecode.source_path)

    def test_cli_compile_then_run_compiled_file_identical_output(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            source_path = Path(temp_dir) / "prog.vak"
            source_path.write_text(
                "कर्म दुगुना(n):\n    वापस n * २\nमुद्रय दुगुना(२१)\n",
                encoding="utf-8",
            )

            compiled = subprocess.run(
                [sys.executable, "vak.py", "--compile", str(source_path)],
                cwd=PROJECT_ROOT,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
            )
            self.assertEqual(
                compiled.returncode, 0, msg=compiled.stderr or compiled.stdout
            )

            vakc_path = source_path.with_suffix(".vakc")
            raw = vakc_path.read_bytes()
            self.assertTrue(raw.lstrip().startswith(b"{"))
            self.assertTrue(vakc_path.with_suffix(".vakc.meta.json").exists())

            run_source = subprocess.run(
                [sys.executable, "vak.py", str(source_path)],
                cwd=PROJECT_ROOT,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
            )
            run_compiled = subprocess.run(
                [sys.executable, "vak.py", str(vakc_path)],
                cwd=PROJECT_ROOT,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
            )
            self.assertEqual(run_source.returncode, 0, msg=run_source.stderr)
            self.assertEqual(
                run_compiled.returncode, 0, msg=run_compiled.stderr
            )
            self.assertEqual(run_compiled.stdout, run_source.stdout)
            self.assertEqual(run_compiled.stdout.strip(), "42")

    def test_export_abi_cli_helper_writes_valid_json(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            source_path = os.path.join(temp_dir, "prog.vak")
            with open(source_path, "w", encoding="utf-8") as source_file:
                source_file.write("मुद्रय २ + ३\n")

            abi_json = compile_file(source_path)
            roundtripped = Bytecode.from_abi_json(abi_json)
            _, output = self.run_bytecode(roundtripped)
            self.assertEqual(output.strip(), "5")


if __name__ == "__main__":
    unittest.main()
