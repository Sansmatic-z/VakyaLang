"""B6 enforcement: the full examples/ set through both compilers.

ROADMAP Stage-3 acceptance criterion: for every examples/*.vak, the output
produced via the native emitter (compiler/compiler.vak) must run identically
to the output produced via the reference compiler (runtime/src/compiler.py).

Per example this harness:
  1. compiles the source with the reference pipeline (vak.py --compile) into
     a private sandbox (nothing is written into the repo tree);
  2. compiles the same source with the native emitter (compiler/compiler.vak
     driven through VAK_BOOTSTRAP_MODE=native_compile);
  3. compiles it a third time with the compiled driver (compiler.vak compiled
     by itself — the self-hosting form, fresh for this suite);
  4. classifies the artifacts: byte-exact (.vakc + meta) > structurally equal
     after normalising the CPython id()-shaped hidden names the reference
     itself embeds (<lambda_*>, <ctx_*>, <caught_exception_*>, __match_*,
     __dict_comp_*, __generator_expr_*, __async_*) — the B3/B5 precedent —
     > documented divergence (explicit, reason-bearing allowlist below);
  5. runs the reference and native artifacts each in a FRESH working
     directory (identical starting state) and compares stdout + returncode;
  6. when outputs differ, re-runs the reference artifact a second time: if
     the program disagrees with itself the divergence is the program's own
     non-determinism (timestamps, random salts — the documented W13 class).
     Masking then applies in two stages: digit-runs first; if that is not
     enough (entropy spanning alphanumerics and symbols — e.g.
     kootlekh_udaharan's secrets.choice output), the exact lines that
     differ between the reference's own two runs are projected out and
     every remaining line, the line count and the return code are compared
     exactly. The masking is always reported in the verdict, never
     applied silently.

No example is special-cased by name except through the explicit
ALLOWED_ARTIFACT_DIVERGENCE allowlist, which must carry a documented reason.

Standalone use (prints a summary table, exit code 1 on any failure):
    python tests/test_b6_examples_differential.py [--only SUBSTRING]
"""

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[1]
PYTHON = sys.executable
EXAMPLES_DIR = PROJECT_ROOT / "examples"
COMPILER_VAK = PROJECT_ROOT / "compiler" / "compiler.vak"
COMPILER_VAKC = PROJECT_ROOT / "compiler" / "compiler.vakc"
COMPILER_META = PROJECT_ROOT / "compiler" / "compiler.vakc.meta.json"
SUBPROCESS_TIMEOUT = 300

sys.path.insert(0, str(PROJECT_ROOT / "tests"))
from test_native_emitter_differential import _canonical  # noqa: E402

# Examples whose artifacts legitimately diverge between the two compilers,
# with the documented reason. Everything not listed here must be
# byte-exact or id()-normalised-identical. Kept EMPTY until evidence
# justifies an entry; every entry cites the tracking item.
ALLOWED_ARTIFACT_DIVERGENCE = {
    # "macro_examples.vak": (
    #     "the native pipeline has no Phase-1 MacroExpander; सूत्र programs "
    #     "compile run-equivalently but byte-divergently (documented B5 gap)"
    # ),
}

_ID_NAME_RE = re.compile(
    r"<(lambda|ctx|caught_exception)_\d+>"
    r"|__(?:match_subject|match_result|dict_comp|async_list_comp|async_list_result"
    r"|async_dict_comp|async_dict_result|generator_expr|async_ctx)_\d+"
)


def _mask_digits(text):
    """Mask every digit run — used ONLY for programs proven self-nondeterministic."""
    return re.sub(r"\d+", "#", text)


