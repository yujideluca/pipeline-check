//! Checks f and g: a failed operation silently replaced by a value (PC-20), and an assert that the shipped
//! program drops (PC-21). Plain text search, one line at a time; a finding is excused only by its own mark
//! with a reason. The searched forms are split with `concat!` so that this file does not match itself.
use crate::config::CodeRules;
use crate::fsutil::walk;
use crate::report::{Check, Status};
use std::path::Path;

pub const DEFAULT_ID: &str = "valor-padrao-silencioso";
pub const ASSERT_ID: &str = "assert-desligavel";
const DEFAULT_MARK: &str = concat!("default", "-ok:");
const ASSERT_MARK: &str = concat!("assert", "-ok:");

#[derive(Clone, Copy, PartialEq)]
enum Lang {
    Rust,
    Kotlin,
    Python,
    Elixir,
    Elm,
    Script,
    Shell,
}

fn language(p: &Path) -> Option<Lang> {
    Some(match p.extension()?.to_str()? {
        "rs" => Lang::Rust,
        "kt" | "kts" => Lang::Kotlin,
        "py" => Lang::Python,
        "ex" | "exs" => Lang::Elixir,
        "elm" => Lang::Elm,
        "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" => Lang::Script,
        "sh" | "bash" => Lang::Shell,
        _ => return None,
    })
}

/// True for each line that holds nothing but a comment. A block comment is followed only when it opens a line.
fn comment_lines(lines: &[&str], lang: Lang) -> Vec<bool> {
    let (single, block): (&str, Option<(&str, &str)>) = match lang {
        Lang::Rust | Lang::Kotlin | Lang::Script => ("//", Some(("/*", "*/"))),
        Lang::Elm => ("--", Some(("{-", "-}"))),
        Lang::Python | Lang::Elixir | Lang::Shell => ("#", None),
    };
    let mut inside = false;
    lines
        .iter()
        .map(|line| {
            let mut rest = line.trim();
            if let Some((open, close)) = block {
                loop {
                    if inside {
                        match rest.find(close) {
                            Some(i) => rest = rest[i + close.len()..].trim_start(),
                            None => return true,
                        }
                        inside = false;
                        if rest.is_empty() {
                            return true;
                        }
                    }
                    match rest.strip_prefix(open) {
                        Some(after) => {
                            inside = true;
                            rest = after;
                        }
                        None => break,
                    }
                }
            }
            rest.starts_with(single)
        })
        .collect()
}

/// The number of lines that belong to the shipped program: a Rust file ends at its inline test module.
fn shipped(lines: &[&str], lang: Lang) -> usize {
    if lang != Lang::Rust {
        return lines.len();
    }
    let is_test_module = |i: usize| {
        let Some(same_line) = lines[i].trim().strip_prefix("#[cfg(test)]") else { return false };
        let item = std::iter::once(same_line.trim())
            .chain(lines[i + 1..].iter().map(|l| l.trim()))
            .find(|l| !l.is_empty() && !l.starts_with("#[") && !l.starts_with("//"));
        item.is_some_and(|l| (l.starts_with("mod ") || l.starts_with("pub") && l.contains(" mod ")) && l.ends_with('{'))
    };
    (0..lines.len()).find(|&i| is_test_module(i)).unwrap_or(lines.len()) // default-ok: no test module means the whole file is shipped
}

/// The code before a trailing `#` comment, for the two-line forms of Python and Elixir.
fn before_hash(line: &str) -> &str {
    line.split_once('#').map_or(line, |(code, _)| code).trim()
}

