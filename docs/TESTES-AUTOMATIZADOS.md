# Automated bug-finding tests: pipeline-check

Last reviewed: efe7d72 2026-12-14 (v0.8.0 plus two unreleased commits; earlier: v0.2.0 2026-10-24, history before the move: QuizApp commit 64020bd)
Created by the skill `gerar-teste-automatizado` (create mode), updated 2026-12-14 (update mode). Update mode starts from the commit above.

## Analysis summary
Rust crate, `std` plus `serde`, `toml`, `clap`. Pure logic (classification, parsing, report) is separated from effects (running the gate, `git`, `gh`), and `gh` sits behind a trait, so most behaviour is testable without a network. Risks, by cost of error: a wrong `ok` that lets a violation merge (PC-3, PC-4), a wrong `falha` that blocks good work (PC-11), a hang in CI (PC-10), silent config errors (PC-8). Strategy: unit tests for the pure pieces, end-to-end tests on fixture projects with the real binary, and defect-oriented tests whose expected values come from `docs/REQUIREMENTS.md` (PC-1..PC-11). Observed: everything below was executed. Inferred: the list of risks. Hypothesis: none needed.

## Test matrix (excerpt; full mapping in docs/TRACEABILITY.md)
| Requirement | Scenario | Expected | Priority | File |
|---|---|---|---|---|
| PC-2 | value 79/80/85/99/100/250 of 100 | ok/aviso/aviso/aviso/falha/falha | high | src/report.rs |
| PC-3 | `import android.*` in `core/` | falha with file:line | high | tests/end_to_end.rs |
| PC-3 | Android only in a build-file comment | ok | medium | tests/bugs.rs |
| PC-4 | gate skipped, required or not | falha / pulado | high | tests/end_to_end.rs |
| PC-7 | gh missing, 403, 404, wrong job | pulado / pulado / falha / falha | high | src/github.rs |
| PC-16 | exception set: 404, wrong job / real protection / 403, gh missing; empty reason | aviso with reason / ok / pulado / config error | high | src/github.rs, src/config.rs |
| PC-8 | missing file, typo key (also top level), non-positive limit | exit 2 / error | high | src/config.rs, tests/bugs.rs |
| PC-9 | `import static android...`, `android.util.Log.d()` without import | falha | high | tests/bugs.rs |
| PC-9 | android in comments, block comments, longer names | ok | medium | tests/bugs.rs |
| PC-10 | symlink pointing back up; symlink to a file | terminates; not listed | high | tests/bugs.rs |
| PC-11 | cancelled latest run (before success / before failure / alone) | ok / falha / aviso | high | tests/bugs.rs |
| PC-1 | measure-only runs no gate, no GitHub, no DORA | only `arquitetura` | medium | tests/bugs.rs |
| PC-6 | releases at -20/-14/-6/-4/-3/-2/-1 days, windows of 14/7/3/1 days (boundary day included) | 3.0 / 5.0 / 3.0 / 1.0 per week (divisor never below 1 week) | high | tests/dora.rs |
| PC-6 | promotions with 10 h, 6 h and an unknown sha; beta only | median 8 h (3 d window: 6 h; none: None); betas never feed it | high | tests/dora.rs |
| PC-6 | decision log with a non-maintenance type, a row one day before the window, the window's first day | 25 % / 50 % (14 d), 1/3 and 2/3 (7 d); no rows: None | high | tests/dora.rs |
| PC-6 | date cells 10 characters, 11 characters, `2027-1-14`, `2027/01/14`, header | only the 10-character ISO date is a row | medium | tests/dora.rs |
| PC-6 | no feed, missing feed, missing log; `~/` feed path | None, never a failure; `~/` read from `$HOME` | medium | tests/dora.rs, tests/dora_home.rs |
| PC-14, PC-17, PC-18 | malformed ids, tags after code, docstrings, duplicates, missing folder | named with file and line | high | tests/traceability.rs (written with v0.3.1 to v0.7.0) |
| PC-13, PC-15, PC-19 | real git repositories for the hook; shellcheck present, absent, failing; gate without `GIT_DIR` | blocked or passed as written | high | tests/prepush.rs, tests/shellcheck.rs, src/report.rs |

## Files
`src/*.rs` unit tests (22); `tests/end_to_end.rs` (12, fixture projects and the real binary); `tests/bugs.rs` (13, defect-finding); `tests/prepush.rs` (7, real git repositories); `tests/shellcheck.rs` (5); `tests/traceability.rs` (13); `tests/dora.rs` (7) and `tests/dora_home.rs` (1, alone in its binary because it changes `$HOME`), both against real throwaway git repositories; `mutants.py` (66 hand-made mutants).

