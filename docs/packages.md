# VakPack — Package Manager Guide (`vpm.py`)

VakPack (वाक्-पैकेज) is the package manager for VakyaLang. It manages
dependencies in a `vakya.json` manifest, installs packages into
`वाक्_ग्रंथालय/` (the package directory, analogous to `node_modules`), and
integrates with the VM import path.

## Commands

```bash
python vpm.py init                    # create a vakya.json manifest
python vpm.py install <name>[@ver]    # install a package
python vpm.py list                    # list installed packages
python vpm.py remove <name>           # remove a package
python vpm.py search <query>          # search the registry
python vpm.py info <name>             # package metadata
python vpm.py update                  # refresh declared dependencies
python vpm.py cache info|clear        # inspect/clear the local cache
python vpm.py bundle --lib <mod> --output <dir>   # build a package bundle
```

## Project layout

```
my-project/
├── vakya.json            # manifest (नाम/संस्करण/निर्भरताएँ ...)
├── vakya.lock.json       # lockfile with post-install SHA256 hashes
├── वाक्_ग्रंथालय/         # installed packages
│   └── http-client/
│       ├── vakya.json
│       └── http-client.vak
└── src/main.vak
```

## Registry and integrity

- Default registry:
  `https://raw.githubusercontent.com/Sansmatic-z/vak-packages/main/`
- Override with the `VPM_REGISTRY` environment variable.
  **HTTPS is enforced in practice**: a non-HTTPS registry prints a warning
  unless it is a local test endpoint (`localhost`, `127.0.0.1`).
- All registry requests carry a 30-second timeout.
- Version syntax `pkg@1.0.0`, `pkg@^1.0.0`, `pkg@~1.0.0`, `pkg@*` is accepted;
  for remote packages the latest published version is resolved (constraint
  resolution is on the roadmap — see `project-memory/ROADMAP.md`).
- The lockfile records SHA256 hashes of installed files. Downloaded
  archives are verified against checksums published by the registry
  (package-level `sha256` path→digest maps and the single-file `हैश`
  digest); a mismatch aborts the install and removes the partial
  download atomically. **Registry status**: the default registry
  (`Sansmatic-z/vak-packages`) is not live yet — `search`/`install`
  against it report `HTTP 404` and point at `VPM_REGISTRY` instead of
  pretending the registry is empty.

## Security model (current state)

1. Package names are validated before they touch any filesystem path or URL
   (`/`, `\`, `:`, `..` rejected) — including the `info` and metadata cache
   paths.
2. Archives: symlink/hardlink/device members rejected, max 512 members /
   64 MB total / 16 MB per file, every member path normalized and contained
   inside the package directory.
3. No post-install scripts are executed by VakPack itself.
4. **Important:** the VM exposes `पायथन_चलाओ` / `पायथन_मूल्यांकन` /
   `पायथन_आयात` to every running program, and declared
   `पायथन_निर्भरताएँ` are pip-installed automatically. Installing a package
   therefore means trusting it with full host access. There is no sandbox.

## Environment variables

| Variable         | Description             | Default                        |
|------------------|-------------------------|--------------------------------|
| `VPM_REGISTRY`   | Registry URL override   | Sansmatic-z/vak-packages raw   |
| `VPM_PACKAGE_DIR`| Package directory name  | `वाक्_ग्रंथालय`                 |

## Programmatic API

```python
from vpm import VakPackageManager

vpm = VakPackageManager(cwd="/path/to/project")
vpm.init()
vpm.install("http-client@2.1.0")
for pkg in vpm.list_installed():
    print(pkg["नाम"], pkg["संस्करण"])
vpm.remove("http-client")
vpm.write_lockfile()
```
