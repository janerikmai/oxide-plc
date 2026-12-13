use oxide_compiler::{Target, check, compile, ir::*};
use std::collections::BTreeMap;
use syn::spanned::Spanned;

const TARGET: Target = Target::S7_1500;
const MOTOR: &str = include_str!("../../../examples/valid/motor_control.rs");
const ARITHMETIC: &str = include_str!("../../../examples/valid/arithmetic.rs");
#[path = "../../../examples/valid/arithmetic.rs"]
mod native_arithmetic;
#[allow(clippy::let_and_return)]
#[path = "../../../examples/valid/branches.rs"]
mod native_branches;
#[path = "../../../examples/valid/motor_control.rs"]
mod native_motor;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    Bool(bool),
    Int(i16),
}
fn eval(
    e: &Expression,
    vars: &BTreeMap<usize, Value>,
    module: &Module,
    calls: &mut Vec<String>,
) -> Value {
    match &e.kind {
        ExpressionKind::Index { .. } => panic!("scalar oracle received array"),
        ExpressionKind::Field { .. } => panic!("scalar oracle received aggregate"),
        ExpressionKind::State(_) => panic!("stateless oracle received state"),
        ExpressionKind::Enum { .. } => panic!("scalar oracle received enum"),
        ExpressionKind::Bool(b) => Value::Bool(*b),
        ExpressionKind::Integer(n) => Value::Int(*n),
        ExpressionKind::Variable(id) => vars[id],
        ExpressionKind::Not(e) => {
            let Value::Bool(b) = eval(e, vars, module, calls) else {
                panic!("expected bool")
            };
            Value::Bool(!b)
        }
        ExpressionKind::Call {
            function,
            arguments,
        } => {
            let args = arguments
                .iter()
                .map(|a| eval(a, vars, module, calls))
                .collect::<Vec<_>>();
            execute(module, function, &args, calls)
        }
        ExpressionKind::Binary(op, a, b) => {
            let a = eval(a, vars, module, calls);
            let b = eval(b, vars, module, calls);
            match (op, a, b) {
                (Binary::Equal, a, b) => Value::Bool(a == b),
                (Binary::NotEqual, a, b) => Value::Bool(a != b),
                (op, Value::Int(a), Value::Int(b)) => match op {
                    Binary::Add => Value::Int(a.checked_add(b).unwrap()),
                    Binary::Subtract => Value::Int(a.checked_sub(b).unwrap()),
                    Binary::Multiply => Value::Int(a.checked_mul(b).unwrap()),
                    Binary::Divide => Value::Int(a.checked_div(b).unwrap()),
                    Binary::Less => Value::Bool(a < b),
                    Binary::LessEqual => Value::Bool(a <= b),
                    Binary::Greater => Value::Bool(a > b),
                    Binary::GreaterEqual => Value::Bool(a >= b),
                    _ => unreachable!(),
                },
                _ => panic!("invalid IR types"),
            }
        }
    }
}
fn body(
    statements: &[Statement],
    vars: &mut BTreeMap<usize, Value>,
    module: &Module,
    calls: &mut Vec<String>,
) -> Option<Value> {
    for s in statements {
        match s {
            Statement::Repeat {
                iterations,
                body: repeated,
                ..
            } => {
                for _ in 0..*iterations {
                    if let Some(value) = body(repeated, vars, module, calls) {
                        return Some(value);
                    }
                }
            }
            Statement::AssignField { .. } => panic!("scalar oracle received aggregate"),
            Statement::StateAssign { .. } => panic!("stateless oracle received state"),
            Statement::Assign { variable, value } => {
                let v = eval(value, vars, module, calls);
                vars.insert(*variable, v);
            }
            Statement::Return(e) => return Some(eval(e, vars, module, calls)),
            Statement::If {
                condition,
                then_body,
                else_body,
            } => {
                let Value::Bool(b) = eval(condition, vars, module, calls) else {
                    panic!("invalid condition")
                };
                if let Some(result) =
                    body(if b { then_body } else { else_body }, vars, module, calls)
                {
                    return Some(result);
                }
            }
        }
    }
    None
}
fn execute(module: &Module, name: &str, args: &[Value], calls: &mut Vec<String>) -> Value {
    calls.push(name.into());
    let f = module.functions.iter().find(|f| f.name == name).unwrap();
    let mut vars = f
        .parameters
        .iter()
        .zip(args)
        .map(|(p, v)| (p.id, *v))
        .collect();
    body(&f.body, &mut vars, module, calls).expect("must return")
}
fn assert_snapshot(actual: &str, snapshot: &str) {
    // Normalize checkout line endings, retaining exact snapshot body comparisons.
    let snapshot = snapshot.replace("\r\n", "\n");
    let (_, expected) = snapshot
        .split_once("\n---\n")
        .expect("snapshot metadata header");
    assert_eq!(actual, expected);
}

