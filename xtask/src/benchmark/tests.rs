use super::*;

#[test]
fn percentile_is_nearest_rank() {
    assert_eq!(
        summary(&(1..=20).map(f64::from).collect::<Vec<_>>()),
        json!({"median":10.5, "p95":19.0, "maximum":20.0})
    );
}
#[test]
fn existing_build_tree_is_never_reused_or_removed() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("sentinel"), "keep").unwrap();
    assert!(build("not-even-installed", temp.path()).is_err());
    assert_eq!(
        fs::read_to_string(temp.path().join("sentinel")).unwrap(),
        "keep"
    );
}
fn report() -> Value {
    let input = inputs().unwrap();
    let mut series = Vec::new();
    for (name, text, _) in corpus().unwrap() {
        for target in ["s7-1200", "s7-1500", "iec-st"] {
            for action in ["check", "build"] {
                series.push(json!({"case":name, "target":target, "action":action, "source_sha256":sha(&text), "signature":{"report_sha256":format!("{name}{target}{action}")}}));
            }
        }
    }
    json!({"schema_version":2, "kind":"measurements", "input_files":input, "input_fingerprint":fingerprint(&input).unwrap(),
        "protocol_sha256":sha(fs::read(root().join("docs/benchmark-protocol.json")).unwrap()), "series":series,
        "host":"Darwin", "architecture":"aarch64", "rustc":"controlled-test", "result":"PASS", "memory_available":true})
}
#[test]
fn comparison_rejects_missing_duplicate_and_different_candidate_data() {
    let one = report();
    let mut other = one.clone();
    other["host"] = json!("Linux");
    let compared = compare(&[one.clone(), other.clone()]).unwrap();
    assert_eq!(compared["result"], "BLOCKED");
    assert_eq!(compared["missing_platforms"], json!(["Windows"]));
    assert_eq!(compared["outputs_identical"], true);
    other["series"][0]["signature"]["report_sha256"] = json!("different");
    assert_eq!(
        compare(&[one.clone(), other.clone()]).unwrap()["result"],
        "FAIL"
    );
    for broken in [json!([]), {
        let mut s = one["series"].as_array().unwrap().clone();
        s.push(s[0].clone());
        json!(s)
    }] {
        other["series"] = broken;
        assert!(compare(&[one.clone(), other.clone()]).is_err());
    }
    other = one.clone();
    other["input_fingerprint"] = json!("wrong");
    assert!(compare(&[one.clone(), other]).is_err());
    other = one.clone();
    other["schema_version"] = json!(1);
    assert!(compare(&[one, other]).is_err());
}
#[test]
fn corpus_has_exact_boundaries_and_crlf_twin() {
    let cases = corpus().unwrap();
    assert_eq!(cases.len(), 23);
    let map: BTreeMap<_, _> = cases
        .iter()
        .map(|(name, text, _)| (name.as_str(), text.as_str()))
        .collect();
    assert_eq!(map.len(), cases.len());
    assert_eq!(map["bytes-exact"].len(), 256 * 1024);
    assert_eq!(map["bytes-over"].len(), 256 * 1024 + 1);
    assert_eq!(
        map["crlf-twin"].replace("\r\n", "\n"),
        map["valid-motor_control"]
    );
}
#[test]
#[ignore = "requires release oxideplc; run after cargo build --workspace --release --locked"]
fn corpus_outcomes_through_real_cli() {
    let compiler = std::env::var_os("OXIDE_BENCH_TEST_COMPILER")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            root().join(format!(
                "target/release/oxideplc{}",
                std::env::consts::EXE_SUFFIX
            ))
        });
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("input.rs");
    for (name, text, outcome) in corpus().unwrap() {
        fs::write(&source, text).unwrap();
        for target in ["s7-1200", "s7-1500", "iec-st"] {
            let result = capture(
                Command::new(&compiler).arg("check").arg(&source).args([
                    "--target",
                    target,
                    "--message-format",
                    "json",
                ]),
                Duration::from_secs(10),
                8 * 1024 * 1024,
                false,
            )
            .unwrap();
            let expected = expected_code(&outcome, target);
            let report: Value = serde_json::from_slice(if expected.is_some() {
                &result.stderr
            } else {
                &result.stdout
            })
            .unwrap();
            assert_eq!(report["code"].as_str(), expected, "{name}/{target}");
            assert_eq!(
                result.status.code(),
                Some(i32::from(expected.is_some())),
                "{name}/{target}"
            );
        }
    }
}
