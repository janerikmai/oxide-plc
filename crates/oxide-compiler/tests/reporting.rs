use oxide_compiler::{
    Target, compile, compile_with_map,
    diagnostic::{Diagnostic, Location, SourceRange},
    source_map::{SourceIdentity, json_text},
};
use serde_json::Value;
fn offset(source: &str, p: Location) -> usize {
    assert!(p.line > 0 && p.column > 0);
    let mut line = 1;
    let mut column = 1;
    for (i, c) in source.char_indices() {
        if line == p.line && column == p.column {
            return i;
        }
        if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    assert_eq!((line, column), (p.line, p.column));
    source.len()
}
fn slice(source: &str, r: SourceRange) -> &str {
    &source[offset(source, r.start)..offset(source, r.end)]
}
fn identity() -> SourceIdentity {
    SourceIdentity {
        package: Some("plant".into()),
        path: "src/main.rs".into(),
    }
}

#[test]
fn structured_diagnostics_are_deterministic_points_without_source_excerpts() {
    let source = "fn invalid()->bool { /* π😀 */ 7i16 }";
    let d = oxide_compiler::check(source, Target::IecSt).unwrap_err();
    let text = d.json(&identity());
    let j: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        d.location.column,
        source[..source.find("7i16").unwrap()].chars().count() + 1
    );
    assert_eq!(j["schema_version"], 1);
    assert_eq!(j["kind"], "diagnostic");
    assert_eq!(j["code"], d.code);
    assert_eq!(j["location"]["column"], d.location.column);
    assert_eq!(d.json(&identity()), text);
    assert!(!text.contains(source));
    assert!(!text.contains("7i16"));
    let hostile = Diagnostic {
        code: "OXIDE-E0003",
        location: Location { line: 2, column: 3 },
        message: "bad\x1b\u{202e}\n\"\\\t".into(),
    };
    let id = SourceIdentity {
        package: None,
        path: "é\u{2066}\x1b.rs".into(),
    };
    let encoded = hostile.json(&id);
    let decoded: Value = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded["message"], hostile.message);
    assert_eq!(decoded["source"]["path"], id.path);
    assert!(!encoded.contains('\x1b'));
    assert!(!encoded.contains('\u{202e}'));
    assert!(!encoded.contains('\u{2066}'));
    assert_eq!(
        serde_json::from_str::<Value>(&json_text(serde_json::json!({"value":"😀\u{85}"}))).unwrap()
            ["value"],
        "😀\u{85}"
    );
}

#[test]
fn maps_preserve_unicode_multiline_temporary_origins_and_half_open_boundaries() {
    let source = "fn f(flag:bool)->i16 { /* π😀 */\n\tlet mut value=1;\n\thelper(value, if flag {\n\t\tvalue=2; value\n\t} else { value })\n}\nfn helper(a:i16,b:i16)->i16{if a<b{a}else{b}}\n";
    for target in [Target::S7_1200, Target::S7_1500, Target::IecSt] {
        let unicode = "fn uni()->i16 { /* π😀 */\t7i16 }";
        let u = compile_with_map(unicode, target).unwrap();
        let returned = u.mappings.iter().find(|m| m.origin == "return").unwrap();
        assert_eq!(slice(unicode, returned.source), "7i16");
        assert_eq!(
            returned.source.start.column,
            unicode[..unicode.find("7i16").unwrap()].chars().count() + 1
        );
        let c = compile_with_map(source, target).unwrap();
        assert_eq!(c.code, compile(source, target).unwrap());
        let mut end = 0;
        let mut temp = false;
        let mut multiline = false;
        for m in &c.mappings {
            assert!(m.start >= end && m.end > m.start && m.end <= c.code.len());
            end = m.end;
            assert!(c.code.is_char_boundary(m.start) && c.code.is_char_boundary(m.end));
            let original = slice(source, m.source);
            assert!(!original.is_empty());
            let generated = &c.code[m.start..m.end];
            assert!(generated.ends_with('\n'));
            if m.origin == "expression" && original == "value" && generated.contains(":=") {
                temp = true;
            }
            if m.source.end.line > m.source.start.line {
                multiline = true;
            }
        }
        assert!(temp && multiline);
        let crlf = source.replace('\n', "\r\n");
        let windows = compile_with_map(&crlf, target).unwrap();
        assert_eq!(c.code, windows.code);
        for m in &windows.mappings {
            assert!(!slice(&crlf, m.source).is_empty());
        }
        let json = c.map_json(&identity(), target);
        let parsed: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["generated_bytes"], c.code.len());
        assert_eq!(parsed["target"], target.name());
        assert_eq!(
            parsed["mappings"].as_array().unwrap().len(),
            c.mappings.len()
        );
        assert_eq!(c.map_json(&identity(), target), json);
    }
}

