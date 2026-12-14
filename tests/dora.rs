//! DORA figures against real throwaway git repositories (PC-6). Expected values are worked out by hand from the
//! requirement text and the commit dates below, not read back from the program.
mod common;
use common::Scratch;
use pipeline_check::config::DoraCfg;
use pipeline_check::dora::compute;
use std::path::Path;
use std::process::Command;

const NOW: u64 = 1_800_000_000; // 2027-01-15 UTC
const DAY: u64 = 86_400;
const HOUR: u64 = 3_600;

fn git(root: &Path, epoch: u64, args: &[&str]) -> String {
    let when = format!("@{epoch} +0000");
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.email=t@t", "-c", "user.name=t", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_AUTHOR_DATE", &when)
        .env("GIT_COMMITTER_DATE", &when)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn init(prefix: &str) -> Scratch {
    let root = Scratch::new(prefix);
    git(&root, NOW, &["init", "-q", "-b", "main"]);
    root
}

/// An empty commit at `epoch`; returns its sha.
fn commit(root: &Path, epoch: u64, msg: &str) -> String {
    git(root, epoch, &["commit", "-q", "--allow-empty", "-m", msg]);
    git(root, epoch, &["rev-parse", "--short", "HEAD"])
}

/// A project repository, a release feed and a decision log inside the project.
/// Releases (feed, oldest first): promote -20d (lead 100 h, outside every window), beta exactly -14d,
/// promote -6d with an unknown sha, promote -4d (lead 10 h), beta -3d, promote -2d (lead 6 h), beta -1d.
fn fixture() -> (Scratch, Scratch) {
    let project = init("pc-dora-project");
    let feed = init("pc-dora-feed");
    let old = commit(&project, NOW - 20 * DAY - 100 * HOUR, "old work");
    let a = commit(&project, NOW - 4 * DAY - 10 * HOUR, "work a");
    let b = commit(&project, NOW - 2 * DAY - 6 * HOUR, "work b");
    commit(&feed, NOW - 20 * DAY, &format!("promote 2.0 (versionCode 1, {old})"));
    commit(&feed, NOW - 14 * DAY, "beta 2.1 (versionCode 2, 1111111)");
    commit(&feed, NOW - 6 * DAY, "promote 2.2 (versionCode 3, deadbeef)");
    commit(&feed, NOW - 4 * DAY, &format!("promote 2.3 (versionCode 4, {a})"));
    commit(&feed, NOW - 3 * DAY, "beta 2.4 (versionCode 5, 2222222)");
    commit(&feed, NOW - 2 * DAY, &format!("promote 2.5 (versionCode 6, {b})"));
    commit(&feed, NOW - DAY, "beta 2.6 (versionCode 7, 3333333)");
    std::fs::write(
        project.join("DESIGN.md"),
        "| Date | Type | Decision | Why |\n|---|---|---|---|\n\
         | 2027-01-14 | Corrective | a | b |\n\
         | 2027-01-10 | Preventive | a | b |\n\
         | 2027-01-08 | Preventive | a | b |\n\
         | 2027-01-05 | Release | not a maintenance type | b |\n\
         | 2027-01-01 | Perfective | on the first day of the 14-day window | b |\n\
         | 2026-12-31 | Corrective | one day before the window | b |\n",
    )
    .unwrap();
    (project, feed)
}

fn cfg(feed: &Path, days: u64) -> DoraCfg {
    DoraCfg { days, feed_path: Some(feed.display().to_string()), decision_log: "DESIGN.md".into() }
}

fn near(got: Option<f64>, want: f64) {
    let g = got.unwrap_or_else(|| panic!("expected {want}, got None"));
    assert!((g - want).abs() < 1e-9, "expected {want}, got {g}");
}

// REQ PC-6
#[test]
fn release_frequency_is_releases_per_week_inside_the_window_boundary_included() {
    let (project, feed) = fixture();
    // days = 14: beta at exactly -14d counts, promote at -20d does not: 6 releases in 2 weeks.
    near(compute(&project, &cfg(&feed, 14), NOW, None).frequencia, 3.0);
    // days = 7: -6d, -4d, -3d, -2d, -1d = 5 releases in 1 week.
    near(compute(&project, &cfg(&feed, 7), NOW, None).frequencia, 5.0);
    // days = 3: -3d (exactly), -2d, -1d = 3 releases; the window is shorter than a week, so the divisor stays 1.
    near(compute(&project, &cfg(&feed, 3), NOW, None).frequencia, 3.0);
    near(compute(&project, &cfg(&feed, 1), NOW, None).frequencia, 1.0);
}