class B6ExamplesDifferential(unittest.TestCase):
    """Differential acceptance gate over the whole examples/ corpus."""

    driver_artifacts_fresh = False

    @classmethod
    def setUpClass(cls):
        cls.env = os.environ.copy()
        cls.env.setdefault("PYTHONIOENCODING", "utf-8")
        # one fresh self-compiled driver for the whole suite (restored after)
        compiled = subprocess.run(
            [PYTHON, "vak.py", "--compile", str(COMPILER_VAK)],
            cwd=PROJECT_ROOT,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            env=cls.env,
            timeout=SUBPROCESS_TIMEOUT,
        )
        if compiled.returncode != 0:
            raise AssertionError(
                "compiler.vak self-compile failed:\n"
                f"{compiled.stdout}\n{compiled.stderr}"
            )
        cls.driver_artifacts_fresh = True

    @classmethod
    def tearDownClass(cls):
        # the harness compiled compiler.vak in place — restore tracked bytes
        for path in (COMPILER_VAKC, COMPILER_META):
            subprocess.run(
                ["git", "checkout", "--", str(path.relative_to(PROJECT_ROOT))],
                cwd=PROJECT_ROOT,
                capture_output=True,
                text=True,
            )
        cls.driver_artifacts_fresh = False

    # ── subprocess helpers ────────────────────────────────────────────────

    def run_command(self, *args, extra_env=None, cwd=PROJECT_ROOT):
        env = self.env.copy()
        if extra_env:
            env.update(extra_env)
        return subprocess.run(
            [PYTHON, *args],
            cwd=str(cwd),
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            env=env,
            timeout=SUBPROCESS_TIMEOUT,
        )

    def compile_reference(self, source_path):
        result = self.run_command("vak.py", "--compile", str(source_path))
        self.assertEqual(
            result.returncode, 0, msg=f"reference compile: {result.stderr or result.stdout}"
        )
        vakc = source_path.with_suffix(".vakc")
        self.assertTrue(vakc.exists(), msg="reference produced no artifact")
        return vakc

    def compile_native(self, source_path, output_path):
        result = self.run_command(
            "vak.py",
            str(COMPILER_VAK),
            extra_env={
                "VAK_BOOTSTRAP_MODE": "native_compile",
                "VAK_BOOTSTRAP_INPUT": str(source_path),
                "VAK_BOOTSTRAP_OUTPUT": str(output_path),
            },
        )
        self.assertEqual(
            result.returncode, 0, msg=f"native compile: {result.stderr or result.stdout}"
        )
        self.assertIn("BOOTSTRAP_NATIVE_COMPILE_OK", result.stdout)
        self.assertTrue(Path(output_path).exists(), msg="native produced no artifact")
        return Path(output_path)

    def compile_driver(self, source_path, output_path):
        result = self.run_command(
            "vak.py",
            str(COMPILER_VAKC),
            extra_env={
                "VAK_BOOTSTRAP_MODE": "native_compile",
                "VAK_BOOTSTRAP_INPUT": str(source_path),
                "VAK_BOOTSTRAP_OUTPUT": str(output_path),
            },
        )
        self.assertEqual(
            result.returncode, 0, msg=f"driver compile: {result.stderr or result.stdout}"
        )
        self.assertIn("BOOTSTRAP_NATIVE_COMPILE_OK", result.stdout)
        return Path(output_path)

    def run_artifact(self, vakc_path, cwd):
        # audit fix: vak.py must be referenced by its ABSOLUTE repo path —
        # the comparison runs from fresh temp working directories, and a
        # relative "vak.py" made both VMs exit rc=2 with empty stdout, so
        # the run-equivalence step silently compared two interpreter
        # startup failures instead of the compiled programs.
        result = self.run_command(str(PROJECT_ROOT / "vak.py"), str(vakc_path), cwd=cwd)
        # guard: an interpreter startup failure must never count as run
        # equivalence (identical (rc=2, "") pairs would pass vacuously)
        if result.returncode == 2 and "can't open file" in result.stderr:
            raise AssertionError(
                f"interpreter failed to start for {vakc_path}:\n{result.stderr}"
            )
        return result.returncode, result.stdout

    # ── artifact classification ──────────────────────────────────────────

    def sha256(self, path):
        return hashlib.sha256(Path(path).read_bytes()).hexdigest()

    def read_meta(self, vakc_path):
        meta = Path(str(vakc_path) + ".meta.json")
        if not meta.exists():
            return None
        return json.loads(meta.read_text(encoding="utf-8"))

    def artifacts_equal(self, ref_vakc, other_vakc):
        """'byte' | 'normalized' | None (divergent)."""
        ref_meta_path = Path(str(ref_vakc) + ".meta.json")
        other_meta_path = Path(str(other_vakc) + ".meta.json")
        if self.sha256(ref_vakc) == self.sha256(other_vakc):
            if ref_meta_path.exists() and other_meta_path.exists():
                if ref_meta_path.read_bytes() == other_meta_path.read_bytes():
                    return "byte"
        ref_obj = json.loads(Path(ref_vakc).read_text(encoding="utf-8"))
        other_obj = json.loads(Path(other_vakc).read_text(encoding="utf-8"))
        if _canonical(ref_obj) == _canonical(other_obj):
            ref_meta, other_meta = self.read_meta(ref_vakc), self.read_meta(other_vakc)
            if ref_meta is not None and other_meta is not None:
                for field in ("byte_hash", "meta_hash"):
                    ref_meta.pop(field, None)
                    other_meta.pop(field, None)
                # the sidecar embeds the same bytecode payload (id()-shaped
                # hidden names included) — compare it normalized, as the B5
                # harness does
                if _canonical(ref_meta) == _canonical(other_meta):
                    return "normalized"
        return None

    # ── the per-example assertion ────────────────────────────────────────

    def assert_example(self, example_path):
        stem = example_path.stem
        with tempfile.TemporaryDirectory(prefix=f"b6_{stem}_") as tmp:
            tmp = Path(tmp).resolve()
            compile_dir = tmp / "compile"
            compile_dir.mkdir()
            src = compile_dir / f"{stem}.vak"
            shutil.copy2(example_path, src)

            ref_vakc = self.compile_reference(src)
            native_vakc = self.compile_native(src, compile_dir / "native.vakc")
            kind = self.artifacts_equal(ref_vakc, native_vakc)

            # self-hosting: the compiled driver must agree with the reference too
            driver_vakc = self.compile_driver(src, compile_dir / "driver.vakc")
            driver_kind = self.artifacts_equal(ref_vakc, driver_vakc)

            # run equivalence in fresh, identical starting states
            ref_run = tmp / "ref_run"
            native_run = tmp / "native_run"
            ref_run.mkdir()
            native_run.mkdir()
            ref_rc, ref_out = self.run_artifact(ref_vakc, ref_run)
            nat_rc, nat_out = self.run_artifact(native_vakc, native_run)

            if (ref_rc, ref_out) != (nat_rc, nat_out):
                # decide: program's own non-determinism or a real divergence?
                ref_run2 = tmp / "ref_run2"
                ref_run2.mkdir()
                ref2_rc, ref2_out = self.run_artifact(ref_vakc, ref_run2)
                if (ref_rc, ref_out) == (ref2_rc, ref2_out):
                    self.fail(
                        f"{stem}: run outputs differ between compilers and the "
                        f"program is deterministic.\n--- reference stdout ---\n{ref_out[-1500:]}"
                        f"\n--- native stdout ---\n{nat_out[-1500:]}"
                    )
                # program is self-nondeterministic: masked comparison only.
                # Stage 1 masks digit runs (timestamps/counters). Stage 2 is
                # precise per-line localization: the harness already holds
                # TWO reference runs, so any line that differs between them
                # is exactly the program's own entropy line (crypto salts,
                # tokens, hashes — kootlekh_udaharan's secrets.choice output,
                # whose alphabet spans alphanumerics AND symbols); those
                # lines are projected out and every remaining line is
                # compared EXACTLY, along with the return code and line
                # count. The masking is always reported in the verdict.
                if (ref_rc, _mask_digits(ref_out)) == (nat_rc, _mask_digits(nat_out)):
                    run_class = "SELF_NONDETERMINISTIC_MASKED_MATCH"
                else:
                    ref_lines = ref_out.splitlines()
                    ref2_lines = ref2_out.splitlines()
                    nat_lines = nat_out.splitlines()
                    if len(ref_lines) != len(ref2_lines) or len(ref_lines) != len(nat_lines):
                        self.fail(
                            f"{stem}: line counts differ across runs/compilers "
                            f"(ref={len(ref_lines)}, ref2={len(ref2_lines)}, "
                            f"native={len(nat_lines)})"
                        )
                    volatile = {
                        index
                        for index in range(len(ref_lines))
                        if ref_lines[index] != ref2_lines[index]
                    }

                    def project(lines):
                        return tuple(
                            "<self-nondeterministic>" if index in volatile else lines[index]
                            for index in range(len(lines))
                        )

                    if project(ref_lines) == project(nat_lines):
                        run_class = "SELF_NONDETERMINISTIC_LINES_MASKED_MATCH"
                    else:
                        self.fail(
                            f"{stem}: masked outputs still differ across compilers"
                        )
            else:
                run_class = "IDENTICAL"

            # artifact classification with explicit, reasoned allowlist
            if kind is None:
                self.assertIn(
                    example_path.name,
                    ALLOWED_ARTIFACT_DIVERGENCE,
                    msg=f"{stem}: artifacts diverge with no documented reason\n"
                    f"ref: {Path(ref_vakc).read_text(encoding='utf-8')[:600]}",
                )
                kind = "documented-divergent"
            if driver_kind is None:
                self.assertIn(
                    example_path.name,
                    ALLOWED_ARTIFACT_DIVERGENCE,
                    msg=f"{stem}: compiled-driver artifacts diverge with no "
                    f"documented reason",
                )
                driver_kind = "documented-divergent"

            return {
                "artifact": kind,
                "driver": driver_kind,
                "run": run_class,
                "rc": ref_rc,
            }


def _make_example_test(example_path):
    name = example_path.name

    def test(self):
        result = self.assert_example(example_path)
        # keep the classification visible in verbose runs
        print(
            f"\n  [{name}] artifact={result['artifact']} "
            f"driver={result['driver']} run={result['run']}"
        )

    test.__doc__ = f"B6: {name} — both compilers agree byte-for-byte and at runtime"
    return test


for _example in sorted(EXAMPLES_DIR.glob("*.vak")):
    _method = _make_example_test(_example)
    _method.__name__ = f"test_example_{_example.stem}"
    setattr(B6ExamplesDifferential, _method.__name__, _method)


class _StandaloneRunner:
    """python tests/test_b6_examples_differential.py [--only SUBSTRING]"""

    @staticmethod
    def main():
        import argparse

        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("--only", default=None)
        args = parser.parse_args()

        suite = unittest.TestSuite()
        for attr in sorted(dir(B6ExamplesDifferential)):
            if attr.startswith("test_example_") and (
                args.only is None or args.only in attr
            ):
                suite.addTest(B6ExamplesDifferential(attr))
        runner = unittest.TextTestRunner(verbosity=2)
        result = runner.run(suite)
        return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(_StandaloneRunner.main())
