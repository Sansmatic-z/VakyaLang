# ⚙️ GitHub Actions, Pages & Release Workflow Setup Guide

Two CI workflows are already active on `Sansmatic-z/VakyaLang`:
- `.github/workflows/python-reference-runtime.yml`
- `.github/workflows/sansmatic-production.yml`

Because the Personal Access Token used during the v2.18.1 consolidation had
`Contents: Read & Write` without `Workflows: Read & Write` or `Pages: Read & Write`,
GitHub blocks automated pushes to `.github/workflows/` and API-level Pages
enablement. Ready-to-use workflow files have been prepared in
[`docs/workflows/`](workflows/):

| File | Purpose |
|---|---|
| `docs/workflows/pages.yml` | Deploys `vak_website/` to GitHub Pages |
| `docs/workflows/release.yml` | Runs tests, builds wheels & Linux/Windows Rust binaries, publishes GitHub Releases on `v*` tags |
| `docs/workflows/python-reference-runtime.yml` | Adds `fetch-depth: 0` (for `setuptools_scm` tag versions) and `workflow_dispatch` manual run button |
| `docs/workflows/sansmatic-production.yml` | Adds `fetch-depth: 0` and `workflow_dispatch` manual run button |

## How to Enable Them in 2 Minutes (No Coding Required)

1. **Enable GitHub Pages:**
   Open **Settings → Pages** in `Sansmatic-z/VakyaLang`, and under **Build and deployment → Source**, choose **GitHub Actions**.
2. **Add `pages.yml` and `release.yml` (either option works):**
   - **Option A (GitHub Web UI):** Go to `.github/workflows/` → **Add file → Create new file**, name it `pages.yml` (and repeat for `release.yml`), and copy-paste the contents from `docs/workflows/pages.yml` and `docs/workflows/release.yml`.
   - **Option B (Update PAT Permissions):** In GitHub **Settings → Developer settings → Fine-grained tokens**, enable **Workflows: Read and write** and **Pages: Read and write**, then copy `docs/workflows/*.yml` into `.github/workflows/` and push.