// REQ PC-6
#[test]
fn lead_time_is_the_median_hours_from_commit_to_promotion_and_skips_unknown_shas() {
    let (project, feed) = fixture();
    // promotions in a 14-day window: -6d (sha unknown: skipped), -4d (10 h), -2d (6 h): median of [10, 6] = 8.
    near(compute(&project, &cfg(&feed, 14), NOW, None).lead_time, 8.0);
    // days = 3: only the -2d promotion (6 h) is inside.
    near(compute(&project, &cfg(&feed, 3), NOW, None).lead_time, 6.0);
    // days = 1: releases exist but no promotion: no lead time, never a made-up zero.
    assert_eq!(compute(&project, &cfg(&feed, 1), NOW, None).lead_time, None);
}

// REQ PC-6
#[test]
fn beta_releases_never_feed_the_lead_time() {
    let project = init("pc-dora-betaonly");
    let feed = init("pc-dora-betafeed");
    let c = commit(&project, NOW - 3 * DAY, "work");
    commit(&feed, NOW - DAY, &format!("beta 1.0 (versionCode 1, {c})"));
    let d = compute(&project, &cfg(&feed, 14), NOW, None);
    assert_eq!(d.lead_time, None);
    near(d.frequencia, 0.5);
}

// REQ PC-6
#[test]
fn decision_log_shares_use_the_four_maintenance_types_inside_the_window() {
    let (project, feed) = fixture();
    // days = 14, window starts 2027-01-01: Corrective 1, Preventive 2, Perfective 1 (the 'Release' row and the row
    // before the window are not counted): 4 rows.
    let d = compute(&project, &cfg(&feed, 14), NOW, None);
    near(d.retrabalho, 25.0);
    near(d.parcela_preventiva, 50.0);
    // days = 7, window starts 2027-01-08 (inclusive): Corrective 1, Preventive 2 of 3.
    let d = compute(&project, &cfg(&feed, 7), NOW, None);
    near(d.retrabalho, 100.0 / 3.0);
    near(d.parcela_preventiva, 200.0 / 3.0);
}

// REQ PC-6
#[test]
fn the_ci_success_rate_is_passed_through_and_a_window_without_rows_is_none() {
    let (project, feed) = fixture();
    near(compute(&project, &cfg(&feed, 14), NOW, Some(87.5)).ci_taxa_sucesso, 87.5);
    assert_eq!(compute(&project, &cfg(&feed, 14), NOW, None).ci_taxa_sucesso, None);
    // A window that starts after the last row: no data, None, not 0 %.
    let d = compute(&project, &cfg(&feed, 14), NOW + 400 * DAY, None);
    assert_eq!((d.retrabalho, d.parcela_preventiva), (None, None));
}

// REQ PC-6
#[test]
fn no_feed_a_missing_feed_or_a_missing_log_gives_none_and_never_fails() {
    let (project, _feed) = fixture();
    let none = DoraCfg { days: 14, feed_path: None, decision_log: "DESIGN.md".into() };
    let d = compute(&project, &none, NOW, None);
    assert_eq!((d.frequencia, d.lead_time), (None, None));
    near(d.retrabalho, 25.0);
    let gone = DoraCfg { days: 14, feed_path: Some("/nonexistent/pc-dora-feed".into()), decision_log: "NOPE.md".into() };
    let d = compute(&project, &gone, NOW, None);
    assert_eq!((d.frequencia, d.lead_time, d.retrabalho, d.parcela_preventiva), (None, None, None, None));
}

// REQ PC-6
#[test]
fn only_rows_that_start_with_a_ten_character_iso_date_are_decision_rows() {
    let log = "| 2027-01-14 | Corrective | ok |\n\
               | 2027-01-100 | Corrective | too long, still digits |\n\
               | 2027-1-14 | Corrective | too short |\n\
               | 2027/01/14 | Corrective | wrong separator |\n\
               | Date | Type | header |\n\
               plain text | Corrective\n";
    assert_eq!(pipeline_check::dora::decision_rows(log), vec![("2027-01-14".to_string(), "Corrective".to_string())]);
}
