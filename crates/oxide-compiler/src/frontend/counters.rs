//! Fixed-preset signed-16 counter recipes, never executed during analysis.
use super::*;
pub(super) fn is_counter(c: &syn::ItemConst) -> bool {
    recipes::is_marked(c, "counter")
}
fn preset(expr: &Expr) -> Result<i16> {
    let (negative, literal) = match expr {
        Expr::Lit(l) => (false, l),
        Expr::Unary(u) if matches!(u.op, syn::UnOp::Neg(_)) => {
            attributes(&u.attrs)?;
            let Expr::Lit(l) = u.expr.as_ref() else {
                return Err(unsupported(expr));
            };
            (true, l)
        }
        _ => return Err(unsupported(expr)),
    };
    attributes(&literal.attrs)?;
    let syn::Lit::Int(n) = &literal.lit else {
        return Err(unsupported(literal));
    };
    if !matches!(n.suffix(), "" | "i16") {
        return Err(unsupported(n));
    }
    let raw = n
        .base10_parse::<u32>()
        .ok()
        .filter(|n| *n <= if negative { 32768 } else { 32767 })
        .ok_or_else(|| {
            error(
                expr,
                "OXIDE-E0019",
                "counter preset requires a signed i16 literal -32768..=32767",
            )
        })?;
    Ok((if negative { -(raw as i32) } else { raw as i32 }) as i16)
}
pub(super) fn lower(file: &syn::File) -> Result<Vec<CounterDeclaration>> {
    let mut counters = vec![];
    for recipe in recipes::collect(file, "counter", "Counter")? {
        let kind = match recipe.constructor.to_string().as_str() {
            "ctu" => CounterKind::Ctu,
            "ctd" => CounterKind::Ctd,
            "ctud" => CounterKind::Ctud,
            _ => {
                return Err(error(
                    recipe.constructor,
                    "OXIDE-E0019",
                    "only sampled CTU, CTD and CTUD i16 counters are supported",
                ));
            }
        };
        counters.push(CounterDeclaration {
            id: counters.len(),
            name: ident(&recipe.item.ident)?,
            kind,
            preset: preset(recipe.argument)?,
            location: recipe.item.span().into(),
        });
    }
    Ok(counters)
}
