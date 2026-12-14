//! Closed unit enums and exhaustive value matches; no integer conversion.
use super::*;
pub(super) fn collect(file: &syn::File) -> Result<Vec<Enumeration>> {
    let mut enums = vec![];
    for item in &file.items {
        let Item::Enum(e) = item else { continue };
        let name = ident(&e.ident)?;
        if !name.starts_with(|c: char| c.is_ascii_uppercase())
            || matches!(name.as_str(), "String" | "Vec" | "Box")
        {
            return Err(error(
                e,
                "OXIDE-E0014",
                "enum name must start uppercase and not name a built-in container",
            ));
        }
        if !e.generics.params.is_empty()
            || e.generics.where_clause.is_some()
            || !matches!(
                e.vis,
                syn::Visibility::Inherited | syn::Visibility::Public(_)
            )
            || e.attrs.len() != 1
            || !e.attrs[0].path().is_ident("derive")
        {
            return Err(unsupported(e));
        }
        let paths = e.attrs[0]
            .parse_args_with(
                syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated,
            )
            .map_err(|e| {
                Diagnostic::new(
                    "OXIDE-E0014",
                    e.span(),
                    "enum requires derive(Clone, Copy, PartialEq, Eq)",
                )
            })?;
        if paths.len() != 4
            || ["Clone", "Copy", "PartialEq", "Eq"]
                .iter()
                .any(|n| !paths.iter().any(|p| p.is_ident(n)))
        {
            return Err(unsupported(&e.attrs[0]));
        }
        if e.variants.is_empty() || e.variants.len() > 32 {
            return Err(error(
                e,
                "OXIDE-E0010",
                "enum requires 1..=32 unit variants",
            ));
        }
        let mut variants = vec![];
        for v in &e.variants {
            attributes(&v.attrs)?;
            if !matches!(v.fields, syn::Fields::Unit) || v.discriminant.is_some() {
                return Err(error(
                    v,
                    "OXIDE-E0014",
                    "payloads and explicit enum discriminants are unsupported",
                ));
            }
            let n = ident(&v.ident)?;
            if variants.contains(&n) {
                return Err(error(v, "OXIDE-E0004", "duplicate enum variant"));
            }
            variants.push(n);
        }
        if enums
            .iter()
            .any(|e: &Enumeration| e.name.eq_ignore_ascii_case(&name))
        {
            return Err(error(e, "OXIDE-E0004", "enum name collision"));
        }
        enums.push(Enumeration {
            id: enums.len(),
            name,
            variants,
            location: e.span().into(),
        });
    }
    Ok(enums)
}
pub(super) fn state_ty(node: &syn::Type, enums: &[Enumeration]) -> Result<Type> {
    if let Ok(t) = ty(node) {
        return Ok(t);
    }
    if let syn::Type::Path(p) = node
        && p.qself.is_none()
        && let Some(n) = p.path.get_ident()
    {
        let n = ident(n)?;
        if let Some(e) = enums.iter().find(|e| e.name == n) {
            return Ok(Type::Enum(e.id));
        }
    }
    Err(error(
        node,
        "OXIDE-E0003",
        "expected bool, i16 or a declared unit enum",
    ))
}
pub(super) fn variant(path: &syn::Path, enums: &[Enumeration]) -> Result<(usize, usize)> {
    if path.leading_colon.is_some()
        || path.segments.len() != 2
        || path
            .segments
            .iter()
            .any(|s| !matches!(s.arguments, syn::PathArguments::None))
    {
        return Err(unsupported(path));
    }
    let name = ident(&path.segments[0].ident)?;
    let member = ident(&path.segments[1].ident)?;
    let e = enums
        .iter()
        .find(|e| e.name == name)
        .ok_or_else(|| error(path, "OXIDE-E0006", "unknown enum"))?;
    let tag = e
        .variants
        .iter()
        .position(|v| *v == member)
        .ok_or_else(|| error(path, "OXIDE-E0014", "unknown enum variant"))?;
    Ok((e.id, tag))
}
impl Context<'_> {
    pub(super) fn local_ty(&self, node: &syn::Type) -> Result<Type> {
        state_ty(node, self.enums).or_else(|_| records::resolve(node, self.records))
    }
    pub(super) fn match_value(
        &mut self,
        node: &syn::ExprMatch,
        out: &mut Vec<Statement>,
    ) -> Result<Expression> {
        attributes(&node.attrs)?;
        let value = if let Expr::Block(b) = node.expr.as_ref() {
            attributes(&b.attrs)?;
            if b.label.is_some() {
                return Err(unsupported(b));
            }
            let (body, value) = self.value_block(&b.block)?;
            out.extend(body);
            value
        } else {
            self.expr(&node.expr, out)?
        };
        let Type::Enum(id) = value.ty else {
            return Err(error(node, "OXIDE-E0014", "match requires a unit enum"));
        };
        let captured = self.temp(value.ty, node.span());
        out.push(Statement::Assign {
            variable: captured,
            value,
        });
        let mut seen = BTreeSet::new();
        let mut arms = vec![];
        let mut result_ty = None;
        for arm in &node.arms {
            attributes(&arm.attrs)?;
            if matches!(arm.pat, Pat::Guard(_)) {
                return Err(unsupported(arm));
            }
            let Pat::Path(p) = &arm.pat else {
                return Err(error(
                    &arm.pat,
                    "OXIDE-E0014",
                    "match arms require qualified unit variants",
                ));
            };
            attributes(&p.attrs)?;
            if p.qself.is_some() {
                return Err(unsupported(p));
            }
            let (enumeration, tag) = variant(&p.path, self.enums)?;
            if enumeration != id || !seen.insert(tag) {
                return Err(error(
                    arm,
                    "OXIDE-E0014",
                    "wrong enum or duplicate match arm",
                ));
            }
            let (body, value) = if let Expr::Block(b) = arm.body.as_ref() {
                attributes(&b.attrs)?;
                if b.label.is_some() {
                    return Err(unsupported(b));
                }
                self.value_block(&b.block)?
            } else {
                let mut body = vec![];
                let value = self.expr(&arm.body, &mut body)?;
                (body, value)
            };
            if matches!(value.ty, Type::Record(_) | Type::Array { .. }) {
                return Err(unsupported(arm));
            }
            if let Some(t) = result_ty {
                self.expect(&value, t)?;
            } else {
                result_ty = Some(value.ty);
            }
            arms.push((tag, body, value));
        }
        if seen.len() != self.enums[id].variants.len() {
            return Err(error(
                node,
                "OXIDE-E0014",
                "enum match must cover every variant exactly once",
            ));
        }
        let t = result_ty.expect("nonempty enum exhaustive match");
        let result = self.temp(t, node.span());
        let mut chain = vec![];
        for (tag, mut body, value) in arms.into_iter().rev() {
            body.push(Statement::Assign {
                variable: result,
                value,
            });
            if chain.is_empty() {
                chain = body;
            } else {
                let left = self.variable(captured, Type::Enum(id), node.span());
                let right = self.value(
                    Type::Enum(id),
                    ExpressionKind::Enum {
                        enumeration: id,
                        variant: tag,
                    },
                    node.span(),
                );
                let condition = self.value(
                    Type::Bool,
                    ExpressionKind::Binary(Binary::Equal, Box::new(left), Box::new(right)),
                    node.span(),
                );
                chain = vec![Statement::If {
                    condition,
                    then_body: body,
                    else_body: chain,
                }];
            }
        }
        out.extend(chain);
        Ok(self.variable(result, t, node.span()))
    }
}
