//! `feed_path = "~/..."` is expanded with $HOME (PC-6). This test changes the environment, so it is alone in its own
//! test binary: no other test of the suite can see the changed HOME.
mod common;
use common::Scratch;
use pipeline_check::config::DoraCfg;
use pipeline_check::dora::compute;
use std::process::Command;

// REQ PC-6
#[test]
fn a_tilde_feed_path_is_read_from_home() {
    let home = Scratch::new("pc-dorahome");
    let feed = home.join("releases");
    std::fs::create_dir(&feed).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&feed)
            .args(["-c", "user.email=t@t", "-c", "user.name=t", "-c", "commit.gpgsign=false"])
            .args(args)
            .env("GIT_AUTHOR_DATE", "@1799990000 +0000")
            .env("GIT_COMMITTER_DATE", "@1799990000 +0000")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    run(&["init", "-q", "-b", "main"]);
    run(&["commit", "-q", "--allow-empty", "-m", "beta 1.0 (versionCode 1, abc1234)"]);
    // SAFETY: the only test of this binary, and nothing else runs in its process while it sets the variable.
    unsafe { std::env::set_var("HOME", home.path()) };
    let project = Scratch::new("pc-dorahome-project");
    let cfg = DoraCfg { days: 14, feed_path: Some("~/releases".into()), decision_log: "DESIGN.md".into() };
    let d = compute(&project, &cfg, 1_800_000_000, None);
    // one release in a 14-day window = 0.5 per week
    assert_eq!(d.frequencia, Some(0.5));
}