#[test]
fn expanded_iterations_and_scl_state_guards_keep_explicit_origins() {
    let source =
        "fn repeat(flag:bool)->bool{let mut result=flag;for _ in 0..3{result=!result;} result}";
    for target in [Target::S7_1200, Target::S7_1500, Target::IecSt] {
        let c = compile_with_map(source, target).unwrap();
        let repeated: Vec<_> = c
            .mappings
            .iter()
            .filter(|m| slice(source, m.source) == "!result")
            .collect();
        assert_eq!(repeated.len(), 3);
        assert!(repeated.windows(2).all(|p| p[0].end <= p[1].start));
        assert_eq!(
            c.mappings.iter().filter(|m| m.origin == "repeat").count(),
            1
        );
    }
    let source = include_str!("../../../examples/enums/controller.rs");
    let c = compile_with_map(source, Target::S7_1500).unwrap();
    assert!(c.mappings.iter().any(|m| m.origin == "enum_validation"));
    assert!(c.mappings.iter().any(|m| m.origin == "initialization"));
    for m in &c.mappings {
        assert!(!slice(source, m.source).is_empty());
    }
    for (name, src) in [
        (
            "state",
            include_str!("../../../examples/state/instances.rs"),
        ),
        ("arrays", include_str!("../../../examples/arrays/fixed.rs")),
        (
            "records",
            include_str!("../../../examples/aggregates/records.rs"),
        ),
    ] {
        let c = compile_with_map(src, Target::S7_1500).unwrap();
        assert_eq!(c.code, compile(src, Target::S7_1500).unwrap(), "{name}");
        for m in c.mappings {
            assert!(!slice(src, m.source).is_empty());
        }
    }
}

#[test]
fn maps_do_not_bypass_semantic_resource_or_target_rejections() {
    for target in [Target::S7_1200, Target::S7_1500, Target::IecSt] {
        for source in [
            "fn bad()->i16{32767+1}",
            include_str!("../../../examples/timers/basic.rs"),
        ] {
            assert_eq!(
                compile(source, target).unwrap_err(),
                compile_with_map(source, target).unwrap_err()
            );
        }
    }
    assert_eq!(
        compile_with_map(
            include_str!("../../../examples/arrays/fixed.rs"),
            Target::IecSt
        )
        .unwrap_err()
        .code,
        "OXIDE-E0021"
    );
}

#[test]
fn version_one_schema_snapshots_are_stable() {
    let source = SourceIdentity {
        package: None,
        path: "source.rs".into(),
    };
    let d = oxide_compiler::check("fn invalid()->bool{7i16}", Target::IecSt).unwrap_err();
    assert_eq!(
        format!("{}\n", d.json(&source)),
        include_str!("../../../docs/snapshots/diagnostic-v1.json").replace("\r\n", "\n")
    );
    let c = compile_with_map("fn f()->bool{true}", Target::IecSt).unwrap();
    assert_eq!(
        format!("{}\n", c.map_json(&source, Target::IecSt)),
        include_str!("../../../docs/snapshots/source-map-v1.json").replace("\r\n", "\n")
    );
}