/// `needle` occurs and is not the start of a longer name.
fn has_word_end(line: &str, needle: &str) -> bool {
    line.match_indices(needle).any(|(i, _)| !line[i + needle.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
}

/// The forms found on one line; the last line of the construct is returned (the same line for one-line forms).
fn silent_default(lines: &[&str], comment: &[bool], i: usize, lang: Lang) -> Option<usize> {
    let line = lines[i];
    let next_code = || (i + 1..lines.len()).find(|&j| !comment[j] && !lines[j].trim().is_empty());
    let any = |forms: &[&str]| forms.iter().any(|f| line.contains(f)).then_some(i);
    match lang {
        Lang::Rust => any(&[concat!("unwrap_or", "_default("), concat!("unwrap_or", "("), concat!(".ok", "()")]),
        Lang::Kotlin => any(&[concat!("getOr", "Null("), concat!("getOr", "Default(")]).or_else(|| empty_catch(lines, i)),
        Lang::Script => empty_catch(lines, i),
        Lang::Elm => any(&[concat!("Maybe.with", "Default"), concat!("Result.with", "Default")]),
        Lang::Shell => (has_word_end(line, concat!("|| ", "true")) || line.contains(concat!("2>", "/dev/null"))).then_some(i),
        Lang::Python => {
            let code = before_hash(line);
            let clause = code.strip_prefix("except").filter(|r| r.starts_with([':', ' ', '(']))?;
            let body = clause.split_once(':')?.1.trim();
            if body.is_empty() {
                next_code().filter(|&j| before_hash(lines[j]) == "pass")
            } else {
                (body == "pass" || body.starts_with("pass;")).then_some(i)
            }
        }
        Lang::Elixir => {
            let code = before_hash(line);
            if has_word_end(code, concat!("rescue ", "_")) {
                Some(i)
            } else if code == "rescue" {
                next_code().filter(|&j| lines[j].trim().starts_with("_ ->"))
            } else {
                None
            }
        }
    }
}

/// A `catch` starting on line `i` whose body holds nothing but space and comments; returns the closing line.
fn empty_catch(lines: &[&str], i: usize) -> Option<usize> {
    let line = lines[i];
    let name_char = |c: char| c.is_alphanumeric() || c == '_';
    for (at, word) in line.match_indices("catch") {
        if line[..at].ends_with(name_char) {
            continue;
        }
        let mut rest = line[at + word.len()..].trim_start();
        if rest.starts_with('(') {
            let mut depth = 0;
            let close = rest.char_indices().find(|&(_, c)| {
                depth += i32::from(c == '(') - i32::from(c == ')');
                depth == 0
            });
            let Some((end, _)) = close else { continue };
            rest = rest[end + 1..].trim_start();
        }
        let Some(mut body) = rest.strip_prefix('{') else { continue };
        let (mut j, mut in_comment) = (i, false);
        loop {
            body = body.trim_start();
            if in_comment {
                if let Some((_, after)) = body.split_once("*/") {
                    (body, in_comment) = (after, false);
                    continue;
                }
            } else if body.starts_with('}') {
                return Some(j);
            } else if let Some(after) = body.strip_prefix("/*") {
                (body, in_comment) = (after, true);
                continue;
            } else if !body.is_empty() && !body.starts_with("//") {
                break;
            }
            j += 1;
            let Some(next) = lines.get(j) else { break };
            body = next;
        }
    }
    None
}

fn dropped_assert(line: &str, lang: Lang) -> bool {
    let start = line.trim_start();
    match lang {
        Lang::Rust => line.contains(concat!("debug_", "assert")),
        Lang::Kotlin => start.starts_with(concat!("assert", "(")),
        Lang::Python => start.starts_with(concat!("assert", " ")),
        Lang::Script => line.contains(concat!("console.", "assert(")),
        Lang::Elixir | Lang::Elm | Lang::Shell => false,
    }
}

/// `mark` followed by a reason; closing a comment is not a reason.
fn excused(lines: &[&str], mark: &str) -> bool {
    lines.iter().any(|l| {
        l.split_once(mark).is_some_and(|(_, reason)| !reason.trim().trim_end_matches("*/").trim_end_matches("-}").trim().is_empty())
    })
}

#[derive(Default)]
struct Found {
    defaults: Vec<String>,
    asserts: Vec<String>,
}

fn search(name: &str, text: &str, lang: Lang, found: &mut Found) {
    let lines: Vec<&str> = text.lines().collect();
    let lines = &lines[..shipped(&lines, lang)];
    let comment = comment_lines(lines, lang);
    for i in (0..lines.len()).filter(|&i| !comment[i]) {
        let place = || format!("{name}:{}", i + 1);
        if silent_default(lines, &comment, i, lang).is_some_and(|end| !excused(&lines[i..=end], DEFAULT_MARK)) {
            found.defaults.push(place());
        }
        if dropped_assert(lines[i], lang) && !excused(&lines[i..=i], ASSERT_MARK) {
            found.asserts.push(place());
        }
    }
}

fn result(id: &str, places: &[String], problems: &[String]) -> Check {
    let count = places.len() as f64;
    let mut notes = problems.to_vec();
    if let Some(first) = places.first() {
        notes.push(format!("{} findings; first: {first}", places.len()));
    }
    let status = if notes.is_empty() { Status::Ok } else { Status::Falha };
    let nota = (!notes.is_empty()).then(|| notes.join("; "));
    Check::new(id, status, Some(count), Some(0.0), nota)
}

/// Both checks. A configured path that is missing or cannot be read fails them: it was not searched.
pub fn check(root: &Path, cfg: &CodeRules) -> [Check; 2] {
    let mut files = Vec::new();
    let mut problems = Vec::new();
    for dir in &cfg.dirs {
        let path = root.join(dir);
        if path.is_dir() {
            files.extend(walk(&path).into_iter().filter_map(|p| language(&p).map(|l| (p, l))));
        } else {
            problems.push(format!("folder '{dir}' does not exist"));
        }
    }
    files.extend(cfg.extra_files.iter().map(|f| (root.join(f), Lang::Shell)));
    let mut found = Found::default();
    for (path, lang) in files {
        let name = path.strip_prefix(root).unwrap_or(&path).display().to_string(); // default-ok: the full path names the file just as well
        match std::fs::read_to_string(&path) {
            Ok(text) => search(&name, &text, lang, &mut found),
            Err(e) => problems.push(format!("cannot read {name}: {e}")),
        }
    }
    [result(DEFAULT_ID, &found.defaults, &problems), result(ASSERT_ID, &found.asserts, &problems)]
}
