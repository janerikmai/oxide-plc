//! Conservative source-IR work limits, not target timing/stack/physical memory proof.
use crate::{
    diagnostic::{Diagnostic, Location},
    ir::*,
};
use std::collections::BTreeMap;
pub const MAX_ITERATIONS: u64 = 256;
pub const MAX_CALLS: u64 = 128;
pub const MAX_AGGREGATE_CELLS: u64 = 8192;
pub const MAX_STEPS: u64 = 4096;
pub const MAX_CALL_DEPTH: u64 = 16;
pub const MAX_MODULE_EMISSION: u64 = 8192;
type Result<T> = std::result::Result<T, Diagnostic>;
fn failure(location: Location) -> Diagnostic {
    Diagnostic{code:"OXIDE-E0010",location,message:"execution expansion exceeds logical iteration/call/aggregate/step/depth or module emission limits; see docs/loops.md".into()}
}
fn checked(cost: ExecutionCost, location: Location) -> Result<ExecutionCost> {
    if cost.iterations > MAX_ITERATIONS
        || cost.calls > MAX_CALLS
        || cost.aggregate_cells > MAX_AGGREGATE_CELLS
        || cost.steps > MAX_STEPS
        || cost.call_depth > MAX_CALL_DEPTH
    {
        return Err(failure(location));
    }
    Ok(cost)
}
fn add(a: ExecutionCost, b: ExecutionCost, location: Location) -> Result<ExecutionCost> {
    checked(
        ExecutionCost {
            iterations: a
                .iterations
                .checked_add(b.iterations)
                .ok_or_else(|| failure(location))?,
            calls: a
                .calls
                .checked_add(b.calls)
                .ok_or_else(|| failure(location))?,
            aggregate_cells: a
                .aggregate_cells
                .checked_add(b.aggregate_cells)
                .ok_or_else(|| failure(location))?,
            steps: a
                .steps
                .checked_add(b.steps)
                .ok_or_else(|| failure(location))?,
            call_depth: a.call_depth.max(b.call_depth),
        },
        location,
    )
}
fn multiply(cost: ExecutionCost, n: usize, location: Location) -> Result<ExecutionCost> {
    let n = n as u64;
    checked(
        ExecutionCost {
            iterations: cost
                .iterations
                .checked_mul(n)
                .ok_or_else(|| failure(location))?,
            calls: cost.calls.checked_mul(n).ok_or_else(|| failure(location))?,
            aggregate_cells: cost
                .aggregate_cells
                .checked_mul(n)
                .ok_or_else(|| failure(location))?,
            steps: cost.steps.checked_mul(n).ok_or_else(|| failure(location))?,
            call_depth: if n == 0 { 0 } else { cost.call_depth },
        },
        location,
    )
}
struct Assess<'a> {
    module: &'a Module,
    memo: BTreeMap<String, ExecutionCost>,
}
impl Assess<'_> {
    fn cells(&self, ty: Type) -> u64 {
        match ty {
            Type::Record(id) => self.module.records[id].leaf_count as u64,
            Type::Array { length, .. } => length as u64,
            _ => 0,
        }
    }
    fn expression(&mut self, e: &Expression, transitive: bool) -> Result<ExecutionCost> {
        let loc = e.location;
        let mut cost = ExecutionCost {
            steps: 1,
            aggregate_cells: self.cells(e.ty),
            ..Default::default()
        };
        match &e.kind {
            ExpressionKind::Binary(_, a, b) => {
                cost = add(cost, self.expression(a, transitive)?, loc)?;
                cost = add(cost, self.expression(b, transitive)?, loc)?;
            }
            ExpressionKind::Not(e) => cost = add(cost, self.expression(e, transitive)?, loc)?,
            ExpressionKind::Field { base, .. } | ExpressionKind::Index { base, .. } => {
                cost = add(cost, self.expression(base, transitive)?, loc)?
            }
            ExpressionKind::Call {
                function,
                arguments,
            } => {
                cost.calls = 1;
                for argument in arguments {
                    cost = add(cost, self.expression(argument, transitive)?, loc)?;
                }
                if transitive {
                    let callee = self
                        .module
                        .functions
                        .iter()
                        .find(|f| f.name == *function)
                        .expect("validated call target");
                    let mut child = self.function(callee)?;
                    child.call_depth = child
                        .call_depth
                        .checked_add(1)
                        .ok_or_else(|| failure(loc))?;
                    cost = add(cost, child, loc)?;
                }
            }
            _ => {}
        }
        checked(cost, loc)
    }
    fn body(
        &mut self,
        body: &[Statement],
        transitive: bool,
        location: Location,
    ) -> Result<ExecutionCost> {
        let mut cost = ExecutionCost::default();
        for statement in body {
            let mut item = ExecutionCost {
                steps: 1,
                ..Default::default()
            };
            match statement {
                Statement::Assign { value, .. }
                | Statement::StateAssign { value, .. }
                | Statement::Return(value) => {
                    item.aggregate_cells = self.cells(value.ty);
                    item = add(item, self.expression(value, transitive)?, value.location)?;
                }
                Statement::AssignField { value, .. } => {
                    item.aggregate_cells = self.cells(value.ty).max(1);
                    item = add(item, self.expression(value, transitive)?, value.location)?;
                }
                Statement::If {
                    condition,
                    then_body,
                    else_body,
                } => {
                    item = add(
                        item,
                        self.expression(condition, transitive)?,
                        condition.location,
                    )?;
                    item = add(
                        item,
                        self.body(then_body, transitive, condition.location)?,
                        condition.location,
                    )?;
                    item = add(
                        item,
                        self.body(else_body, transitive, condition.location)?,
                        condition.location,
                    )?;
                }
                Statement::Repeat {
                    iterations, body, ..
                } => {
                    let repeated = self.body(body, transitive, location)?;
                    let repeated = add(
                        repeated,
                        ExecutionCost {
                            iterations: 1,
                            ..Default::default()
                        },
                        location,
                    )?;
                    item = add(item, multiply(repeated, *iterations, location)?, location)?;
                }
            }
            cost = add(cost, item, location)?;
        }
        checked(cost, location)
    }
    fn function(&mut self, f: &Function) -> Result<ExecutionCost> {
        if let Some(cost) = self.memo.get(&f.name) {
            return Ok(*cost);
        }
        let mut cost = self.body(&f.body, true, f.location)?;
        cost.call_depth = cost.call_depth.max(1);
        for local in f.locals.iter().chain(&f.parameters) {
            cost = add(
                cost,
                ExecutionCost {
                    aggregate_cells: self.cells(local.ty),
                    ..Default::default()
                },
                local.location,
            )?;
        }
        let cost = checked(cost, f.location)?;
        self.memo.insert(f.name.clone(), cost);
        Ok(cost)
    }
}
/// Called only after semantic validation and rejection of the complete call graph's cycles.
pub(crate) fn assess(module: &Module) -> Result<Vec<ExecutionBound>> {
    let mut assess = Assess {
        module,
        memo: BTreeMap::new(),
    };
    let mut bounds = vec![];
    let mut emission = 0u64;
    for (name, f, helper_entry) in module
        .functions
        .iter()
        .map(|f| (&f.name, f, true))
        .chain(module.blocks.iter().map(|b| (&b.name, &b.cycle, false)))
    {
        // Cycle method names need not be unique; memoization is only for scalar helpers.
        let cost = if helper_entry {
            assess.function(f)?
        } else {
            let mut c = assess.body(&f.body, true, f.location)?;
            c.call_depth = c.call_depth.max(1);
            for v in f.locals.iter().chain(&f.parameters) {
                c = add(
                    c,
                    ExecutionCost {
                        aggregate_cells: assess.cells(v.ty),
                        ..Default::default()
                    },
                    v.location,
                )?;
            }
            checked(c, f.location)?
        };
        bounds.push(ExecutionBound {
            entry: name.clone(),
            cost,
        });
        let emitted = assess.body(&f.body, false, f.location)?;
        emission = emission
            .checked_add(emitted.steps)
            .ok_or_else(|| failure(f.location))?;
        if emission > MAX_MODULE_EMISSION {
            return Err(failure(f.location));
        }
    }
    Ok(bounds)
}