#[test]
fn motor_snapshot_and_determinism() {
    let output = compile(MOTOR, TARGET).unwrap();
    assert_snapshot(
        &(output),
        include_str!("snapshots/compiler__motor_control.snap"),
    );
    assert_snapshot(
        &output,
        &include_str!("snapshots/compiler__motor_control.snap")
            .replace("\r\n", "\n")
            .replace('\n', "\r\n"),
    );
    assert_eq!(output, compile(MOTOR, Target::S7_1200).unwrap());
    for _ in 0..10 {
        assert_eq!(output, compile(MOTOR, TARGET).unwrap());
    }
}
#[test]
fn arithmetic_and_branch_snapshots() {
    assert_snapshot(
        &(compile(ARITHMETIC, TARGET).unwrap()),
        include_str!("snapshots/compiler__arithmetic.snap"),
    );
    assert_snapshot(
        &(compile(include_str!("../../../examples/valid/branches.rs"), TARGET).unwrap()),
        include_str!("snapshots/compiler__branches.snap"),
    );
}
#[test]
fn exhaustive_boolean_equivalence() {
    let module = check(MOTOR, TARGET).unwrap();
    for start in [false, true] {
        for stop in [false, true] {
            for fault in [false, true] {
                assert_eq!(
                    execute(
                        &module,
                        "motor_control",
                        &[Value::Bool(start), Value::Bool(stop), Value::Bool(fault)],
                        &mut vec![]
                    ),
                    Value::Bool(native_motor::motor_control(start, stop, fault))
                );
            }
        }
    }
}
#[test]
fn exhaustive_i16_equivalence() {
    let module = check(ARITHMETIC, TARGET).unwrap();
    let branches = check(include_str!("../../../examples/valid/branches.rs"), TARGET).unwrap();
    for value in i16::MIN..=i16::MAX {
        for enabled in [false, true] {
            let args = [Value::Int(value), Value::Bool(enabled)];
            assert_eq!(
                execute(&module, "scaled", &args, &mut vec![]),
                Value::Int(native_arithmetic::scaled(value, enabled))
            );
            assert_eq!(
                execute(
                    &branches,
                    "choose",
                    &[Value::Bool(enabled), Value::Int(value)],
                    &mut vec![]
                ),
                Value::Int(native_branches::choose(enabled, value))
            );
        }
        assert_eq!(
            execute(&module, "threshold", &[Value::Int(value)], &mut vec![]),
            Value::Bool(native_arithmetic::threshold(value))
        );
    }
}
#[test]
fn short_circuit_and_argument_order() {
    let module = check("fn first() -> bool { true } fn second() -> bool { false } fn both(a: bool, b: bool) -> bool { a && b } fn run(flag: bool) -> bool { flag || both(first(), second()) }", TARGET).unwrap();
    let mut calls = vec![];
    assert_eq!(
        execute(&module, "run", &[Value::Bool(true)], &mut calls),
        Value::Bool(true)
    );
    assert_eq!(calls, ["run"]);
    calls.clear();
    assert_eq!(
        execute(&module, "run", &[Value::Bool(false)], &mut calls),
        Value::Bool(false)
    );
    assert_eq!(calls, ["run", "first", "second", "both"]);
    assert_snapshot(&(compile("fn first() -> bool { true } fn second() -> bool { false } fn both(a: bool, b: bool) -> bool { a && b } fn run(flag: bool) -> bool { flag || both(first(), second()) }", TARGET).unwrap()), include_str!("snapshots/compiler__calls.snap"));
}
#[test]
fn rejects_unsupported_and_invalid_programs() {
    let cases = [
        ("", "OXIDE-E0002"),
        ("fn broken(", "OXIDE-E0001"),
        ("use std::fs; fn f() -> bool { true }", "OXIDE-E0002"),
        ("#[cfg(any())] fn f() -> bool { true }", "OXIDE-E0002"),
        (
            "fn f() -> bool { #[cfg(any())] let a = true; a }",
            "OXIDE-E0002",
        ),
        ("unsafe fn f() -> bool { true }", "OXIDE-E0002"),
        ("async fn f() -> bool { true }", "OXIDE-E0002"),
        ("fn f<T>() -> bool { true }", "OXIDE-E0002"),
        ("fn f(a: &bool) -> bool { true }", "OXIDE-E0003"),
        ("fn f(a: f32) -> bool { true }", "OXIDE-E0003"),
        ("fn f() { true }", "OXIDE-E0003"),
        ("fn f() -> bool { let a = vec![true]; true }", "OXIDE-E0002"),
        ("fn f() -> bool { loop {} }", "OXIDE-E0002"),
        ("fn f() -> bool { std::process::exit(0) }", "OXIDE-E0002"),
        ("fn f() -> bool { 1 }", "OXIDE-E0003"),
        ("fn f(a: bool) -> bool { a + false }", "OXIDE-E0003"),
        ("fn f() -> i16 { 1u16 }", "OXIDE-E0003"),
        ("fn f() -> i16 { 32768 }", "OXIDE-E0007"),
        ("fn f() -> i16 { -32769 }", "OXIDE-E0007"),
        ("fn f(a: i16) -> i16 { a + 1 }", "OXIDE-E0007"),
        ("fn f(a: i16) -> i16 { a - 1 }", "OXIDE-E0007"),
        ("fn f(a: i16) -> i16 { a * 2 }", "OXIDE-E0007"),
        ("fn f(a: i16) -> i16 { a / -1 }", "OXIDE-E0007"),
        ("fn f(a: i16, b: i16) -> i16 { a / b }", "OXIDE-E0007"),
        ("fn f() -> i16 { 1 / 0 }", "OXIDE-E0007"),
        ("fn f() -> i16 { 1 % 2 }", "OXIDE-E0002"),
        ("fn f() -> bool { missing }", "OXIDE-E0006"),
        ("fn f() -> bool { missing() }", "OXIDE-E0006"),
        ("fn f() -> bool { f(true) }", "OXIDE-E0003"),
        ("fn f() -> bool { f() }", "OXIDE-E0008"),
        (
            "fn f() -> bool { g() } fn g() -> bool { f() }",
            "OXIDE-E0008",
        ),
        (
            "fn f() -> bool { true } fn F() -> bool { false }",
            "OXIDE-E0004",
        ),
        (
            "fn f() -> bool { let a = true; let a = false; a }",
            "OXIDE-E0004",
        ),
        (
            "fn f() -> bool { let a = true; a = false; a }",
            "OXIDE-E0006",
        ),
        ("fn f() -> bool { let a: bool; a }", "OXIDE-E0005"),
        (
            "fn f(a: bool) -> bool { if a { return true; } }",
            "OXIDE-E0005",
        ),
        ("fn f() -> bool { return true; false }", "OXIDE-E0005"),
        (
            "fn f(a: bool) -> bool { if a { let x = true; } x }",
            "OXIDE-E0006",
        ),
        ("fn f(mut a: bool) -> bool { a }", "OXIDE-E0002"),
        (
            "fn f() -> bool { let a = if true { true }; a }",
            "OXIDE-E0005",
        ),
    ];
    for (source, code) in cases {
        let d = check(source, TARGET).expect_err(source);
        assert_eq!(d.code, code, "{source}: {d}");
        assert!(d.location.line > 0 && d.location.column > 0);
    }
}
#[test]
fn diagnostic_snapshot() {
    let source = include_str!("../../../examples/invalid/overflow.rs");
    assert_snapshot(
        &(check(source, TARGET)
            .unwrap_err()
            .render("overflow.rs", source)),
        include_str!("snapshots/compiler__overflow_diagnostic.snap"),
    );
}
#[test]
fn syntax_budgets_are_enforced() {
    assert_eq!(
        check(&" ".repeat(oxide_compiler::MAX_SOURCE_BYTES + 1), TARGET)
            .unwrap_err()
            .code,
        "OXIDE-E0001"
    );
    assert_eq!(
        check(
            &format!(
                "fn f() -> bool {{ {}true{} }}",
                "(".repeat(40),
                ")".repeat(40)
            ),
            TARGET
        )
        .unwrap_err()
        .code,
        "OXIDE-E0010"
    );
    assert_eq!(
        check(
            &format!("fn f() -> bool {{ {}true }}", "!".repeat(600)),
            TARGET
        )
        .unwrap_err()
        .code,
        "OXIDE-E0010"
    );
    assert_eq!(
        check(
            &format!("fn f() -> bool {{ {}true }}", "!".repeat(80)),
            TARGET
        )
        .unwrap_err()
        .code,
        "OXIDE-E0010"
    );
}
#[test]
fn bounded_arithmetic_and_literal_formats() {
    for expression in [
        "-32768",
        "32767",
        "0x7fff",
        "0b101i16",
        "(4 + 8) * 2 - 1",
        "-7 / 2",
        "7 / -2",
    ] {
        check(&format!("fn f() -> i16 {{ {expression} }}"), TARGET).unwrap();
    }
    let module = check("fn f(a: i16) -> i16 { (a / 2 + 10) * 1 }", TARGET).unwrap();
    for a in [i16::MIN, -32767, -3, -1, 0, 1, 3, i16::MAX] {
        assert_eq!(
            execute(&module, "f", &[Value::Int(a)], &mut vec![]),
            Value::Int(a / 2 + 10)
        );
    }
}

