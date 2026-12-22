//! PC-20 and PC-21: silent substitute values and asserts the shipped program drops.
mod common;
use common::Scratch;
use pipeline_check::config::Config;
use pipeline_check::github::Gh;
use pipeline_check::report::{Check, Mode, Status};
use pipeline_check::{run, Options};

struct NoGh;
impl Gh for NoGh {
    fn run(&self, _: &[&str]) -> Result<String, String> {
        Err("gh unavailable".into())
    }
}

/// Runs the program with `[code_rules]` over `files` and returns (silent defaults, asserts).
fn checks(rules: &str, files: &[(&str, &str)]) -> (Check, Check) {
    let root = Scratch::new("pc-rules");
    for (p, t) in files {
        std::fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
        std::fs::write(root.join(p), t).unwrap();
    }
    let toml = format!("projeto = \"x\"\n[gate]\ncommand = \"true\"\n[architecture]\npure_dirs = []\n[code_rules]\n{rules}\n");
    std::fs::write(root.join("pipeline-check.toml"), toml).unwrap();
    let cfg = Config::load(&root.join("pipeline-check.toml")).unwrap();
    let r = run(&root, &cfg, &Options { mode: Mode::Ci, skip_gate: true, measure_only: true, no_github: true, now: 0 }, &NoGh);
    let get = |id: &str| r.checks.iter().find(|c| c.id == id).unwrap().clone();
    (get("valor-padrao-silencioso"), get("assert-desligavel"))
}

/// How many lines of `text`, saved as `name`, each check reports.
fn count(name: &str, text: &str) -> (f64, f64) {
    let path = format!("src/{name}");
    let (d, a) = checks("dirs = [\"src\"]", &[(&path, text)]);
    (d.valor.unwrap(), a.valor.unwrap())
}

fn defaults(name: &str, lines: &[&str]) {
    for l in lines {
        assert_eq!(count(name, &format!("{l}\n")).0, 1.0, "{name}: {l:?} not found");
    }
}

fn clean(name: &str, lines: &[&str]) {
    for l in lines {
        assert_eq!(count(name, &format!("{l}\n")), (0.0, 0.0), "{name}: {l:?} reported");
    }
}

// REQ PC-20
#[test]
fn every_listed_form_is_found_in_its_language() {
    defaults("a.rs", &["let a = x.unwrap_or_default();", "let a = x.unwrap_or(0);", "let a = x.parse().ok();"]);
    defaults("a.kt", &["val a = x.getOrNull()", "val a = x.getOrDefault(0)", "try { f() } catch (e: Exception) {}", "try { f() } catch (_: IOException) { /* later */ }", "} catch (e: Exception) {\n}"]);
    defaults("a.kts", &["val a = x.getOrNull()"]);
    defaults("a.py", &["except: pass", "except Exception: pass", "    except (A, B) as e: pass  # later", "except OSError:\n    pass", "except:\n\n    # why\n    pass"]);
    defaults("a.ex", &["rescue _ -> :ok", "    rescue\n      _ -> nil", "try do f() rescue _ in RuntimeError -> 1 end"]);
    defaults("a.exs", &["rescue _ -> :ok"]);
    defaults("a.elm", &["a = Maybe.withDefault 0 x", "b = x |> Result.withDefault []"]);
    for name in ["a.js", "a.mjs", "a.cjs", "a.jsx", "a.ts", "a.tsx"] {
        defaults(name, &["try { f() } catch (e) {}", "try { f() } catch {}", "} catch {\n}", "} catch (e) {\n  // ignore\n\n}"]);
    }
    defaults("a.sh", &["rm x || true", "ls x 2>/dev/null"]);
    defaults("a.bash", &["rm x || true"]);
}

// REQ PC-20
#[test]
fn look_alikes_and_review_only_forms_are_not_findings() {
    clean("a.rs", &["let a = x.unwrap_or_else(|| 0);", "let a = x.okay();", "match x { Ok(_) => 1, _ => 0 }"]);
    clean("a.kt", &["val a = x ?: 0", "} catch (e: Exception) {\n    log(e)\n}", "val catcher = {}"]);
    clean("a.py", &["a = x or 0", "a = d.get(k, 0)", "except OSError:\n    raise", "except OSError as e: passed(e)", "exception: pass"]);
    clean("a.ex", &["rescue _error -> :error", "rescue\n  e in RuntimeError -> e", "_ -> :ok"]);
    clean("a.js", &["function trycatch(e) {}", "a = x ?? 0", "a = x || 0", "} catch (e) {\n  report(e);\n}", "p.catch(report)"]);
    clean("a.sh", &["test -f x || exit 1", "a || truex"]);
    clean("a.txt", &["x.unwrap_or(0) || true"]);
}

// REQ PC-20
#[test]
fn a_comment_line_is_no_finding_but_code_around_a_comment_is() {
    clean("a.rs", &["// x.unwrap_or(0)", "  /// x.ok()", "/*\n x.unwrap_or(0)\n*/", "/* x.unwrap_or(0) */"]);
    clean("a.sh", &["# rm x || true"]);
    clean("a.py", &["# except: pass"]);
    clean("a.ex", &["# rescue _ -> 1"]);
    clean("a.elm", &["-- Maybe.withDefault", "{-\nMaybe.withDefault\n-}"]);
    defaults("a.rs", &["/* why */ let a = x.unwrap_or(0);", "/*\n text\n*/ let a = x.unwrap_or(0);", "let u = \"http://x\"; let a = y.unwrap_or(0);", "*count = x.unwrap_or(0);"]);
}

