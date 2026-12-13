//! Literal-only repetitions: no iterator binding, termination proof or control jump.
use super::*;
fn bound(node: &Expr) -> Result<usize> {
    if let Expr::Lit(literal) = node {
        attributes(&literal.attrs)?;
        if let syn::Lit::Int(n) = &literal.lit
            && matches!(n.suffix(), "" | "usize")
            && let Ok(value) = n.base10_parse::<usize>()
            && value <= 32
        {
            return Ok(value);
        }
    }
    Err(error(
        node,
        "OXIDE-E0020",
        "repeat bounds must be unsuffixed/usize literals in 0..=32",
    ))
}
fn returns(body: &[Statement]) -> bool {
    body.iter().any(|s| match s {
        Statement::Return(_) => true,
        Statement::If {
            then_body,
            else_body,
            ..
        } => returns(then_body) || returns(else_body),
        Statement::Repeat { body, .. } => returns(body),
        _ => false,
    })
}
impl Context<'_> {
    pub(super) fn repeat(
        &mut self,
        node: &syn::ExprForLoop,
        out: &mut Vec<Statement>,
    ) -> Result<()> {
        attributes(&node.attrs)?;
        let Pat::Wild(pat) = node.pat.as_ref() else {
            return Err(error(
                &node.pat,
                "OXIDE-E0020",
                "only for _ in 0..N repetitions are supported",
            ));
        };
        attributes(&pat.attrs)?;
        if node.label.is_some() || self.loop_depth >= 2 {
            return Err(error(
                node,
                "OXIDE-E0020",
                "repeat labels are unsupported and nesting is limited to 2",
            ));
        }
        let Expr::Range(range) = node.expr.as_ref() else {
            return Err(error(
                &node.expr,
                "OXIDE-E0020",
                "repeat requires the literal half-open range 0..N",
            ));
        };
        attributes(&range.attrs)?;
        let (Some(start), Some(end)) = (&range.start, &range.end) else {
            return Err(unsupported(range));
        };
        if !matches!(range.limits, syn::RangeLimits::HalfOpen(_)) || bound(start)? != 0 {
            return Err(error(
                range,
                "OXIDE-E0020",
                "repeat requires 0..N, excluding inclusive/nonzero-start ranges",
            ));
        }
        let iterations = bound(end)?;
        self.loop_depth += 1;
        let result = self.block(&node.body, false);
        self.loop_depth -= 1;
        let (body, _) = result?;
        if returns(&body) {
            return Err(error(
                node,
                "OXIDE-E0020",
                "returns inside repeats are unsupported",
            ));
        }
        out.push(Statement::Repeat {
            source_range: node.span().into(),
            iterations,
            body,
        });
        Ok(())
    }
}
