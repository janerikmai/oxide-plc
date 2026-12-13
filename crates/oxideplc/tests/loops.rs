mod support {
    pub mod interpreter;
}
use oxide_compiler::{Target, analyze, check, compile};
use support::interpreter::{Interpreter, Value, scalar};
#[allow(
    clippy::new_without_default,
    clippy::assign_op_pattern,
    reason = "PLC subset requires explicit constructors and assignment statements"
)]
mod native {
    include!("../../../examples/loops/repeats.rs");
    pub fn state(f: &Filter) -> i16 {
        f.last
    }
}
const SOURCE: &str = include_str!("../../../examples/loops/repeats.rs");
#[test]
fn real_native_repeats_nested_mutation_and_array_order_match_ir() {
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(SOURCE, target).unwrap();
        for input in i16::MIN..=i16::MAX {
            for (name, expected) in [
                ("attenuate", native::attenuate(input)),
                ("nested", native::nested(input)),
                ("copies", native::copies(input)),
            ] {
                assert_eq!(
                    scalar(&module, name, &[Value::Int(input)]),
                    Value::Int(expected)
                );
            }
            for gate in [false, true] {
                assert_eq!(
                    scalar(&module, "ordered", &[Value::Int(input), Value::Bool(gate)]),
                    Value::Int(native::ordered(input, gate))
                );
            }
        }
        assert_eq!(
            scalar(&module, "fresh_locals", &[]),
            Value::Bool(native::fresh_locals())
        );
        assert!(native::fresh_locals());
        assert_eq!(
            module
                .execution
                .iter()
                .find(|b| b.entry == "attenuate")
                .unwrap()
                .cost
                .iterations,
            4
        );
        assert_eq!(
            module
                .execution
                .iter()
                .find(|b| b.entry == "nested")
                .unwrap()
                .cost
                .iterations,
            8
        );
        let scl = compile(SOURCE, target).unwrap();
        assert_eq!(
            scl,
            include_str!("../../../docs/snapshots/loops.scl").replace("\r\n", "\n")
        );
        assert_eq!(scl, compile(SOURCE, target).unwrap());
        assert!(!scl.contains("FOR "));
    }
}
#[test]
fn loop_state_cycles_remain_isolated_and_observe_immediate_writes() {
    for target in [Target::S7_1200, Target::S7_1500] {
        let module = check(SOURCE, target).unwrap();
        let mut ir = Interpreter::new(&module);
        let mut objects = [native::FILTER_A, native::FILTER_B];
        for round in 0..8 {
            for input in [i16::MIN, -1, 0, 1, i16::MAX] {
                for skip in [false, true] {
                    let id = round % 2;
                    assert_eq!(
                        ir.call(id, &[Value::Int(input), Value::Bool(skip)]),
                        Value::Int(objects[id].update(input, skip))
                    );
                    for (i, object) in objects.iter().enumerate() {
                        assert_eq!(ir.states[i], [Value::Int(native::state(object))]);
                    }
                }
            }
        }
    }
}
#[test]
fn zero_one_max_repeat_and_scoped_validation_have_exact_costs() {
    let mut snapshot = String::new();
    for count in [0, 1, 32] {
        let source = format!(
            "fn f()->bool{{let mut value=false;for _ in 0..{count}{{value=!value;}}value}}"
        );
        let module = check(&source, Target::S7_1500).unwrap();
        assert_eq!(scalar(&module, "f", &[]), Value::Bool(count % 2 != 0));
        let cost = module.execution[0].cost;
        assert_eq!(
            (
                cost.iterations,
                cost.calls,
                cost.aggregate_cells,
                cost.steps,
                cost.call_depth
            ),
            (count, 0, 0, 5 + 3 * count, 1)
        );
        snapshot += &format!(
            "trip={count} iterations={} calls={} aggregate_cells={} steps={} call_depth={}\n",
            cost.iterations, cost.calls, cost.aggregate_cells, cost.steps, cost.call_depth
        );
    }
    assert_eq!(
        snapshot,
        include_str!("../../../docs/snapshots/execution-bounds.txt").replace("\r\n", "\n")
    );
    for source in [
        "fn f()->bool{for _ in 0..0{let a=unknown();}true}",
        "fn f()->bool{for _ in 0..0{return true;}false}",
        "fn f()->bool{for _ in 0..0{let a:[i16;33]=[0i16;33];}true}",
        "fn f()->bool{for _ in 0..1{let inner=true;}inner}",
    ] {
        assert!(analyze(source).is_err());
    }
}
#[test]
fn unsupported_loop_shapes_and_nesting_fail_with_locations() {
    let source = "fn f()->bool{let mut b=false;for _ in 0..2{b=!b;}b}";
    for (from, to) in [
        ("for _ in 0..2", "for i in 0..2"),
        ("0..2", "1..2"),
        ("0..2", "0..=2"),
        ("0..2", "0..33"),
        ("0..2", "0..(1+1)"),
        ("0..2", "0..-1"),
        ("0..2", "0..2u32"),
        ("for _ in 0..2", "while true"),
        ("for _ in 0..2", "loop"),
        ("for _ in 0..2", "'label: for _ in 0..2"),
        ("b=!b;", "break;"),
        ("b=!b;", "continue;"),
        ("b=!b;", "if b{return false;}"),
        ("b=!b;", "for _ in 0..1{for _ in 0..1{b=!b;}}"),
        ("0..2", "0..b"),
    ] {
        let invalid = source.replace(from, to);
        assert_ne!(invalid, source);
        let error = analyze(&invalid).unwrap_err();
        assert!(error.location.line > 0);
    }
    assert!(check(&source.replace("0..2", "0usize..2usize"), Target::S7_1500).is_ok());
}
fn budget_failure(source: &str) {
    let error = analyze(source).unwrap_err();
    assert_eq!(error.code, "OXIDE-E0010", "{error:?}");
    assert!(error.location.line > 0);
    assert!(error.message.contains("execution expansion"), "{error:?}");
}
#[test]
fn iteration_call_step_aggregate_and_module_budgets_are_enforced() {
    budget_failure("fn f()->bool{let mut b=false;for _ in 0..32{for _ in 0..8{b=!b;}}b}");
    for calls in [4, 5] {
        let body = "b=leaf();".repeat(calls);
        let source = format!(
            "fn leaf()->bool{{true}}fn f()->bool{{let mut b=false;for _ in 0..32{{{body}}}b}}"
        );
        if calls == 4 {
            let m = analyze(&source).unwrap();
            assert_eq!(
                m.execution
                    .iter()
                    .find(|b| b.entry == "f")
                    .unwrap()
                    .cost
                    .calls,
                128
            );
        } else {
            budget_failure(&source);
        }
    }
    let step_source = format!(
        "fn f()->bool{{let mut b=false;for _ in 0..8{{for _ in 0..8{{{}}}}}b}}",
        "b=!b;".repeat(24)
    );
    budget_failure(&step_source);
    let aggregate = "fn f()->i16{let mut r=0i16;for _ in 0..32{let a=[7i16;32];let b=a;let c=b;let d=c;r=d[0];}r}";
    budget_failure(aggregate);
    assert!(analyze(&aggregate.replace("0..32", "0..16")).is_ok());
    let function = |n| {
        format!(
            "fn f{n}()->bool{{let mut b=false;for _ in 0..8{{for _ in 0..8{{{}}}}}b}}",
            "b=!b;".repeat(17)
        )
    };
    let two = format!("{}{}", function(0), function(1));
    assert!(analyze(&two).is_ok());
    budget_failure(&format!("{two}{}", function(2)));
}
#[test]
fn transitive_calls_depth_and_recursion_cannot_hide_work_expansion() {
    let mut dag = "fn f0()->bool{true}".to_string();
    for n in 1..=7 {
        dag += &format!("fn f{n}()->bool{{f{}()&&f{}()}}", n - 1, n - 1);
    }
    budget_failure(&dag);
    let mut chain = "fn f0()->bool{true}".to_string();
    for n in 1..16 {
        chain += &format!("fn f{n}()->bool{{f{}()}}", n - 1);
    }
    let module = analyze(&chain).unwrap();
    assert_eq!(module.execution.last().unwrap().cost.call_depth, 16);
    chain += "fn f16()->bool{f15()}";
    budget_failure(&chain);
    let transitive = "fn leaf()->bool{true}fn helper()->bool{leaf()&&leaf()&&leaf()&&leaf()}fn f()->bool{let mut b=false;for _ in 0..32{b=helper();}b}";
    budget_failure(transitive);
    let shared_names = "fn update()->bool{true} #[oxideplc::function_block] struct A{s:bool} impl A{const fn new()->Self{Self{s:false}} #[oxideplc::cycle] fn update(&mut self)->bool{for _ in 0..1{self.s=update();}self.s}} #[oxideplc::function_block] struct B{s:bool} impl B{const fn new()->Self{Self{s:false}} #[oxideplc::cycle] fn update(&mut self)->bool{for _ in 0..2{self.s=update();}self.s}}";
    let module = analyze(shared_names).unwrap();
    assert_eq!(
        module
            .execution
            .iter()
            .map(|b| (b.entry.as_str(), b.cost.iterations, b.cost.calls))
            .collect::<Vec<_>>(),
        [("update", 0, 0), ("A", 1, 1), ("B", 2, 2)]
    );
    let recursion = "fn f()->bool{for _ in 0..0{let b=f();}true}";
    assert_eq!(analyze(recursion).unwrap_err().code, "OXIDE-E0008");
}
