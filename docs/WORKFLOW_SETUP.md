# ⚙️ GitHub Actions, Pages & Release Workflows

All four GitHub Actions workflows are now installed and active in `.github/workflows/`:

| Workflow | Trigger | Purpose |
|---|---|---|
| `.github/workflows/python-reference-runtime.yml` | Push / PR / Manual | Ubuntu + Windows Python 3.11–3.12 parity & core tests + wheel/sdist build |
| `.github/workflows/sansmatic-production.yml` | Push / PR / Manual | Full 584-test Ubuntu + Windows Python 3.11–3.13 suite + `master_test.py` + Docker build |
| `.github/workflows/pages.yml` | Push to `vak_website/**` / Manual | Deploys `vak_website/` to GitHub Pages |
| `.github/workflows/release.yml` | Tag `v*` / Manual | Verifies tests, builds Python packages + Linux/Windows native Rust binaries, and publishes a GitHub Release |

## GitHub Pages One-Time Check

If the repository Pages setting is not yet switched to **GitHub Actions**:
1. Open **Settings → Pages** on `Sansmatic-z/VakyaLang`.
2. Under **Build and deployment → Source**, select **GitHub Actions**.
3. Open the **Actions** tab → **Deploy GitHub Pages** → **Run workflow** (or push any update to `vak_website/`).
