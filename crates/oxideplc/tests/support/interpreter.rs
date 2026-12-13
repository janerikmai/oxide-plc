#![allow(
    dead_code,
    reason = "shared test oracle entry points serve different integration suites"
)]
//! Test-only execution of validated typed IR; never invoked by compiler analysis.
use oxide_compiler::ir::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(i16),
    Enum { enumeration: usize, variant: i16 },
    Record(Vec<Option<Value>>),
    Array(Vec<Option<Value>>),
}
impl From<InitialValue> for Value {
    fn from(value: InitialValue) -> Self {
        match value {
            InitialValue::Bool(b) => Self::Bool(b),
            InitialValue::Integer(n) => Self::Int(n),
            InitialValue::Enum {
                enumeration,
                variant,
            } => Self::Enum {
                enumeration,
                variant: variant as i16,
            },
        }
    }
}
fn complete(value: &Value) {
    if let Value::Record(fields) | Value::Array(fields) = value {
        for field in fields {
            complete(field.as_ref().expect("uninitialized aggregate read"));
        }
    }
}
fn put(base: &mut Value, path: &[Projection], value: Value) {
    let (fields, index) = match (base, path[0]) {
        (Value::Record(f), Projection::Field(i)) | (Value::Array(f), Projection::Index(i)) => {
            (f, i)
        }
        _ => panic!("invalid typed projection"),
    };
    if path.len() == 1 {
        fields[index] = Some(value);
    } else {
        put(
            fields[index].as_mut().expect("initialized nested value"),
            &path[1..],
            value,
        );
    }
}
fn eval(
    e: &Expression,
    locals: &BTreeMap<usize, Value>,
    state: &[Value],
    module: &Module,
) -> Value {
    match &e.kind {
        ExpressionKind::Enum {
            enumeration,
            variant,
        } => Value::Enum {
            enumeration: *enumeration,
            variant: *variant as i16,
        },
        ExpressionKind::Bool(b) => Value::Bool(*b),
        ExpressionKind::Integer(n) => Value::Int(*n),
        ExpressionKind::Variable(id) => {
            complete(&locals[id]);
            locals[id].clone()
        }
        ExpressionKind::State(id) => state[*id].clone(),
        ExpressionKind::Index { base, index } => {
            let Value::Array(elements) = eval(base, locals, state, module) else {
                panic!("expected array")
            };
            elements[*index].clone().expect("initialized element")
        }
        ExpressionKind::Field { base, field } => {
            let Value::Record(fields) = eval(base, locals, state, module) else {
                panic!("expected record")
            };
            fields[*field].clone().expect("initialized field")
        }
        ExpressionKind::Not(e) => {
            let Value::Bool(b) = eval(e, locals, state, module) else {
                panic!("expected bool")
            };
            Value::Bool(!b)
        }
        ExpressionKind::Call {
            function,
            arguments,
        } => {
            let args: Vec<_> = arguments
                .iter()
                .map(|a| eval(a, locals, state, module))
                .collect();
            let f = module
                .functions
                .iter()
                .find(|f| f.name == *function)
                .unwrap();
            execute(f, &args, &mut [], module)
        }
        ExpressionKind::Binary(op, a, b) => {
            let a = eval(a, locals, state, module);
            let b = eval(b, locals, state, module);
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
                    _ => panic!("invalid arithmetic IR"),
                },
                _ => panic!("invalid typed IR"),
            }
        }
    }
}
fn body(
    statements: &[Statement],
    locals: &mut BTreeMap<usize, Value>,
    state: &mut [Value],
    module: &Module,
) -> Option<Value> {
    for statement in statements {
        match statement {
            Statement::Repeat {
                iterations,
                body: repeated,
                ..
            } => {
                for _ in 0..*iterations {
                    if let Some(value) = body(repeated, locals, state, module) {
                        return Some(value);
                    }
                }
            }
            Statement::AssignField {
                variable,
                path,
                value,
            } => {
                let value = eval(value, locals, state, module);
                put(
                    locals.get_mut(variable).expect("record local allocated"),
                    path,
                    value,
                );
            }
            Statement::Assign { variable, value } => {
                let value = eval(value, locals, state, module);
                locals.insert(*variable, value);
            }
            Statement::StateAssign { field, value } => {
                let value = eval(value, locals, state, module);
                state[*field] = value;
            }
            Statement::Return(value) => return Some(eval(value, locals, state, module)),
            Statement::If {
                condition,
                then_body,
                else_body,
            } => {
                let Value::Bool(condition) = eval(condition, locals, state, module) else {
                    panic!("condition")
                };
                if let Some(value) = body(
                    if condition { then_body } else { else_body },
                    locals,
                    state,
                    module,
                ) {
                    return Some(value);
                }
            }
        }
    }
    None
}
fn execute(function: &Function, args: &[Value], state: &mut [Value], module: &Module) -> Value {
    assert_eq!(function.parameters.len(), args.len());
    let mut locals = function
        .parameters
        .iter()
        .zip(args)
        .map(|(p, v)| (p.id, v.clone()))
        .collect::<BTreeMap<_, _>>();
    for local in &function.locals {
        let empty = match local.ty {
            Type::Record(id) => Some(Value::Record(vec![None; module.records[id].fields.len()])),
            Type::Array { length, .. } => Some(Value::Array(vec![None; length])),
            _ => None,
        };
        if let Some(value) = empty {
            locals.insert(local.id, value);
        }
    }
    body(&function.body, &mut locals, state, module).expect("every path must return")
}
pub struct Interpreter<'a> {
    module: &'a Module,
    pub states: Vec<Vec<Value>>,
}
impl<'a> Interpreter<'a> {
    pub fn new(module: &'a Module) -> Self {
        let states = module
            .instances
            .iter()
            .map(|i| {
                module.blocks[i.block]
                    .fields
                    .iter()
                    .map(|f| f.initial.into())
                    .collect()
            })
            .collect();
        Self { module, states }
    }
    pub fn call(&mut self, instance: usize, inputs: &[Value]) -> Value {
        self.try_call(instance, inputs)
            .expect("valid enum state required")
    }
    pub fn try_call(&mut self, instance: usize, inputs: &[Value]) -> Result<Value, &'static str> {
        let block = &self.module.blocks[self.module.instances[instance].block];
        for field in &block.fields {
            if let Type::Enum(id) = field.ty
                && !matches!(self.states[instance][field.id], Value::Enum { enumeration,variant } if enumeration==id && variant>=0 && (variant as usize)<self.module.enums[id].variants.len())
            {
                return Err("invalid enum state; cycle inhibited");
            }
        }
        Ok(execute(
            &block.cycle,
            inputs,
            &mut self.states[instance],
            self.module,
        ))
    }
    /// Apply a specified logical event; no CPU restart or durable storage.
    pub fn lifecycle(
        &mut self,
        instance: usize,
        event: oxide_compiler::lifecycle::LifecycleEvent,
    ) -> Result<(), &'static str> {
        let block = &self.module.blocks[self.module.instances[instance].block];
        let mut values = self.states[instance]
            .iter()
            .map(|value| match value {
                Value::Bool(v) => Ok(InitialValue::Bool(*v)),
                Value::Int(v) => Ok(InitialValue::Integer(*v)),
                Value::Enum {
                    enumeration,
                    variant,
                } => Ok(InitialValue::Enum {
                    enumeration: *enumeration,
                    variant: usize::try_from(*variant).unwrap_or(usize::MAX),
                }),
                _ => Err("unsupported lifecycle state value"),
            })
            .collect::<Result<Vec<_>, _>>()?;
        oxide_compiler::lifecycle::apply_event(block, &self.module.enums, &mut values, event)?;
        self.states[instance] = values.into_iter().map(Value::from).collect();
        Ok(())
    }
    /// Replace one test object with fresh initial state; not a CPU reset model.
    pub fn reconstruct(&mut self, instance: usize) {
        let block = &self.module.blocks[self.module.instances[instance].block];
        self.states[instance] = block.fields.iter().map(|f| f.initial.into()).collect();
    }
}

pub fn scalar(module: &Module, name: &str, inputs: &[Value]) -> Value {
    let function = module
        .functions
        .iter()
        .find(|f| f.name == name)
        .expect("function");
    execute(function, inputs, &mut [], module)
}
