//! Data-driven tests: runs the real `wake-sound` binary on every case in ../tests/cases.json.
//!
//! Your own input, without editing any file:
//!   WAKE_TEST_INPUT=path/to.wav [WAKE_TEST_START=1.2] [WAKE_TEST_END=8] [WAKE_TEST_HIGHPASS=150] cargo test
//! or `make test IN=path/to.wav START=1.2 HP=150`, or "Run workflow" on GitHub (Actions › Tests).

use serde_json::Value;
use std::{env, path::PathBuf, process::Command};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wake-sound"))
}

fn analyze(file: &str, start: f64, end: Option<f64>) -> Value {
    let mut c = bin();
    c.current_dir(repo()).args(["analyze", file, "--json", "--start", &start.to_string()]);
    if let Some(e) = end {
        c.args(["--end", &e.to_string()]);
    }
    let out = c.output().expect("run wake-sound");
    assert!(out.status.success(), "analyze {file} failed: {}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).expect("analyze --json gives JSON")
}

fn make_alarm(file: &str, start: f64, end: Option<f64>, hp: f64, fade: f64, lp: f64, tag: &str) -> PathBuf {
    let out = env::temp_dir().join(format!("wake-sound-test-{tag}.wav"));
    let mut c = bin();
    c.current_dir(repo()).args(["alarm", file, "--start", &start.to_string()]);
    if let Some(e) = end {
        c.args(["--end", &e.to_string()]);
    }
    c.args(["--highpass", &hp.to_string(), "--fade", &fade.to_string(), "--loop", &lp.to_string(), "-o", out.to_str().unwrap()]);
    let r = c.output().expect("run wake-sound");
    assert!(r.status.success(), "alarm {file} failed: {}", String::from_utf8_lossy(&r.stderr));
    out
}

fn get(v: &Value, key: &str) -> f64 {
    match key {
        "length_s" => v["selection"]["length_s"].as_f64(),
        "bass_share" => v["bands"]["bass_lt_300"].as_f64(),
        k => v[k].as_f64(),
    }
    .unwrap_or_else(|| panic!("no number for {key}"))
}

fn check(name: &str, v: &Value, expect: &Value) -> Vec<String> {
    let mut bad = vec![];
    let checks = v["checklist"].as_array().unwrap();
    let status = |t: &str| checks.iter().find(|c| c["title"] == t).map(|c| c["ok"].as_bool().unwrap());
    for (k, want) in expect.as_object().unwrap() {
        match k.as_str() {
            "checklist_ok" | "checklist_fail" => {
                let want_ok = k == "checklist_ok";
                for t in want.as_array().unwrap() {
                    let t = t.as_str().unwrap();
                    if status(t) != Some(want_ok) {
                        bad.push(format!("{name}: expected checklist '{t}' to {}", if want_ok { "pass" } else { "be flagged" }));
                    }
                }
            }
            key => {
                let r = want.as_array().unwrap();
                let (lo, hi, got) = (r[0].as_f64().unwrap(), r[1].as_f64().unwrap(), get(v, key));
                if !(lo..=hi).contains(&got) {
                    bad.push(format!("{name}: {key} = {got:.3}, expected {lo}..{hi}"));
                }
            }
        }
    }
    bad
}

#[test]
fn recorded_cases_match_expectations() {
    let text = std::fs::read_to_string(repo().join("tests/cases.json")).expect("read tests/cases.json");
    let cases: Value = serde_json::from_str(&text).expect("tests/cases.json is valid JSON");
    let mut bad = vec![];
    for (i, c) in cases["cases"].as_array().unwrap().iter().enumerate() {
        let name = c["name"].as_str().unwrap_or("unnamed");
        let file = c["file"].as_str().unwrap();
        let start = c["start"].as_f64().unwrap_or(0.0);
        let end = c["end"].as_f64();
        if let Some(e) = c.get("expect") {
            bad.extend(check(name, &analyze(file, start, end), e));
        }
        if let (Some(a), Some(e)) = (c.get("alarm"), c.get("expect_alarm")) {
            let num = |k: &str, d: f64| a[k].as_f64().unwrap_or(d);
            let out = make_alarm(file, start, end, num("highpass", 0.0), num("fade", 5.0), num("loop", 30.0), &i.to_string());
            bad.extend(check(&format!("{name} (alarm)"), &analyze(out.to_str().unwrap(), 0.0, None), e));
            let _ = std::fs::remove_file(out);
        }
    }
    assert!(bad.is_empty(), "\n{}\n", bad.join("\n"));
}

/// Runs only when WAKE_TEST_INPUT is set: sanity-checks any recording you give it.
#[test]
fn user_supplied_input() {
    let Some(file) = env::var("WAKE_TEST_INPUT").ok().filter(|s| !s.trim().is_empty()) else {
        eprintln!("user_supplied_input: skipped (set WAKE_TEST_INPUT=path/to.wav to run)");
        return;
    };
    let num = |k: &str| env::var(k).ok().filter(|s| !s.is_empty()).map(|s| s.parse::<f64>().unwrap_or_else(|_| panic!("{k} must be a number")));
    let (start, end, hp) = (num("WAKE_TEST_START").unwrap_or(0.0), num("WAKE_TEST_END"), num("WAKE_TEST_HIGHPASS").unwrap_or(0.0));
    let v = analyze(&file, start, end);
    eprintln!("{}", serde_json::to_string_pretty(&v).unwrap());
    assert!(get(&v, "length_s") > 0.0);
    assert!(v["checklist"].as_array().unwrap().len() == 5);
    let out = make_alarm(&file, start, end, hp, 5.0, 30.0, "user");
    let a = analyze(out.to_str().unwrap(), 0.0, None);
    assert!((get(&a, "peak_db") + 1.0).abs() < 0.3, "alarm should be normalized to about -1 dB");
    let _ = std::fs::remove_file(out);
}

#[test]
fn bad_input_fails_cleanly() {
    let r = bin().current_dir(repo()).args(["analyze", "no-such-file.wav"]).output().unwrap();
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("can't open"));
    let r = bin().current_dir(repo()).args(["analyze", "samples/sample.wav", "--start", "5", "--end", "2"]).output().unwrap();
    assert!(!r.status.success());
}
