//! Shared validation for fixed-preset timer and counter recipes.
use super::*;
pub(super) fn is_marked(c: &syn::ItemConst, name: &str) -> bool {
    c.attrs
        .iter()
        .any(|a| a.path().segments.last().is_some_and(|s| s.ident == name))
}
pub(super) struct Recipe<'a> {
    pub item: &'a syn::ItemConst,
    pub constructor: &'a syn::Ident,
    pub argument: &'a Expr,
}
pub(super) fn collect<'a>(
    file: &'a syn::File,
    marker: &str,
    type_name: &str,
) -> Result<Vec<Recipe<'a>>> {
    let alias = file.items.iter().any(|i| matches!(i, Item::Use(_)));
    let mut recipes = vec![];
    for item in &file.items {
        let Item::Const(c) = item else { continue };
        if !is_marked(c, marker) {
            continue;
        }
        state::marker(c, &c.attrs, marker, alias)?;
        if recipes.len() >= 16 {
            return Err(error(
                c,
                "OXIDE-E0010",
                format!("module exceeds 16 logical {marker} declarations"),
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
        for s in &t.path.segments {
            ident(&s.ident)?;
        }
        if t.qself.is_some()
            || t.path.leading_colon.is_some()
            || t.path.segments.len() != 2
            || !(t.path.segments[0].ident == "oxideplc"
                || alias && t.path.segments[0].ident == "plc")
            || t.path.segments[1].ident != type_name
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
        for s in &p.path.segments {
            ident(&s.ident)?;
        }
        if p.qself.is_some()
            || p.path.leading_colon.is_some()
            || p.path.segments.len() != 3
            || p.path.segments[0].ident != t.path.segments[0].ident
            || p.path.segments[1].ident != type_name
            || p.path
                .segments
                .iter()
                .any(|s| !matches!(s.arguments, syn::PathArguments::None))
            || call.args.len() != 1
        {
            return Err(unsupported(call));
        }
        recipes.push(Recipe {
            item: c,
            constructor: &p.path.segments[2].ident,
            argument: &call.args[0],
        });
    }
    Ok(recipes)
}
