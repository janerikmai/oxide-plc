mod support {
    pub mod interpreter;
}
use oxide_compiler::{Target, check, compile};
use support::interpreter::{Value, scalar};
#[path = "../../../examples/generics/samples.rs"]
mod native;
const SOURCE: &str = include_str!("../../../examples/generics/samples.rs");

#[test]
fn finite_specializations_copy_and_static_index_match_native() {
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(SOURCE, target).unwrap();
        for input in i16::MIN..=i16::MAX {
            for gate in [false, true] {
                assert_eq!(
                    scalar(
                        &module,
                        "sample_trace",
                        &[Value::Int(input), Value::Bool(gate)]
                    ),
                    Value::Int(native::sample_trace(input, gate))
                );
            }
        }
        let layouts: Vec<_> = module
            .records
            .iter()
            .map(|r| (r.name.as_str(), r.depth, r.leaf_count, r.logical_bits))
            .collect();
        assert_eq!(
            layouts,
            [
                ("Flags__n1", 2, 1, 1),
                ("Samples__n2", 2, 2, 32),
                ("Samples__n32", 2, 32, 512)
            ]
        );
        assert_eq!(module.records[1].specialization.as_ref().unwrap().length, 2);
        let scl = compile(SOURCE, target).unwrap();
        assert_eq!(
            scl,
            include_str!("../../../docs/snapshots/generics.scl").replace("\r\n", "\n")
        );
        assert_eq!(scl, compile(SOURCE, target).unwrap());
    }
}
#[test]
fn specializations_deduplicate_and_resolve_forward_record_fields() {
    let source = r#"
#[derive(Clone,Copy)] struct Wrapper { inner: Samples<2> }
#[derive(Clone,Copy)] struct Samples<const N: usize> { values:[i16;N] }
fn trace()->i16 {
    let a: Samples<2usize> = Samples::<2> {values:[4i16,5i16]};
    let b = Wrapper {inner:a};
    b.inner.values[1]
}
"#;
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(source, target).unwrap();
        assert_eq!(module.records.len(), 2);
        assert_eq!(scalar(&module, "trace", &[]), Value::Int(5));
        assert_eq!(
            compile(source, target)
                .unwrap()
                .matches("TYPE \"ox_Samples__n2\"")
                .count(),
            1
        );
    }
}
#[test]
fn unsupported_generics_and_recursive_templates_fail_with_locations() {
    let valid = "#[derive(Clone,Copy)] struct Samples<const N:usize>{values:[i16;N]} fn f()->i16{let a=Samples::<2>{values:[1i16,2i16]};a.values[0]}";
    for source in [
        valid.replace("const N:usize", "T"),
        valid.replace("Samples", "i16"),
        valid.replace("struct Samples<const N:usize>", "struct Samples<const N:usize, const M:usize>"),
        valid.replace("const N:usize", "'a"),
        valid.replace("const N:usize", "const N:u16"),
        valid.replace("const N:usize", "const N:usize=2"),
        valid.replace("{values:[i16;N]}", "where i16: Copy {values:[i16;N]}"),
        valid.replace("values:[i16;N]", "values:Samples<N>"),
        valid.replace("values:[i16;N]", "values:Samples<2>"),
        valid.replace("values:[i16;N]", "values:[i16;N+1]"),
        valid.replace("::<2>", "::<{1+1}>"),
        valid.replace("::<2>", "::<i16>"),
        valid.replace("::<2>", "::<2,3>"),
        valid.replace("::<2>", "::<0>"),
        valid.replace("::<2>", "::<33>"),
        valid.replace("::<2>", ""),
        valid.replace("a.values[0]", "let b: Samples<3> = a; b.values[0]"),
        valid.replace("a.values[0]", "let b: Samples__n2 = a; b.values[0]"),
        valid.replace("fn f()", "#[derive(Clone,Copy)] struct Samples__n2 { x:i16 } fn f()"),
        valid.replace("fn f()", "fn samples__n2()->bool{true} fn f()"),
        "#[derive(Clone,Copy)] struct Samples<const N:usize>{values:[i16;N], bad:String} fn f()->bool{true}".into(),
        "fn generic<T>(x:T)->T{x} fn f()->bool{generic::<bool>(true)}".into(),
    ] {
        for target in [Target::S7_1200, Target::S7_1500] {
            let error = check(&source,target).unwrap_err();
            assert!(error.location.line>0);
            assert!(compile(&source,target).is_err(),"{source}");
        }
    }
}
#[test]
fn instance_budget_and_combined_layout_are_checked_before_lowering() {
    for target in [Target::S7_1200, Target::S7_1500] {
        for count in [8, 9] {
            let uses = (1..=count)
                .map(|n| format!("let a{n}=Samples::<{n}>{{values:[false;{n}]}};"))
                .collect::<String>();
            let source = format!(
                "#[derive(Clone,Copy)] struct Samples<const N:usize>{{values:[bool;N]}} fn f()->bool{{{uses} true}}"
            );
            if count == 8 {
                assert_eq!(check(&source, target).unwrap().records.len(), 8);
            } else {
                assert_eq!(check(&source, target).unwrap_err().code, "OXIDE-E0010");
            }
        }
        let source = "#[derive(Clone,Copy)] struct Samples<const N:usize>{values:[i16;N],flag:bool} fn f()->bool{let a=Samples::<32>{values:[0i16;32],flag:false};a.flag}";
        assert_eq!(check(source, target).unwrap_err().code, "OXIDE-E0010");
    }
}