#[test]
fn binary_operands_capture_values_before_right_side_effects() {
    let source =
        "fn f() -> bool { let mut a = true; a == if true { a = false; false } else { false } }";
    let module = check(source, TARGET).unwrap();
    assert_eq!(execute(&module, "f", &[], &mut vec![]), Value::Bool(false));
    assert_snapshot(
        &(compile(source, TARGET).unwrap()),
        include_str!("snapshots/compiler__operand_order.snap"),
    );
    let source = "fn g() -> bool { true } fn f() -> bool { let g = false; g() }";
    assert_eq!(check(source, TARGET).unwrap_err().code, "OXIDE-E0006");
}

#[test]
fn comments_cannot_hide_unbounded_token_nesting() {
    let source = format!(
        "fn f() -> bool {{ {}true{} }}",
        "/* ) */ (".repeat(150),
        ")".repeat(150)
    );
    assert_eq!(check(&source, TARGET).unwrap_err().code, "OXIDE-E0010");
    let source = format!(
        "fn f() -> bool {{ {}true{} }}",
        "/* ) */ (".repeat(40),
        ")".repeat(40)
    );
    assert_eq!(check(&source, TARGET).unwrap_err().code, "OXIDE-E0010");
}

#[test]
fn rust_2024_identifiers_are_validated_at_every_use_site() {
    let cases = [
        "pub fn gen() -> bool { true }",
        "pub fn f(gen: bool) -> bool { gen }",
        "pub fn f() -> bool { let gen = true; gen }",
        "pub fn f() -> bool { gen() }",
        "pub fn f() -> bool { gen }",
        "pub fn f() -> bool { gen = true; true }",
        "pub fn r#gen() -> bool { true }",
        "pub fn f(r#gen: bool) -> bool { r#gen }",
        "pub fn f() -> bool { let r#gen = true; r#gen }",
        "pub fn f() -> bool { r#gen() }",
        "pub fn f() -> bool { r#gen }",
        "pub fn f() -> bool { r#gen = true; true }",
    ];
    for source in cases {
        let d = check(source, TARGET).expect_err(source);
        assert_eq!(d.code, "OXIDE-E0004", "{source}: {d}");
        assert_eq!(d.location.line, 1);
        let identifier = if source.contains("r#gen") {
            "r#gen"
        } else {
            "gen"
        };
        assert_eq!(
            d.location.column,
            source.find(identifier).unwrap() + 1,
            "{source}: {d}"
        );
    }
    let d = check("\nfn f() -> bool {\n    gen()\n}", TARGET).unwrap_err();
    assert_eq!(
        (d.code, d.location.line, d.location.column),
        ("OXIDE-E0004", 3, 5)
    );
    for name in ["gen_value", "generate", "_gen", "Gen"] {
        let source = format!(
            "fn {name}() -> bool {{ true }} fn f() -> bool {{ let value = {name}(); value }}"
        );
        check(&source, TARGET).unwrap();
        let source =
            format!("fn f({name}: bool) -> bool {{ let {name}_local = {name}; {name}_local }}");
        check(&source, TARGET).unwrap();
    }
    // These keywords are already rejected by syn; do not loosen that boundary.
    for name in ["async", "await", "dyn", "try"] {
        assert!(check(&format!("fn {name}() -> bool {{ true }}"), TARGET).is_err());
    }
}

