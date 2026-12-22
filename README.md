# pipeline-check

A small Rust program that measures a software project against its limits and writes `report.json`. It exits 1 when
a check is `falha` (failure), so a CI job built on it fails by itself; a warning (`aviso`) never fails.
It measures; it never judges. Judging (priorities, proposals) is done by a separate Claude skill that reads the report.

Requirement traceability (`--traceability`, optional `[traceability]` section): every row of `docs/REQUIREMENTS.md` needs a test tagged `REQ <ID>`; writes `docs/TRACEABILITY.md`. An ID is two capital letters, a dash and a number (`AN-29`). A tag is `REQ` and the IDs, as the first word of a comment (also after code) or of a docstring or test name: `// REQ AB-1, AB-2`, `#[test] // REQ AB-1: what`, `"""REQ AB-1: ..."""`. Anything that looks like a requirement row or a tag but cannot be read fails with file and line (PC-17, PC-18).

Shell scripts (`[shellcheck]`, optional): every tracked `*.sh` passes `shellcheck` when it is installed.

Checks: the project's own gate runs once; an architecture rule read from the source (no `android.*`/`androidx.*`
import in the pure module); fitness functions with a limit each (warning from 80 %, failure at 100 %); DORA figures
from git, a releases repository and the decision log; and, in local mode only, whether the last CI run is green and
branch protection requires the CI job (read-only, through `gh`). A check that could not run is `pulado`, never `ok`.
A repository that cannot have the protection documents why with `protection_exception = "reason"` in `[github]`: a missing protection is then `aviso` with that reason, never `ok` (PC-16).

Code rules (`[code_rules]`, optional; `dirs`, `extra_files` read as shell; also under `--measure-only`):

- `valor-padrao-silencioso` (PC-20): a failed operation silently replaced by a value fails unless the line carries `default-ok: <reason>`. Searched: Rust `unwrap_or_default(`, `unwrap_or(`, `.ok()`; Kotlin `getOrNull(`, `getOrDefault(`, empty `catch`; Python `except: pass` (also over two lines); Elixir `rescue _`; Elm `Maybe.withDefault`, `Result.withDefault`; JavaScript/TypeScript empty `catch`; shell `|| true`, `2>/dev/null`.
- `assert-desligavel` (PC-21): an assert the shipped program drops (Rust `debug_assert`, Kotlin `assert(`, Python `assert`, JavaScript `console.assert(`) fails unless the line carries `assert-ok: <reason>`, the reason being a measurement. The program sees only that a reason is there; whether it is a measurement is for review.

In a two-line form the mark may stand on any of its lines. Comment lines and, in Rust, everything from an inline test module on are not searched. Not searched on purpose, so left to review: Kotlin `?:`, JavaScript `??`, `||` and `.catch(() => {})`, Python `or` and `.get(k, default)`, catch-all branches. It is a text search: a form inside a string or a trailing comment is found too.

A fitness function with `warn_only = true` warns at or above its limit and never fails (PC-22).

## Use it in a project

1. Copy `consumer/pipeline-check.sh` to `tools/pipeline-check.sh` and pin a version: `echo v0.9.0 > pipeline-check.version`.
2. Write `pipeline-check.toml` (see `docs/pipeline-check.example.toml`).
3. In CI: set up Rust (`dtolnay/rust-toolchain`) and run `tools/pipeline-check.sh --mode ci`.
4. Optional local stand-in for branch protection: copy `consumer/pre-push` to `tools/hooks/pre-push`, set
   `[pre_push] guard = ["path/prefix/"]` in `pipeline-check.toml` (empty: every push of main is checked) and run
   `git config core.hooksPath tools/hooks`. The logic lives in the program (`--pre-push`), so an upgrade fixes every project.

The script clones this repository at the pinned tag and builds it once per version. To upgrade, change the tag in
`pipeline-check.version` after reading the release notes in `DESIGN.md`.

## Develop it

`tools/quality_gate.sh` (tests, traceability, mutation check). `PIPELINE_CHECK_DIR=$PWD` makes a consumer project use
this working copy instead of its pinned tag. Requirements are in `docs/REQUIREMENTS.md`; tests carry `REQ <ID>` tags.
