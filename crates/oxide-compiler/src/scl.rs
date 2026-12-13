use crate::ir::*;
use crate::source_map::{Compilation, Emission};
use std::fmt::Write;

fn ty(t: Type, records: &[Record]) -> String {
    match t {
        Type::Bool => "Bool".into(),
        Type::I16 | Type::Enum(_) => "Int".into(),
        Type::Array { element, length } => {
            format!("Array[0..{}] of {}", length - 1, ty(element.ty(), records))
        }
        Type::Record(id) => format!("\"{}\"", function(&records[id].name)),
    }
}
// Prefixes avoid target keywords; numbered variables avoid case collisions.
fn function(name: &str) -> String {
    format!("ox_{name}")
}
fn initial(value: InitialValue) -> String {
    match value {
        InitialValue::Bool(b) => if b { "TRUE" } else { "FALSE" }.into(),
        InitialValue::Integer(n) => format!("INT#{n}"),
        InitialValue::Enum { variant, .. } => format!("INT#{variant}"),
    }
}
fn expr(e: &Expression) -> String {
    match &e.kind {
        ExpressionKind::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
        ExpressionKind::Integer(n) => format!("INT#{n}"),
        ExpressionKind::Enum { variant, .. } => format!("INT#{variant}"),
        ExpressionKind::Index { base, index } => format!("{}[{index}]", expr(base)),
        ExpressionKind::Field { base, field } => format!("{}.f{field}", expr(base)),
        ExpressionKind::State(id) => format!("#s{id}"),
        ExpressionKind::Variable(id) => format!("#v{id}"),
        ExpressionKind::Not(e) => format!("(NOT {})", expr(e)),
        ExpressionKind::Binary(op, a, b) => {
            let op = match op {
                Binary::Add => "+",
                Binary::Subtract => "-",
                Binary::Multiply => "*",
                Binary::Divide => "/",
                Binary::Equal => "=",
                Binary::NotEqual => "<>",
                Binary::Less => "<",
                Binary::LessEqual => "<=",
                Binary::Greater => ">",
                Binary::GreaterEqual => ">=",
            };
            format!("({} {op} {})", expr(a), expr(b))
        }
        ExpressionKind::Call {
            function: name,
            arguments,
        } => {
            let args = arguments
                .iter()
                .enumerate()
                .map(|(id, e)| format!("v{id} := {}", expr(e)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("\"{}\"({args})", function(name))
        }
    }
}
fn statements(out: &mut Emission, body: &[Statement], result: &str, depth: usize) {
    let indent = "    ".repeat(depth);
    for statement in body {
        let start = out.position();
        match statement {
            Statement::Repeat {
                iterations,
                body,
                source_range,
            } => {
                writeln!(
                    out,
                    "{indent}// Bounded repeat: {iterations} iterations, fully expanded."
                )
                .unwrap();
                out.record(start, *source_range, "repeat");
                for _ in 0..*iterations {
                    statements(out, body, result, depth);
                }
            }
            Statement::AssignField {
                variable,
                path,
                value,
            } => {
                let suffix: String = path
                    .iter()
                    .map(|p| match p {
                        Projection::Field(id) => format!(".f{id}"),
                        Projection::Index(i) => format!("[{i}]"),
                    })
                    .collect();
                writeln!(out, "{indent}#v{variable}{suffix} := {};", expr(value)).unwrap();
                out.record(start, value.source_range, "expression");
            }
            Statement::StateAssign { field, value } => {
                writeln!(out, "{indent}#s{field} := {};", expr(value)).unwrap();
                out.record(start, value.source_range, "expression");
            }
            Statement::Assign { variable, value } => {
                writeln!(out, "{indent}#v{variable} := {};", expr(value)).unwrap();
                out.record(start, value.source_range, "expression");
            }
            Statement::Return(value) => {
                writeln!(out, "{indent}#{result} := {};", expr(value)).unwrap();
                writeln!(out, "{indent}RETURN;").unwrap();
                out.record(start, value.source_range, "return");
            }
            Statement::If {
                condition,
                then_body,
                else_body,
            } => {
                writeln!(out, "{indent}IF {} THEN", expr(condition)).unwrap();
                out.record(start, condition.source_range, "condition");
                statements(out, then_body, result, depth + 1);
                if !else_body.is_empty() {
                    let start = out.position();
                    writeln!(out, "{indent}ELSE").unwrap();
                    out.record(start, condition.source_range, "control");
                    statements(out, else_body, result, depth + 1);
                }
                let start = out.position();
                writeln!(out, "{indent}END_IF;").unwrap();
                out.record(start, condition.source_range, "control");
            }
        }
    }
}
pub(crate) fn emit(module: &Module, mapped: bool) -> Compilation {
    let mut out = Emission::new(
        "// Generated by OxidePLC. Experimental; validate in TIA Portal before use.\n",
        mapped,
    );
    fn emit_type(
        id: usize,
        module: &Module,
        out: &mut Emission,
        done: &mut std::collections::BTreeSet<usize>,
    ) {
        if !done.insert(id) {
            return;
        }
        let record = &module.records[id];
        for field in &record.fields {
            if let Type::Record(child) = field.ty {
                emit_type(child, module, out, done);
            }
        }
        writeln!(
            out,
            "\nTYPE \"{}\"\nVERSION : 0.1\nSTRUCT",
            function(&record.name)
        )
        .unwrap();
        for field in &record.fields {
            writeln!(
                out,
                "    f{} : {};",
                field.id,
                ty(field.ty, &module.records)
            )
            .unwrap();
        }
        writeln!(out, "END_STRUCT;\nEND_TYPE").unwrap();
    }
    let mut done = std::collections::BTreeSet::new();
    for id in 0..module.records.len() {
        emit_type(id, module, &mut out, &mut done);
    }
    for enumeration in &module.enums {
        for (tag, name) in enumeration.variants.iter().enumerate() {
            writeln!(out, "// Enum {}::{name} = INT#{tag}", enumeration.name).unwrap();
        }
    }
    for f in &module.functions {
        writeln!(
            out,
            "\nFUNCTION \"{}\" : {}",
            function(&f.name),
            ty(f.result, &module.records)
        )
        .unwrap();
        writeln!(out, "VERSION : 0.1").unwrap();
        if !f.parameters.is_empty() {
            writeln!(out, "VAR_INPUT").unwrap();
            for p in &f.parameters {
                writeln!(out, "    v{} : {};", p.id, ty(p.ty, &module.records)).unwrap();
            }
            writeln!(out, "END_VAR").unwrap();
        }
        if !f.locals.is_empty() {
            writeln!(out, "VAR_TEMP").unwrap();
            for v in &f.locals {
                writeln!(out, "    v{} : {};", v.id, ty(v.ty, &module.records)).unwrap();
            }
            writeln!(out, "END_VAR").unwrap();
        }
        writeln!(out, "BEGIN").unwrap();
        statements(&mut out, &f.body, &function(&f.name), 1);
        writeln!(out, "END_FUNCTION").unwrap();
    }
    for block in &module.blocks {
        let cycle = &block.cycle;
        writeln!(out, "\nFUNCTION_BLOCK \"{}\"", function(&block.name)).unwrap();
        writeln!(out, "VERSION : 0.1").unwrap();
        if !cycle.parameters.is_empty() {
            writeln!(out, "VAR_INPUT").unwrap();
            for p in &cycle.parameters {
                writeln!(out, "    v{} : {};", p.id, ty(p.ty, &module.records)).unwrap();
            }
            writeln!(out, "END_VAR").unwrap();
        }
        writeln!(
            out,
            "VAR_OUTPUT\n    result : {};{}\nEND_VAR",
            ty(cycle.result, &module.records),
            if block.fields.iter().any(|f| matches!(f.ty, Type::Enum(_))) {
                "\n    enum_valid : Bool;"
            } else {
                ""
            }
        )
        .unwrap();
        writeln!(out, "VAR").unwrap();
        for field in &block.fields {
            let start = out.position();
            writeln!(
                out,
                "    s{} : {} := {};",
                field.id,
                ty(field.ty, &module.records),
                initial(field.initial)
            )
            .unwrap();
            out.record(start, field.initial_range, "initialization");
        }
        writeln!(out, "END_VAR").unwrap();
        if !cycle.locals.is_empty() {
            writeln!(out, "VAR_TEMP").unwrap();
            for local in &cycle.locals {
                writeln!(
                    out,
                    "    v{} : {};",
                    local.id,
                    ty(local.ty, &module.records)
                )
                .unwrap();
            }
            writeln!(out, "END_VAR").unwrap();
        }
        writeln!(out, "BEGIN").unwrap();
        if block.fields.iter().any(|f| matches!(f.ty, Type::Enum(_))) {
            let origin = block
                .fields
                .iter()
                .find(|f| matches!(f.ty, Type::Enum(_)))
                .unwrap()
                .source_range;
            let start = out.position();
            writeln!(out, "    #enum_valid := FALSE;").unwrap();
            out.record(start, origin, "enum_validation");
            for field in &block.fields {
                if let Type::Enum(id) = field.ty {
                    let start = out.position();
                    writeln!(out,"    IF (#s{} < INT#0) OR (#s{} >= INT#{}) THEN\n        RETURN;\n    END_IF;",field.id,field.id,module.enums[id].variants.len()).unwrap();
                    out.record(start, field.source_range, "enum_validation");
                }
            }
            let start = out.position();
            writeln!(out, "    #enum_valid := TRUE;").unwrap();
            out.record(start, origin, "enum_validation");
        }
        statements(&mut out, &cycle.body, "result", 1);
        writeln!(out, "END_FUNCTION_BLOCK").unwrap();
    }
    // Emit definitions first, then roots in declaration order. Linking uses typed
    // block identity, never source text or inferred global storage.
    for instance in &module.instances {
        let block = &module.blocks[instance.block];
        writeln!(out, "\nDATA_BLOCK \"{}\"", function(&instance.name)).unwrap();
        writeln!(out, "VERSION : 0.1\n\"{}\"\nBEGIN", function(&block.name)).unwrap();
        for field in &block.fields {
            let start = out.position();
            writeln!(out, "    s{} := {};", field.id, initial(field.initial)).unwrap();
            out.record(start, field.initial_range, "initialization");
        }
        writeln!(out, "END_DATA_BLOCK").unwrap();
    }
    out.result
}