// Keep each parsed module below the documented 512-token source budget.
#[allow(non_snake_case, clippy::let_and_return)]
#[path = "fixtures/semantics.rs"]
mod native_semantics;

fn semantic_module(entry: &str) -> Module {
    let source = include_str!("fixtures/semantics.rs");
    let file = syn::parse_file(source).unwrap();
    let functions: Vec<_> = file
        .items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Fn(f) => Some(f),
            _ => None,
        })
        .collect();
    let mut selected = String::new();
    for f in functions {
        if [
            entry,
            "left_marker",
            "right_marker",
            "third_marker",
            "observe",
            "combine",
            "shadow_target",
        ]
        .contains(&f.sig.ident.to_string().as_str())
        {
            let start = f.span().start();
            let end = f.span().end();
            let lines: Vec<_> = source.lines().collect();
            selected.push_str(&lines[start.line - 1..end.line].join("\n"));
            selected.push('\n');
        }
    }
    check(&selected, TARGET).unwrap()
}

#[test]
fn mutation_and_scope_regressions_match_native_rust() {
    type Native = fn(bool, bool, bool) -> i16;
    let cases: [(&str, Native); 5] = [
        ("and_mutations", native_semantics::and_mutations),
        ("or_mutations", native_semantics::or_mutations),
        (
            "comparison_mutations",
            native_semantics::comparison_mutations,
        ),
        ("argument_mutations", native_semantics::argument_mutations),
        ("scoped_returns", native_semantics::scoped_returns),
    ];
    for (name, native) in cases {
        let module = semantic_module(name);
        for initial in [false, true] {
            for left in [false, true] {
                for right in [false, true] {
                    let mut calls = vec![];
                    let result = execute(
                        &module,
                        name,
                        &[Value::Bool(initial), Value::Bool(left), Value::Bool(right)],
                        &mut calls,
                    );
                    assert_eq!(
                        result,
                        Value::Int(native(initial, left, right)),
                        "{name}({initial}, {left}, {right})"
                    );
                    let mut expected = vec![name];
                    match name {
                        "and_mutations" | "or_mutations" => {
                            expected.push("left_marker");
                            if (name == "and_mutations" && left)
                                || (name == "or_mutations" && !left)
                            {
                                expected.push("right_marker");
                            }
                        }
                        "comparison_mutations" => expected.extend(["left_marker", "right_marker"]),
                        "argument_mutations" => expected.extend([
                            "left_marker",
                            "right_marker",
                            "third_marker",
                            "combine",
                        ]),
                        "scoped_returns" => {}
                        _ => unreachable!(),
                    }
                    expected.push("observe");
                    assert_eq!(calls, expected, "{name}({initial}, {left}, {right})");
                }
            }
        }
    }
}

