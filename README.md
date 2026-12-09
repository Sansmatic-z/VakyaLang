![3XZXa](https://github.com/user-attachments/assets/180ff2ab-d2c0-4f84-bf64-068c80e1fc77)
# VakyaLang and Sansmatic

[![Python Reference Runtime](https://github.com/Sansmatic-z/VakyaLang/actions/workflows/python-reference-runtime.yml/badge.svg)](https://github.com/Sansmatic-z/VakyaLang/actions/workflows/python-reference-runtime.yml)
[![Sansmatic Production](https://github.com/Sansmatic-z/VakyaLang/actions/workflows/sansmatic-production.yml/badge.svg)](https://github.com/Sansmatic-z/VakyaLang/actions/workflows/sansmatic-production.yml)
[![Deploy GitHub Pages](https://github.com/Sansmatic-z/VakyaLang/actions/workflows/pages.yml/badge.svg)](https://github.com/Sansmatic-z/VakyaLang/actions/workflows/pages.yml)
[![License: AGPL v3](https://img.shields.io/badge/License-AGPL_v3-blue.svg)](LICENSE_AGPL)
[![Docs License: Apache 2.0](https://img.shields.io/badge/Docs_License-Apache_2.0-green.svg)](LICENSE_APACHE)

> **Canonical Repository:** [`Sansmatic-z/VakyaLang`](https://github.com/Sansmatic-z/VakyaLang),
> created, authored, and maintained by **Raj Mitra (Tamal Mitra / Visionary RM)**
> (with upgraded runtime, self-hosting bootstrap, and native VM parity merged
> from `math-logic-test/VakyaLang`). Engineering continuity, chronological
> agent memory, and the bootstrap roadmap live in [`project-memory/`](project-memory/).

VakyaLang is a Sanskrit/Devanagari programming language with a real parser,
compiler, bytecode VM, stdlib, repair engine, Codex translation system, TUI,
and proof subsystem. Sansmatic is the proof engine that powers theorem-style
reasoning, proof obligations, trace/tree inspection, and proof certificates.

## What Is Stable

- lexer, parser, compiler, and Python VM runtime
- main CLI surfaces: `vak.py` and `runtime/run.py`
- core stdlib and curated compatibility manifest
- Sansmatic core proof engine
- conservative mainline `वाक्य-रूपान्तर`
- main Codex pages and `.vak` Codex page support
- TUI core workspaces
- measurement/profiling tooling for parser/compiler/VM/import stages
- Windows/Unicode path handling covered by tests

## What Is Experimental

- runtime JIT for a validated opcode subset with explicit fallback
- Rust VM subset parity
- branch-only Codex pages in `universal_codex_lab`
- adaptive/aggressive repair branches
- bootstrap/self-hosting compiler work

These surfaces are real and tested where available, but they should not be
described as production-ready. The runtime JIT currently targets a safe
computational subset and rejects unsupported bytecode instead of pretending to
compile it.

## Native Binary (no Python needed)

Since 2.18 the compiler is self-hosting: `compiler/compiler.vak` compiles
itself to byte-identical artifacts, and the native VM ships with the whole
60-module stdlib embedded.

```bash
# build the native VM (Rust, no Python needed at runtime)
cd native/vakvm-rs && cargo build --release

# compile once (this step needs Python; after it, nothing does)
python3 vak.py --compile examples/unified_test.vak

# run anywhere — no Python, no source, no stdlib on disk
./native/vakvm-rs/target/release/vak run examples/unified_test.vakc
```

Acceptance (machine-checked): `bash scripts/native_acceptance.sh` runs the
compiled program with Python stripped from PATH and the stdlib sidecars
removed from disk, and asserts the output matches the Python VM byte for
byte. Compiler fixed point: `python3 compiler/bootstrap_compiler.py`
(Stage 6 verifies Gen1 == Gen2 == Gen3 on the native VM).

## Quick Start

```bash
python -m venv .venv
.venv\Scripts\activate
python -m pip install --upgrade pip
python vak.py examples/unified_test.vak
python vpm.py list
```

Optional Rust VM build:

```bash
cd native/vakvm-rs
cargo build
```

## Test

```bash
python -m unittest discover -s tests -p "test_*.py"
python runtime/run_tests.py
python vak_test_tree.py
```

## Documentation

- [Runtime status](docs/runtime_status.md)
- [Performance profiling](docs/performance_profiling.md)
- [Self-hosting roadmap](docs/self_hosting_roadmap.md)
- [Sansmatic API](docs/sansmatic_api.md)
- [Universal Codex](docs/universal_codex.md)
- [LSP tooling](docs/lsp_tooling.md)
- [Stdlib compatibility](docs/stdlib_compatibility.md)
- [Standard library docs](STD_LIB_DOCUMENTATION.md)
- [Feature overview](FEATURES.md)

## VakPack

### वाक्-पैकेज (VakPack) - VakyaLang Package Manager

> **"Packages Flow Like Speech"** 🔥

VakPack (वाक्-पैकेज) is the official package manager for VakyaLang, designed to manage dependencies, install packages, and integrate seamlessly with the VakyaLang VM.

---

## 📦 Quick Start

```bash
# Initialize a new project
python vpm.py init

# Install a package
python vpm.py install http-client

# Install a specific version
python vpm.py install http-client@2.1.0

# List installed packages
python vpm.py list

# Remove a package
python vpm.py remove http-client

# Search for packages
python vpm.py search json

# Get package information
python vpm.py info http-client
```

---

## 🗂️ Project Structure

```
my-project/
├── vakya.json           # Project manifest (like package.json)
├── वाक्_ग्रंथालय/        # Package directory (like node_modules)
│   ├── http-client/
│   │   ├── vakya.json
│   │   └── http-client.vak
│   └── json-utils/
├── src/
│   └── main.vak
└── README.md
```

---

## 📋 Commands Reference

### `vpm init` - Initialize Project

Creates a new `vakya.json` manifest file with Sanskrit naming:

```json
{
  "नाम": "project-name",
  "संस्करण": "1.0.0",
  "विवरण": "",
  "निर्भरताएँ": {},
  "विकास-निर्भरताएँ": {}
}
```

**Fields:**
| Field (Sanskrit) | English | Description |
|-----------------|---------|-------------|
| नाम | Name | Project name |
| संस्करण | Version | Project version (semver) |
| विवरण | Description | Project description |
| निर्भरताएँ | Dependencies | Runtime dependencies |
| विकास-निर्भरताएँ | Dev Dependencies | Development dependencies |

---

### `vpm install <package>` - Install Package

Downloads and installs a package from the registry.

**Syntax:**
```bash
python vpm.py install <package-name>[@version]
```

**Examples:**
```bash
# Latest version
python vpm.py install http-client

# Specific version
python vpm.py install http-client@2.1.0

# Don't save to vakya.json
python vpm.py install http-client --no-save
```

**Features:**
- ✅ Automatic dependency resolution
- ✅ Version upgrade detection
- ✅ Offline mode (cached packages)
- ✅ Recursive dependency installation

---

### `vpm remove <package>` - Remove Package

Removes an installed package and updates `vakya.json`.

```bash
python vpm.py remove http-client
```

---

### `vpm list` - List Installed Packages

Shows all packages in `वाक्_ग्रंथालय/`:

```bash
python vpm.py list
```

**Output:**
```
📦 Installed packages in वाक्_ग्रंथालय/:
  http-client@2.1.0
  json-utils@1.0.5
  लॉगर@3.0.0
```

---

### `vpm search <query>` - Search Packages

Searches the remote registry for packages.

```bash
python vpm.py search json
```

**Output:**
```
🔍 Search results for 'json':
  json-utils - JSON parsing and serialization utilities
  json-schema - JSON schema validation
```

---

### `vpm info <package>` - Package Information

Shows detailed information about a package.

```bash
python vpm.py info http-client
```

**Output:**
```
📦 http-client@2.1.0
   HTTP client for VakyaLang with async support
   Status: installed
   Dependencies: {'socket-utils': '^1.0.0'}
```

---

## 🔧 VM Integration

The VakyaLang VM automatically resolves imports from `वाक्_ग्रंथालय/`:

```vak
# In your main.vak file
आयात http-client
आयात json-utils

# The VM checks these paths in order:
# 1. Local directory (./<module>.vak)
# 2. Standard library (runtime/stdlib/<module>.vak)
# 3. Global package directory (<vak-root>/वाक्_ग्रंथालय/<module>.vak)
# 4. Project package directory (./वाक्_ग्रंथालय/<module>.vak)
```

---

## 🌐 Package Registry

### Default Registry
```
https://raw.githubusercontent.com/Sansmatic-z/vak-packages/main/
```

### Package Structure
```
packages/
└── http-client/
    ├── vakya.json      # Package metadata
    └── http-client.vak # Main package file
```

### Package Metadata (vakya.json)
```json
{
  "नाम": "http-client",
  "संस्करण": "2.1.0",
  "विवरण": "HTTP client for VakyaLang",
  "लेखक": "Developer Name",
  "लाइसेंस": "MIT",
  "फाइलें": ["http-client.vak"],
  "निर्भरताएँ": {
    "socket-utils": "^1.0.0"
  }
}
```

---

## 🚀 Advanced Usage

### Offline Mode

VakPack caches packages locally. If the registry is unavailable, it uses cached metadata.

```bash
# First install (downloads from registry)
python vpm.py install http-client

# Subsequent installs work offline if cached
python vpm.py install http-client  # Uses cache

# Inspect or clear cache
python vpm.py cache info
python vpm.py cache clear
```

### Version Syntax

| Syntax | Meaning |
|--------|---------|
| `pkg@1.0.0` | Exact version 1.0.0 |
| `pkg@^1.0.0` | Compatible with 1.0.0 (>=1.0.0, <2.0.0) |
| `pkg@~1.0.0` | Approximately 1.0.0 (>=1.0.0, <1.1.0) |
| `pkg@*` | Any version (latest) |

---

## 🛠️ API Usage

Use the `VakPackageManager` class programmatically:

```python
from vpm import VakPackageManager

vpm = VakPackageManager(cwd="/path/to/project")

# Initialize
vpm.init()

# Install
vpm.install("http-client@2.1.0")

# List
packages = vpm.list_installed()
for pkg in packages:
    print(f"{pkg['नाम']}@{pkg['संस्करण']}")

# Remove
vpm.remove("http-client")

# Update declared dependencies
vpm.update()

# Write reproducible lock data
vpm.write_lockfile()

# Search
results = vpm.search("json")

# Info
info = vpm.info("http-client")
```

---

## 📝 Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `VPM_REGISTRY` | Override registry URL | `https://raw.githubusercontent.com/Sansmatic-z/vak-packages/main/` |
| `VPM_PACKAGE_DIR` | Override package directory name | `वाक्_ग्रंथालय` |

---

## 🔐 Security Considerations

1. **Package Verification**: Packages are downloaded over HTTPS. When the
   registry publishes SHA256 digests, VakPack verifies every file after
   download and aborts installation on mismatch; packages packed with this
   toolchain embed per-file digests. If a registry does not publish digests,
   VakPack prints a warning that integrity could not be verified.
2. **No Post-Install Scripts**: VakPack itself does not execute arbitrary
   code on install, and downloaded archives are validated (size limits, no
   links/devices, no path traversal). Package *code* still runs with the
   full capabilities of your user account — treat third-party packages like
   any other code you execute.
3. **Python Bridge Gating**: `पायथन_चलाओ` (exec) and `पायथन_मूल्यांकन`
   (eval) run arbitrary Python and are disabled unless you set
   `VAK_ALLOW_PYTHON_EXEC=1`. `पायथन_आयात` remains available because the
   standard library depends on it — audit any package that imports Python
   modules before trusting it.
4. **Not a Security Sandbox**: The VakyaLang VM is a language runtime, not a
   security sandbox. Installing and importing a package means running code
   on your machine; review it first.

---

## 🐛 Troubleshooting

### "No vakya.json found"
Run `python vpm.py init` to create a manifest.

### "Package not found"
- Check package name spelling
- Verify registry connectivity
- Try `vpm search <name>` to confirm package exists

### "Registry unavailable"
- Check internet connection
- Use cached packages (offline mode)
- Set `VPM_REGISTRY` to a mirror

---

## 📚 Related Documentation

- [VakyaLang Language Reference](docs/language-reference.md)
- [VM Architecture & Rust runtime](native/vakvm-rs/README.md)
- [Creating VakyaLang Packages](docs/packages.md)
- [Bytecode ABI v1](docs/BYTECODE_ABI_V1.md)
- [Version Control & Release Guide](docs/VERSIONING.md)
- [GitHub Workflows & Pages Setup](docs/WORKFLOW_SETUP.md)
- [Contributing Guidelines](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security Policy](SECURITY.md)
- [Support & Help](SUPPORT.md)
- [Project Memory & Continuity](project-memory/README.md)

---

## 🎯 Roadmap

- [ ] Semantic versioning resolution
- [ ] Package publishing (`vpm publish`)
- [ ] Local package linking (`vpm link`)
- [ ] Package integrity verification (SHA256)
- [ ] Multiple registry support
- [x] Package lock file (`vakya.lock.json`)

---

*Visionary RM (Raj Mitra)* ⚡  
*"VakPack - Packages Flow Like Speech"* 🔥  
*March 17, 2026*
