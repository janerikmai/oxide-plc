//! Fixed-preset logical timer declarations; no timer instruction or clock executes.
use super::*;
pub(super) fn is_timer(c: &syn::ItemConst) -> bool {
    recipes::is_marked(c, "timer")
}
pub(super) fn lower(file: &syn::File) -> Result<Vec<TimerDeclaration>> {
    let mut timers = vec![];
    for recipe in recipes::collect(file, "timer", "Timer")? {
        let kind = match recipe.constructor.to_string().as_str() {
            "ton" => TimerKind::Ton,
            "tof" => TimerKind::Tof,
            "tp" => TimerKind::Tp,
            _ => {
                return Err(error(
                    recipe.constructor,
                    "OXIDE-E0018",
                    "only non-retentive TON, TOF and TP recipes are supported",
                ));
            }
        };
        let Expr::Lit(literal) = recipe.argument else {
            return Err(unsupported(recipe.argument));
        };
        attributes(&literal.attrs)?;
        let syn::Lit::Int(n) = &literal.lit else {
            return Err(unsupported(literal));
        };
        if !matches!(n.suffix(), "" | "u32") {
            return Err(unsupported(n));
        }
        let preset_ms = n
            .base10_parse::<u32>()
            .ok()
            .filter(|n| (1..=crate::timers::MAX_PRESET_MS).contains(n))
            .ok_or_else(|| {
                error(
                    n,
                    "OXIDE-E0018",
                    "timer preset must be a positive literal 1..=2147483647 ms",
                )
            })?;
        timers.push(TimerDeclaration {
            id: timers.len(),
            name: ident(&recipe.item.ident)?,
            kind,
            preset_ms,
            location: recipe.item.span().into(),
        });
    }
    Ok(timers)
}
