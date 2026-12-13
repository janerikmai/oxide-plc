use oxide_compiler::{Target, analyze, check, compile};

const TARGETS: [Target; 2] = [Target::S7_1200, Target::S7_1500];
const RETAINED: &str = include_str!("../../../examples/lifecycle/retained.rs");
const TASK: &str = include_str!("../../../examples/cyclic/controller.rs");
const TIMER: &str = include_str!("../../../examples/timers/basic.rs");
const COUNTER: &str = include_str!("../../../examples/counters/basic.rs");

#[test]
fn advertised_capabilities_match_checked_and_emitted_rejections() {
    for target in TARGETS {
        let c = target.capabilities();
        for (supported, source, code, location) in [
            (c.retention, RETAINED, "OXIDE-E0016", {
                let m = analyze(RETAINED).unwrap();
                m.blocks
                    .iter()
                    .flat_map(|b| &b.fields)
                    .find(|f| f.retain)
                    .unwrap()
                    .location
            }),
            (
                c.cyclic_tasks,
                TASK,
                "OXIDE-E0017",
                analyze(TASK).unwrap().tasks[0].location,
            ),
            (
                c.timers,
                TIMER,
                "OXIDE-E0018",
                analyze(TIMER).unwrap().timers[0].location,
            ),
            (
                c.counters,
                COUNTER,
                "OXIDE-E0019",
                analyze(COUNTER).unwrap().counters[0].location,
            ),
        ] {
            assert!(!supported);
            let error = check(source, target).unwrap_err();
            assert_eq!(error.code, code);
            assert_eq!(error.location, location);
            assert_eq!(compile(source, target).unwrap_err().code, code);
            // Analysis still preserves the logical intent; no backend drops it.
            assert!(analyze(source).is_ok());
        }
    }
}

#[test]
fn unsupported_feature_precedence_and_complete_analysis_are_preserved() {
    let task = "#[plc::task] const SCAN:plc::Task=plc::Task::new(1,\"ROOT\",&[],\"Out\");";
    let timer = "#[plc::timer] const TIMER:plc::Timer=plc::Timer::ton(1);";
    let counter = "#[plc::counter] const COUNTER:plc::Counter=plc::Counter::ctu(1);";
    let source = format!(
        r#"
use oxideplc as plc;
#[plc::function_block] struct State {{ #[plc::retain] value:bool }}
impl State {{
    const fn new()->Self {{Self {{value:false}}}}
    #[plc::cycle] fn update(&mut self)->bool {{self.value}}
}}
#[plc::data_block] const ROOT:State=State::new();
{task}
{timer}
{counter}
"#
    );
    for target in TARGETS {
        let mut current = source.clone();
        for code in ["OXIDE-E0016", "OXIDE-E0017", "OXIDE-E0018", "OXIDE-E0019"] {
            assert_eq!(check(&current, target).unwrap_err().code, code);
            current = match code {
                "OXIDE-E0016" => current.replace("#[plc::retain]", ""),
                "OXIDE-E0017" => current.replace(task, ""),
                "OXIDE-E0018" => current.replace(timer, ""),
                _ => current,
            };
        }
        let invalid = format!("{RETAINED}\nfn invalid()->bool{{unknown}}\n");
        assert_eq!(check(&invalid, target).unwrap_err().code, "OXIDE-E0006");
    }
}

#[test]
fn common_semantics_and_scl_output_remain_identical_across_family_selections() {
    for source in [
        include_str!("../../../examples/valid/branches.rs"),
        include_str!("../../../examples/aggregates/records.rs"),
        include_str!("../../../examples/arrays/fixed.rs"),
        include_str!("../../../examples/enums/controller.rs"),
        include_str!("../../../examples/generics/samples.rs"),
        include_str!("../../../examples/state/instances.rs"),
        include_str!("../../../examples/loops/repeats.rs"),
    ] {
        let a = compile(source, TARGETS[0]).unwrap();
        let b = compile(source, TARGETS[1]).unwrap();
        assert_eq!(a, b);
    }
}
