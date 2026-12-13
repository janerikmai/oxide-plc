//! Explicit symbolic scan plans; never a hardware scheduler or I/O resolver.
use super::*;
pub(super) fn is_task(c: &syn::ItemConst) -> bool {
    c.attrs
        .iter()
        .any(|a| a.path().segments.last().is_some_and(|s| s.ident == "task"))
}
fn string(e: &Expr) -> Result<String> {
    if let Expr::Lit(l) = e {
        attributes(&l.attrs)?;
        if let syn::Lit::Str(s) = &l.lit {
            return Ok(s.value());
        }
    }
    Err(unsupported(e))
}
fn channel(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 48
        && value
            .bytes()
            .enumerate()
            .all(|(i, b)| b == b'_' || b.is_ascii_alphabetic() || i > 0 && b.is_ascii_digit())
}
pub(super) fn lower(
    file: &syn::File,
    blocks: &[FunctionBlock],
    instances: &[Instance],
) -> Result<Vec<CyclicTask>> {
    let alias = file.items.iter().any(|i| matches!(i, Item::Use(_)));
    let mut tasks = vec![];
    for item in &file.items {
        let Item::Const(c) = item else { continue };
        if !is_task(c) {
            continue;
        }
        state::marker(c, &c.attrs, "task", alias)?;
        if !tasks.is_empty() {
            return Err(error(
                c,
                "OXIDE-E0017",
                "only one cyclic task per module is supported",
            ));
        }
        if !c.generics.params.is_empty()
            || c.generics.where_clause.is_some()
            || !matches!(
                c.vis,
                syn::Visibility::Inherited | syn::Visibility::Public(_)
            )
        {
            return Err(unsupported(c));
        }
        let syn::Type::Path(t) = c.ty.as_ref() else {
            return Err(unsupported(c));
        };
        for segment in &t.path.segments {
            ident(&segment.ident)?;
        }
        if t.qself.is_some() {
            return Err(unsupported(t));
        }
        let valid_prefix = |s: &str| s == "oxideplc" || alias && s == "plc";
        if t.path.leading_colon.is_some()
            || t.path.segments.len() != 2
            || !valid_prefix(&t.path.segments[0].ident.to_string())
            || t.path.segments[1].ident != "Task"
            || t.path
                .segments
                .iter()
                .any(|s| !matches!(s.arguments, syn::PathArguments::None))
        {
            return Err(unsupported(t));
        }
        let Expr::Call(call) = c.expr.as_ref() else {
            return Err(unsupported(c));
        };
        attributes(&call.attrs)?;
        let Expr::Path(p) = call.func.as_ref() else {
            return Err(unsupported(call));
        };
        attributes(&p.attrs)?;
        for segment in &p.path.segments {
            ident(&segment.ident)?;
        }
        if p.qself.is_some()
            || p.path.leading_colon.is_some()
            || p.path.segments.len() != 3
            || p.path.segments[0].ident != t.path.segments[0].ident
            || p.path.segments[1].ident != "Task"
            || p.path.segments[2].ident != "new"
            || p.path
                .segments
                .iter()
                .any(|s| !matches!(s.arguments, syn::PathArguments::None))
            || call.args.len() != 4
        {
            return Err(unsupported(call));
        }
        let Expr::Lit(period) = &call.args[0] else {
            return Err(unsupported(&call.args[0]));
        };
        attributes(&period.attrs)?;
        let syn::Lit::Int(period) = &period.lit else {
            return Err(unsupported(period));
        };
        if !matches!(period.suffix(), "" | "u32") {
            return Err(unsupported(period));
        }
        let period_ms = period
            .base10_parse::<u32>()
            .ok()
            .filter(|n| (1..=60000).contains(n))
            .ok_or_else(|| {
                error(
                    period,
                    "OXIDE-E0017",
                    "period must be 1..=60000 ms; it is a request, not an execution-time guarantee",
                )
            })?;
        let root = string(&call.args[1])?;
        let instance = instances
            .iter()
            .find(|i| i.name == root)
            .ok_or_else(|| error(&call.args[1], "OXIDE-E0017", "unknown task root instance"))?;
        let Expr::Reference(reference) = &call.args[2] else {
            return Err(unsupported(&call.args[2]));
        };
        attributes(&reference.attrs)?;
        if reference.mutability.is_some() {
            return Err(unsupported(reference));
        }
        let Expr::Array(array) = reference.expr.as_ref() else {
            return Err(unsupported(reference));
        };
        attributes(&array.attrs)?;
        if array.elems.len() > 32
            || array.elems.len() != blocks[instance.block].cycle.parameters.len()
        {
            return Err(error(
                array,
                "OXIDE-E0017",
                "task input count must match cycle parameters and be at most 32",
            ));
        }
        let inputs = array.elems.iter().map(string).collect::<Result<Vec<_>>>()?;
        let output = string(&call.args[3])?;
        let mut channels = BTreeSet::new();
        for name in inputs.iter().chain(std::iter::once(&output)) {
            if !channel(name) || !channels.insert(name.to_ascii_lowercase()) {
                return Err(error(
                    call,
                    "OXIDE-E0017",
                    "channels require distinct ASCII symbolic names, including input/output separation",
                ));
            }
        }
        tasks.push(CyclicTask {
            name: ident(&c.ident)?,
            instance: instance.id,
            period_ms,
            inputs,
            output,
            location: c.span().into(),
        });
    }
    Ok(tasks)
}