#[test]
fn names_respect_rust_scope_and_target_collision_rules() {
    let module = semantic_module("initializer_call");
    let mut calls = vec![];
    assert_eq!(
        execute(&module, "initializer_call", &[], &mut calls),
        Value::Bool(native_semantics::initializer_call())
    );
    assert_eq!(calls, ["initializer_call", "shadow_target"]);
    let module = semantic_module("case_distinct_locals");
    for a in [false, true] {
        for b in [false, true] {
            assert_eq!(
                execute(
                    &module,
                    "case_distinct_locals",
                    &[Value::Bool(a), Value::Bool(b)],
                    &mut vec![]
                ),
                Value::Bool(native_semantics::case_distinct_locals(a, b))
            );
        }
    }
    for (source, code) in [
        (
            "fn g() -> bool { true } fn f() -> bool { let g = g(); g() }",
            "OXIDE-E0006",
        ),
        (
            "fn f() -> bool { true } fn F() -> bool { false }",
            "OXIDE-E0004",
        ),
        (
            "fn f(a: bool) -> bool { let x = if a { let inner = true; inner } else { false }; inner }",
            "OXIDE-E0006",
        ),
        (
            "fn f() -> bool { let x = true; let x = false; x }",
            "OXIDE-E0004",
        ),
        ("fn f() -> bool { (true }", "OXIDE-E0001"),
        ("#[cfg(any())] fn f() -> bool { true }", "OXIDE-E0002"),
        ("fn f() -> bool { unsafe { true } }", "OXIDE-E0002"),
    ] {
        let diagnostic = check(source, TARGET).unwrap_err();
        assert_eq!(diagnostic.code, code, "{source}");
        assert!(diagnostic.location.line > 0 && diagnostic.location.column > 0);
    }
}

