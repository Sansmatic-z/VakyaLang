# 🏷️ Version Control, Tagging & Release Guide

VakyaLang uses **Semantic Versioning (`MAJOR.MINOR.PATCH`)** powered automatically by Git tags and `setuptools_scm` (configured in `pyproject.toml`).

## How Versions Work

- **Source of Truth:** Git tags of the form `vX.Y.Z` (for example, `v2.18.0-bootstrap`, `v2.18.1`).
- **Automatic Python Package Version:** `pyproject.toml` reads the latest Git tag via `setuptools_scm` and generates `runtime/_version.py` during builds.
- **Native Rust Crate Version:** `native/vakvm-rs/Cargo.toml` tracks the crate release version.

## Safe Development Workflow (Testing Fork → Main)

1. **Test on your testing branch/fork first** (e.g., `math-logic-test/VakyaLang` or a feature branch) so `Sansmatic-z/VakyaLang` `main` always stays safe and runnable.
2. **Verify all tests pass** before merging:
   ```bash
   python master_test.py
   python runtime/run_tests.py
   python -m unittest discover -s tests -p "test_*.py"
   ```
3. **Merge via Pull Request** into `Sansmatic-z/VakyaLang` (`main`) and verify both GitHub Actions workflows (`Python Reference Runtime` and `Sansmatic Production`) turn green.
4. **Update `CHANGELOG.md` and `project-memory/`** with timestamped notes so continuity is never lost.

## Cutting a New Version Tag

When `main` is green and ready for a release:

```bash
git checkout main
git pull origin main
git tag -a v2.18.1 -m "Release v2.18.1"
git push origin v2.18.1
```

Pushing a `v*` tag automatically triggers `.github/workflows/release.yml`, which verifies tests, builds Python wheels/sdists, builds Linux and Windows native Rust binaries, and publishes a GitHub Release.
