//! Scalar fixed arrays: static lengths and literal, checked indices only.
use super::*;

fn literal(node: &Expr) -> Option<usize> {
    let Expr::Lit(l) = node else { return None };
    if !l.attrs.is_empty() {
        return None;
    }
    let syn::Lit::Int(n) = &l.lit else {
        return None;
    };
    if !n.suffix().is_empty() && n.suffix() != "usize" {
        return None;
    }
    n.base10_parse().ok()
}
pub(super) fn length(node: &Expr) -> Result<usize> {
    let length = literal(node).ok_or_else(|| {
        error(
            node,
            "OXIDE-E0010",
            "array length must be a literal usize in 1..=32",
        )
    })?;
    if !(1..=32).contains(&length) {
        return Err(error(node, "OXIDE-E0010", "array length must be in 1..=32"));
    }
    Ok(length)
}
pub(super) fn index(node: &Expr, length: usize) -> Result<usize> {
    literal(node).filter(|i| *i<length).ok_or_else(|| error(node,"OXIDE-E0013",format!("array index must be a literal usize in 0..{length}; dynamic or out-of-range indexing is unsupported")))
}
impl Context<'_> {
    pub(super) fn array(
        &mut self,
        attrs: &[syn::Attribute],
        elements: Vec<&Expr>,
        repeat: Option<usize>,
        span: Span,
        out: &mut Vec<Statement>,
    ) -> Result<Expression> {
        attributes(attrs)?;
        let count = repeat.unwrap_or(elements.len());
        if !(1..=32).contains(&count) {
            return Err(Diagnostic::new(
                "OXIDE-E0010",
                span,
                "array requires 1..=32 elements",
            ));
        }
        let first = self.expr(elements[0], out)?;
        let element = match first.ty {
            Type::Bool => ArrayElement::Bool,
            Type::I16 => ArrayElement::I16,
            _ => {
                return Err(error(
                    elements[0],
                    "OXIDE-E0003",
                    "array elements must be bool or i16",
                ));
            }
        };
        let t = Type::Array {
            element,
            length: count,
        };
        let id = self.temp(t, span);
        if repeat.is_some() {
            // Rust's [expr; N] evaluates expr once, then copies the scalar value.
            let captured = self.temp(first.ty, span);
            out.push(Statement::Assign {
                variable: captured,
                value: first,
            });
            for i in 0..count {
                out.push(Statement::AssignField {
                    variable: id,
                    path: vec![Projection::Index(i)],
                    value: self.variable(captured, element.ty(), span),
                });
            }
        } else {
            out.push(Statement::AssignField {
                variable: id,
                path: vec![Projection::Index(0)],
                value: first,
            });
            for (i, node) in elements.into_iter().enumerate().skip(1) {
                let value = self.expr(node, out)?;
                self.expect(&value, element.ty())?;
                out.push(Statement::AssignField {
                    variable: id,
                    path: vec![Projection::Index(i)],
                    value,
                });
            }
        }
        Ok(self.variable(id, t, span))
    }
    pub(super) fn assign_place(&self, node: &Expr) -> Result<(Binding, Vec<Projection>, Type)> {
        let mut selectors = vec![];
        let mut root = node;
        loop {
            match root {
                Expr::Field(f) => {
                    attributes(&f.attrs)?;
                    selectors.push(root);
                    root = &f.base;
                }
                Expr::Index(i) => {
                    attributes(&i.attrs)?;
                    selectors.push(root);
                    root = &i.expr;
                }
                _ => break,
            }
        }
        let Expr::Path(p) = root else {
            return Err(unsupported(root));
        };
        attributes(&p.attrs)?;
        let Some(n) = p.path.get_ident().filter(|_| p.qself.is_none()) else {
            return Err(unsupported(p));
        };
        let binding = *self
            .variables
            .get(&ident(n)?)
            .ok_or_else(|| error(p, "OXIDE-E0006", "unknown aggregate binding"))?;
        if !binding.mutable {
            return Err(error(
                node,
                "OXIDE-E0006",
                "cannot assign an element of an immutable binding",
            ));
        }
        let mut t = binding.ty;
        let mut path = vec![];
        for selector in selectors.into_iter().rev() {
            match selector {
                Expr::Field(f) => {
                    let field = self.record_field(t, &f.member)?;
                    path.push(Projection::Field(field.id));
                    t = field.ty;
                }
                Expr::Index(i) => {
                    let Type::Array { element, length } = t else {
                        return Err(error(i, "OXIDE-E0003", "indexing requires an array"));
                    };
                    path.push(Projection::Index(index(&i.index, length)?));
                    t = element.ty();
                }
                _ => unreachable!(),
            }
        }
        Ok((binding, path, t))
    }
}