#[test]
fn arithmetic_boundary_matrix_matches_native_rust() {
    let source = "fn positive(a: i16) -> i16 { a / 2 } fn negative(a: i16) -> i16 { a / -2 } fn minimum(a: i16) -> i16 { a / -32768 } fn scaled(a: i16) -> i16 { (a / 2 + 10) * 1 }";
    let module = check(source, TARGET).unwrap();
    for a in [
        i16::MIN,
        i16::MIN + 1,
        -3,
        -1,
        0,
        1,
        3,
        i16::MAX - 1,
        i16::MAX,
    ] {
        for (name, expected) in [
            ("positive", a / 2),
            ("negative", a / -2),
            ("minimum", a / i16::MIN),
            ("scaled", a / 2 + 10),
        ] {
            assert_eq!(
                execute(&module, name, &[Value::Int(a)], &mut vec![]),
                Value::Int(expected)
            );
        }
    }
    for expression in [
        "1 / 0",
        "-32768 / -1",
        "32767 + 1",
        "-32768 - 1",
        "-32768 * -1",
        "a / 0",
        "a / -1",
        "a * 2",
        "a + 1",
        "a - 1",
    ] {
        let source = format!("fn f(a: i16) -> i16 {{ {expression} }}");
        let diagnostic = check(&source, TARGET).unwrap_err();
        assert_eq!(diagnostic.code, "OXIDE-E0007", "{source}");
        assert!(diagnostic.location.line > 0 && diagnostic.location.column > 0);
    }
}
