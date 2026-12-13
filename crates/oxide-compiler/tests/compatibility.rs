//! Downstream-facing compatibility probes; not a claim of a released 1.0 API.
use oxide_compiler::{
    MAX_SOURCE_BYTES, Target, analyze, check, compile, compile_with_map,
    diagnostic::Diagnostic,
    ir::Module,
    source_map::{Compilation, SourceIdentity},
};

const TARGETS: [Target; 3] = [Target::S7_1200, Target::S7_1500, Target::IecSt];

#[test]
fn current_downstream_entry_points_and_target_identity_remain_compatible() {
    let _: fn(&str) -> Result<Module, Diagnostic> = analyze;
    let _: fn(&str, Target) -> Result<Module, Diagnostic> = check;
    let _: fn(&str, Target) -> Result<String, Diagnostic> = compile;
    let _: fn(&str, Target) -> Result<Compilation, Diagnostic> = compile_with_map;
    assert_eq!(MAX_SOURCE_BYTES, 256 * 1024);
    let source = "pub fn gate(a:bool,b:bool)->bool{a&&b}";
    let identity = SourceIdentity {
        package: None,
        path: "selected.rs".into(),
    };
    for target in TARGETS {
        // A new exhaustive variant is an API change requiring deliberate review.
        let expected = match target {
            Target::S7_1200 => ("s7-1200", "scl"),
            Target::S7_1500 => ("s7-1500", "scl"),
            Target::IecSt => ("iec-st", "st"),
        };
        assert_eq!((target.name(), target.output_extension()), expected);
        assert_eq!(check(source, target).unwrap().functions[0].name, "gate");
        let mapped = compile_with_map(source, target).unwrap();
        assert_eq!(mapped.code, compile(source, target).unwrap());
        assert!(!mapped.mappings.is_empty());
        let report: serde_json::Value =
            serde_json::from_str(&mapped.map_json(&identity, target)).unwrap();
        assert_eq!(report["schema_version"], 1);
        assert_eq!(report["source"]["path"], "selected.rs");
        assert_eq!(report["generated_bytes"], mapped.code.len());
        assert_eq!(report["target"], expected.0);
    }
}

#[test]
fn incompatible_source_changes_fail_consistently_even_in_unused_and_zero_trip_code() {
    for source in [
        "fn good()->bool{true} fn unused()->bool{1}",
        "fn good()->bool{true} #[cfg(any())] fn hidden()->bool{true}",
        "fn good()->bool{for _ in 0..0{let bad:u32=0;} true}",
        "fn good()->bool{for _ in 0..0{let bad:i16=32767+1;} true}",
        "fn good()->bool{true} fn unused()->bool{unused()}",
    ] {
        let expected = analyze(source).unwrap_err();
        assert!(expected.location.line > 0 && expected.location.column > 0);
        for target in TARGETS {
            assert_eq!(check(source, target).unwrap_err(), expected);
            assert_eq!(compile(source, target).unwrap_err(), expected);
            assert_eq!(compile_with_map(source, target).unwrap_err(), expected);
        }
    }
}

#[test]
fn analysis_only_models_cannot_be_promoted_to_physical_support_by_api_selection() {
    for (source, code) in [
        (
            include_str!("../../../examples/lifecycle/retained.rs"),
            "OXIDE-E0016",
        ),
        (
            include_str!("../../../examples/cyclic/controller.rs"),
            "OXIDE-E0017",
        ),
        (
            include_str!("../../../examples/timers/basic.rs"),
            "OXIDE-E0018",
        ),
        (
            include_str!("../../../examples/counters/basic.rs"),
            "OXIDE-E0019",
        ),
    ] {
        analyze(source).unwrap();
        for target in TARGETS {
            let expected = check(source, target).unwrap_err();
            assert_eq!(expected.code, code);
            assert_eq!(compile(source, target).unwrap_err(), expected);
            assert_eq!(compile_with_map(source, target).unwrap_err(), expected);
        }
    }
}
