# Saien

A cross-platform CLI for generating files and directories from customizable local templates.

For developers and teams who repeatedly create the same project structure: define it once, supply values, preview the result, and generate new files. Templates can live alongside your project or be shared as folders.

**Status:** beta (`0.1.0-beta.1`). See [Releases](https://github.com/Orangex-position0/saien/releases) for published builds, or install from source with Cargo. [CI](https://github.com/Orangex-position0/saien/actions/workflows/ci.yml) checks Windows, macOS, and Linux.

## Install a binary

For a published version, download the archive for your system and `sha256.sum` from the same GitHub release:

| System | Archive |
| --- | --- |
| Windows x86_64 | `saien-x86_64-pc-windows-msvc.zip` |
| Linux x86_64 (GNU/glibc) | `saien-x86_64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon | `saien-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `saien-x86_64-apple-darwin.tar.gz` |

Compare the archive's SHA-256 with its matching line in `sha256.sum`. For example, use `shasum -a 256 <archive>` on macOS, `sha256sum <archive>` on Linux, or `Get-FileHash <archive> -Algorithm SHA256` in PowerShell; replace `<archive>` with the downloaded filename.

On macOS Apple Silicon:

```sh
tar -xzf saien-aarch64-apple-darwin.tar.gz
./saien-aarch64-apple-darwin/saien --version
```

Use the matching archive and extracted directory name on Intel macOS or Linux. Unix archives contain one top-level directory. On Windows, the ZIP has files at its root:

```powershell
Expand-Archive .\saien-x86_64-pc-windows-msvc.zip -DestinationPath .\saien
.\saien\saien.exe --version
```

Move `saien` (or `saien.exe`) to a directory on your `PATH` to use the commands below. Keep the extracted folder if you want its bundled templates and documentation; example paths are relative to that folder. Prebuilt binaries do not require Rust, Cargo, or Python.

The beta binaries are unsigned, and the macOS binaries are not notarized. The Linux archive requires glibc; Alpine/musl is outside this release. Checksums detect changed downloads but do not replace verifying the download source.

## Install from source

Requires Git and the stable Rust toolchain, including Cargo. On Windows, Rust also needs the build tools for your chosen toolchain.

```sh
git clone https://github.com/Orangex-position0/saien.git
cd saien
cargo install --path . --locked
saien --version
```

Ensure Cargo's binary directory is on your `PATH`: usually `~/.cargo/bin` on macOS/Linux or `%USERPROFILE%\.cargo\bin` on Windows.

## Quickstart

From the repository root, create this local template using your editor:

```text
templates/
└── greeting/
    ├── template.toml
    └── files/
        └── {{name}}.txt.tmpl
```

`templates/greeting/template.toml`:

```toml
schema_version = 1
name = "greeting"
description = "Generate a greeting file"

[variables.name]
description = "Name used in the file and its contents"
default = "world"
```

`templates/greeting/files/{{name}}.txt.tmpl`:

```text
Hello, {{name}}!
```

Preview, then generate:

```sh
saien generate ./templates/greeting --output ./generated --set name=team --dry-run
saien generate ./templates/greeting --output ./generated --set name=team --on-error keep
```

The preview creates nothing. The second command creates `generated/team.txt` containing:

```text
Hello, team!
```

Omit `--set name=team` to use the default `world`. Running the same generation again reports a conflict and leaves the existing file intact.

## Template format

- `template.toml` declares `schema_version = 1`, the template name, and variables with descriptions and optional string defaults. Variables without defaults are required.
- `files/` holds the output structure. Directory and file names support `{{variable_name}}` substitution.
- Files ending in `.tmpl` are UTF-8 text templates. Their contents are rendered, and the final `.tmpl` suffix is removed.
- Other files are copied byte for byte; their names can still contain variables. Text templates preserve their original LF or CRLF line endings.
- Replacement happens once. In text, `\{{ message }}` produces a literal `{{ message }}`, which is useful for Vue templates.

There are no conditions, loops, expressions, naming-style conversions, or language-specific escaping. Values are inserted as supplied. Script files are ordinary output resources and are never executed.

Share the complete template directory, including `template.toml` and `files/`. Templates stay local; no template service or account is required. Git does not track empty directories, so check that sharing preserves any empty directories you need.

## Commands and failure handling

```text
saien generate <template-dir> --output <target-dir> [--set key=value]... [--dry-run] [--on-error ask|keep|clean]
```

Paths are relative to the current working directory. Repeat `--set` for multiple variables; duplicate or undeclared variables are errors. Use `saien generate --help` for command help.

Existing real directories can be reused. Existing files, file/directory conflicts, and ASCII case aliases stop generation before any writes. There is no overwrite, skip, or automatic rename option. Templates and output directories must not overlap; symbolic links are rejected.

Each invocation builds a fresh plan. A preview does not reserve paths; execution rechecks targets and creates files exclusively.

After a write-phase failure:

| Policy | Behavior |
| --- | --- |
| `ask` (default) | Ask whether to keep or clean when stdin and stderr are interactive; otherwise keep and exit without waiting. |
| `keep` | Keep what this invocation created and report the failure. |
| `clean` | Attempt to remove this invocation's created content after checking identity and contents. |

During a prompt, use `k`/`keep`, `c`/`clean`, or `q`/`cancel`. Cancellation, closed input, or an input error preserves content. Cleanup retains modified, replaced, or unverifiable entries and removes directories only when empty. It is best effort, with no crash recovery.

Successful output and previews go to stdout. Errors, prompts, and cleanup reports go to stderr.

| Exit code | Meaning |
| --- | --- |
| `0` | Preview or generation succeeded. |
| `1` | File operation or execution failed, even if cleanup succeeded. |
| `2` | Argument, template, or pre-write validation failed. |

## Ta examples

The repository includes [Ta module](examples/templates/ta-module) and [Ta feature](examples/templates/ta-feature) templates. Preview a module without creating a template yourself:

```sh
saien generate ./examples/templates/ta-module --output ./sandbox/src/project --set module_name=order --set module_title=Orders --dry-run
```

These examples generate HTML, JavaScript, Vue, and route files for an existing Ta project. Adding a feature preserves the module's prior files. Route aggregation, build-entry registration, and menu setup require manual integration; the output is not a standalone frontend application.

See the [template reference (Chinese)](docs/template-reference.md) for complete commands, variables, and integration steps.

## Development and contributions

For a bug report, [open an issue](https://github.com/Orangex-position0/saien/issues) with the command, expected behavior, OS, and a small template that reproduces it. Discuss larger changes before opening a pull request. Keep credentials and private project data out of reports.

From the repository root:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
```

CI uses `cargo nextest run --locked` to run the behavior tests and also checks a locked release build and dependency audit.

Candidate packaging is described in the [release guide](docs/releasing.md).

Further documentation: [changelog](CHANGELOG.md), [product specification (Chinese)](docs/spec.md), and [architecture (Chinese)](docs/architecture.md).

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