## How to run
```
cargo test
python3 -I mutants.py     # demands that every planted fault makes the tests fail
```
`tools/quality_gate.sh` runs both.

## Results (observed, 2026-12-14)
80 tests run (`cargo test`), 80 passed, 0 failed, 0 ignored; the hand-made mutation check killed 66 of 66 (gate observed passing on 2026-12-14, 183 s on a loaded machine). The 8 new tests in `tests/dora.rs` and `tests/dora_home.rs` passed on the first run: no defect in `dora.rs` was found, the gap was missing proof (see Mutation).

## Results of the first review (observed, 2026-10-24)
50 tests run, 50 passed, 0 failed, 0 ignored. Before the fixes the new `tests/bugs.rs` had 6 failures out of 8 (the other 2 passed and documented already-correct behaviour). Mutation: 25 mutants killed, 0 survived, 1 equivalent mutant removed on purpose (a deleted ref has no files, so it is never guarded), 1 invalid (does not compile, dropped). Two real gaps were found by survivors (build-file comment, top-level unknown key, measure-only) and closed with tests. Repeated runs are stable.

## Coverage
Measured 2026-10-24 with `cargo-llvm-cov` 0.9.1 (user-space install): 88.6 % of lines, 83.2 % of functions, 86.0 % of regions; lowest are `dora.rs` (66.7 % of lines) and `main.rs` (67.7 %, the argument handling). Branch coverage is not available on this toolchain.

## Mutation, update of 2026-12-14 (cargo-mutants, `src/dora.rs` only)
`cargo mutants --file src/dora.rs`: 64 mutants. Before the new tests 17 of them survived (debt issue #3). Now: 61 caught and 1 missed in the first run (`&&` to `||` in the date check of `decision_rows`: observed), a test for it was added and a second run of the 11 `decision_rows` mutants caught all 11; 2 unviable. So `dora.rs` has 0 survivors. The other files were NOT re-run with cargo-mutants this time (the 2026-10-24 numbers below still stand for them, and `config.rs` 13, `arch.rs` 7, `github.rs` 5, `main.rs` 4, `fsutil.rs` 3, `fitness.rs` 1 survivors remain open under issue #3).

## Mutation (cargo-mutants 26.0.0, 2026-10-24)
340 mutants: 261 caught, 52 missed, 26 unviable, 1 timeout (83 % of viable mutants caught). Missed by file: `dora.rs` 17, `config.rs` 13, `arch.rs` 7, `github.rs` 5, `main.rs` 4, `fsutil.rs` 3, `traceability.rs` 2 (closed since), `fitness.rs` 1. The DORA arithmetic is the weakest part (PC-6 says it never fails the run, so a wrong number is silent): debt issue #3. `cargo mutants` needs `~/.cargo/bin` on PATH and takes about two minutes with `-j 4`.

## Defects found (all fixed in 64020bd)
1. `import static android...` (Java) was not detected. Impact: an Android dependency slips into `:core` unnoticed. Reproduce: `tests/bugs.rs::a_java_static_import_of_android_is_a_violation`.
2. A fully qualified use without import (`android.util.Log.d`) was not detected. Same impact.
3. `walk` followed symbolic links: a link pointing up looped forever and a link to a file was listed as a file. Impact: a hung CI job.
4. A cancelled latest CI run made "CI green" report `falha`. Impact: false red; the success rate counted cancelled runs as failures.
5. (Found by mutation) the build-file check, the top-level typo rejection and `--measure-only` had no test that would notice them broken.

5. (v0.1.0 hook, fixed by moving the logic into the program, PC-13) The first push of main was never checked because the changed-file list was computed against a single commit. Found by testing the hook in a throwaway repository; now covered by `tests/prepush.rs` (7 tests, real git repositories) and 5 more mutants.

## Limitations and residual risks
Update 2026-12-14: no defect in the program was found by the new tests; `report.json` of this repository holds only three checks until `[github]`, `[dora]` and a gate-time limit are configured (a configuration gap, not a test gap). The gate writes `/tmp/pipeline-check-mutants.txt` at a fixed path (two gates at once overwrite it; hypothesis, not observed to cause a failure).
String literals containing `android.` in `core/` would be flagged (accepted, rare in a pure module). `gh` real output formats are only tested with fakes; the real command was run once (403 on a private free-plan repo). Time zones: dates are UTC. No concurrency or performance tests (a single short process).

## Recommendations
1. Install `cargo-llvm-cov` and `cargo-mutants` to replace the hand-made mutants and get branch coverage.
2. Add a contract test that runs the real `gh` against a public repository, in local mode only.
3. Decide whether a string literal naming an Android package in `core/` should be allowed.