// REQ PC-20
#[test]
fn a_mark_with_a_reason_excuses_and_a_bare_mark_does_not() {
    clean("a.rs", &["x.unwrap_or(0); // default-ok: the field is optional"]);
    clean("a.py", &["except OSError:  # default-ok: the file is optional\n    pass", "except OSError:\n    pass  # default-ok: the file is optional"]);
    clean("a.js", &["} catch {\n  // default-ok: storage may be blocked\n}"]);
    clean("a.sh", &["rm x || true # default-ok: already gone is fine"]);
    defaults("a.rs", &["x.unwrap_or(0); // default-ok:", "x.unwrap_or(0); // default-ok:   ", "x.unwrap_or(0); /* default-ok: */", "x.unwrap_or(0); // default-ok", "x.unwrap_or(0); // assert-ok: 3 ms"]);
}

// REQ PC-20
#[test]
fn a_rust_search_stops_at_an_inline_test_module_only() {
    clean("a.rs", &["#[cfg(test)]\nmod tests {\n  x.unwrap_or(0);\n  debug_assert!(a);\n}", "#[cfg(test)]\npub mod tests {\n  x.ok();\n}", "#[cfg(test)] mod tests {\n  x.ok();\n}", "#[cfg(test)]\n#[allow(dead_code)]\nmod tests {\n  x.ok();\n}"]);
    defaults("a.rs", &["#[cfg(test)]\nmod tests;\nx.unwrap_or(0);", "#[cfg(test)] mod tests;\nfn f() {\n x.unwrap_or(0);\n}", "#[cfg(test)]\nfn helper() {\n}\nfn f() { x.unwrap_or(0); }"]);
}

// REQ PC-20
#[test]
fn the_note_counts_and_names_the_first_place_and_zero_is_ok() {
    let (d, a) = checks("dirs = [\"src\"]", &[("src/a.rs", "fn f() {}\nx.ok();\nx.ok();\n"), ("src/b.rs", "x.ok();\n")]);
    assert_eq!((d.status, d.valor, d.limite), (Status::Falha, Some(3.0), Some(0.0)));
    assert_eq!(d.nota.as_deref(), Some("3 findings; first: src/a.rs:2"));
    assert_eq!((a.status, a.valor, a.nota), (Status::Ok, Some(0.0), None));
}

// REQ PC-20
#[test]
fn extra_files_are_read_as_shell() {
    let (d, _) = checks("dirs = []\nextra_files = [\"tools/hooks/pre-push\"]", &[("tools/hooks/pre-push", "x || true\n")]);
    assert_eq!(d.nota.as_deref(), Some("1 findings; first: tools/hooks/pre-push:1"));
}

// REQ PC-20, PC-21
#[test]
fn a_missing_or_unreadable_path_fails_both_checks() {
    for (rules, named) in [("dirs = [\"src\", \"gone\"]", "gone"), ("dirs = []\nextra_files = [\"tools/nope\"]", "tools/nope"), ("dirs = [\"bin\"]", "bin/a.rs")] {
        let root_files: &[(&str, &str)] = &[("src/a.rs", "fn f() {}\n")];
        let (d, a) = if named == "bin/a.rs" { unreadable() } else { checks(rules, root_files) };
        for c in [d, a] {
            assert_eq!(c.status, Status::Falha, "{named}");
            assert!(c.nota.as_deref().unwrap().contains(named), "{named}: {:?}", c.nota);
        }
    }
}

/// A source file that is not UTF-8 text cannot be searched.
fn unreadable() -> (Check, Check) {
    let root = Scratch::new("pc-rules-bin");
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(root.join("bin/a.rs"), [0xff, 0xfe, 0x00]).unwrap();
    let cfg = pipeline_check::config::CodeRules { dirs: vec!["bin".into()], extra_files: vec![] };
    let mut c = pipeline_check::code_rules::check(&root, &cfg).into_iter();
    (c.next().unwrap(), c.next().unwrap())
}

// REQ PC-21
#[test]
fn every_dropped_assert_is_found_and_only_its_own_mark_excuses_it() {
    for (name, line) in [
        ("a.rs", "debug_assert!(a);"),
        ("a.rs", "    debug_assert_eq!(a, b);"),
        ("a.kt", "    assert(a) { \"x\" }"),
        ("a.py", "    assert a, 'x'"),
        ("a.js", "console.assert(a);"),
        ("a.ts", "if (x) console.assert(a);"),
    ] {
        assert_eq!(count(name, &format!("{line}\n")), (0.0, 1.0), "{name}: {line:?}");
        assert_eq!(count(name, &format!("{line} // assert-ok: 40 ms per frame\n")).1, 0.0, "{name}: {line:?}");
        assert_eq!(count(name, &format!("{line} // assert-ok:\n")).1, 1.0, "{name}: {line:?}");
        assert_eq!(count(name, &format!("{line} // default-ok: not this check\n")).1, 1.0, "{name}: {line:?}");
    }
    clean("a.kt", &["assertEquals(a, b)", "x.assert(a)", "// assert(a)"]);
    clean("a.py", &["x = 'never assert this'", "self.assertTrue(a)", "asserted = 1"]);
    let (_, a) = checks("dirs = [\"src\"]", &[("src/a.py", "assert x\n")]);
    assert_eq!((a.status, a.nota.as_deref()), (Status::Falha, Some("1 findings; first: src/a.py:1")));
}
