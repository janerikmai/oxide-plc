mod arrays;
mod counters;
mod enums;
mod generics;
mod loops;
mod recipes;
mod records;
mod state;
mod syntax;
mod tasks;
mod timers;
use crate::{diagnostic::Diagnostic, ir::*};
use proc_macro2::Span;
use std::collections::{BTreeMap, BTreeSet};
use syn::{Expr, Item, Pat, Stmt, spanned::Spanned};

type Result<T> = std::result::Result<T, Diagnostic>;
fn error(node: &impl Spanned, code: &'static str, message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(code, node.span(), message)
}
fn unsupported(node: &impl Spanned) -> Diagnostic {
    error(
        node,
        "OXIDE-E0002",
        "unsupported Rust construct; see docs/language-subset.md",
    )
}
fn attributes(attrs: &[syn::Attribute]) -> Result<()> {
    if let Some(attr) = attrs.first() {
        return Err(unsupported(attr));
    }
    Ok(())
}
fn ty(node: &syn::Type) -> Result<Type> {
    if let syn::Type::Path(p) = node
        && p.qself.is_none()
    {
        if p.path.is_ident("bool") {
            return Ok(Type::Bool);
        }
        if p.path.is_ident("i16") {
            return Ok(Type::I16);
        }
    }
    Err(error(
        node,
        "OXIDE-E0003",
        "only bool and i16 are supported",
    ))
}
fn ident(node: &syn::Ident) -> Result<String> {
    let name = node.to_string();
    // syn parses identifiers without an edition; Rust 2024 reserves `gen`.
    if name == "gen" {
        return Err(error(
            node,
            "OXIDE-E0004",
            "'gen' is reserved in Rust 2024; choose a different identifier",
        ));
    }
    if name.len() > 48
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || name.starts_with("r#")
    {
        return Err(error(
            node,
            "OXIDE-E0004",
            "use an ASCII identifier of at most 48 characters without a raw prefix",
        ));
    }
    Ok(name)
}
#[derive(Clone)]
struct Signature {
    parameters: Vec<Type>,
    result: Type,
}

pub(crate) fn lower(source: &str) -> Result<Module> {
    // Bound recursive parser work before syn sees the input. This conservative
    // budget includes delimiters in comments and in unsupported string literals.
    let mut depth = 0usize;
    let mut openings = 0usize;
    for b in source.bytes() {
        match b {
            b'(' | b'{' | b'[' => {
                depth += 1;
                openings += 1;
                if depth > 32 || openings > 128 {
                    return Err(Diagnostic::new(
                        "OXIDE-E0010",
                        Span::call_site(),
                        "syntax exceeds 32 nesting levels or 128 opening delimiters",
                    ));
                }
            }
            b')' | b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    let tokens: proc_macro2::TokenStream = source.parse().map_err(|e: proc_macro2::LexError| {
        Diagnostic::new("OXIDE-E0001", e.span(), e.to_string())
    })?;
    let mut stack = vec![tokens.clone().into_iter()];
    let mut count = 0;
    while let Some(iter) = stack.last_mut() {
        if let Some(token) = iter.next() {
            count += 1;
            if count > 512 {
                return Err(Diagnostic::new(
                    "OXIDE-E0010",
                    token.span(),
                    "module exceeds the alpha limit of 512 tokens",
                ));
            }
            // syn converts integer literals through BigInt before range checking.
            if let proc_macro2::TokenTree::Literal(literal) = &token
                && literal.to_string().len() > 256
            {
                return Err(Diagnostic::new(
                    "OXIDE-E0010",
                    literal.span(),
                    "literal exceeds the 256-byte limit",
                ));
            }
            if let proc_macro2::TokenTree::Group(g) = token {
                if stack.len() > 32 {
                    return Err(Diagnostic::new(
                        "OXIDE-E0010",
                        g.span(),
                        "syntax nesting exceeds 32 levels",
                    ));
                }
                stack.push(g.stream().into_iter());
            }
        } else {
            stack.pop();
        }
    }
    let file: syn::File =
        syn::parse2(tokens).map_err(|e| Diagnostic::new("OXIDE-E0001", e.span(), e.to_string()))?;
    attributes(&file.attrs)?;
    syntax::validate(&file)?;
    let enums = enums::collect(&file)?;
    let (record_file, specializations) = generics::expand(&file)?;
    let mut records = records::collect(&record_file)?;
    for record in &mut records {
        record.specialization = specializations.get(&record.name).cloned();
    }
    let mut signatures = BTreeMap::new();
    let mut names = BTreeSet::new();
    for item in &file.items {
        let Item::Fn(f) = item else { continue };
        attributes(&f.attrs)?;
        let s = &f.sig;
        if f.modifiers.require_empty().is_err()
            || s.constness.is_some()
            || s.asyncness.is_some()
            || !matches!(s.safety, syn::Safety::Default)
            || s.abi.is_some()
            || !s.generics.params.is_empty()
            || s.generics.where_clause.is_some()
            || s.variadic.is_some()
        {
            return Err(unsupported(s));
        }
        if !matches!(
            f.vis,
            syn::Visibility::Inherited | syn::Visibility::Public(_)
        ) {
            return Err(unsupported(&f.vis));
        }
        let name = ident(&s.ident)?;
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(error(
                &s.ident,
                "OXIDE-E0004",
                "duplicate or case-insensitive function name collision",
            ));
        }
        let syn::ReturnType::Type(_, result) = &s.output else {
            return Err(error(
                s,
                "OXIDE-E0003",
                "functions need an explicit bool or i16 return type",
            ));
        };
        let mut parameters = Vec::new();
        for p in &s.inputs {
            let syn::FnArg::Typed(p) = p else {
                return Err(unsupported(p));
            };
            attributes(&p.attrs)?;
            parameters.push(ty(&p.ty)?);
        }
        signatures.insert(
            name,
            Signature {
                parameters,
                result: ty(result)?,
            },
        );
    }
    let mut functions = Vec::new();
    let mut graph = BTreeMap::new();
    for item in &file.items {
        let Item::Fn(f) = item else { continue };
        let (function, calls) = lower_function(
            f,
            &signatures,
            BTreeMap::new(),
            &signatures[&ident(&f.sig.ident)?],
            &records,
            &enums,
        )?;
        graph.insert(function.name.clone(), calls);
        functions.push(function);
    }
    let (blocks, instances) = state::lower(&file, &signatures, &records, &enums)?;
    let tasks = tasks::lower(&file, &blocks, &instances)?;
    let timers = timers::lower(&file)?;
    let counters = counters::lower(&file)?;
    if functions.is_empty()
        && blocks.is_empty()
        && records.is_empty()
        && enums.is_empty()
        && timers.is_empty()
        && counters.is_empty()
    {
        return Err(error(
            &file,
            "OXIDE-E0002",
            "module must contain a function or function block",
        ));
    }
    fn visit(
        name: &str,
        graph: &BTreeMap<String, BTreeSet<String>>,
        active: &mut BTreeSet<String>,
        done: &mut BTreeSet<String>,
    ) -> bool {
        if done.contains(name) {
            return true;
        }
        if !active.insert(name.to_owned()) {
            return false;
        }
        for next in &graph[name] {
            if !visit(next, graph, active, done) {
                return false;
            }
        }
        active.remove(name);
        done.insert(name.to_owned());
        true
    }
    let mut done = BTreeSet::new();
    for f in &functions {
        if !visit(&f.name, &graph, &mut BTreeSet::new(), &mut done) {
            return Err(Diagnostic {
                code: "OXIDE-E0008",
                location: f.location,
                message: "recursive call graph is unsupported".into(),
            });
        }
    }
    let mut module = Module {
        execution: vec![],
        counters,
        timers,
        tasks,
        functions,
        blocks,
        instances,
        records,
        enums,
    };
    module.execution = crate::execution::assess(&module)?;
    Ok(module)
}

fn lower_function(
    f: &syn::ItemFn,
    signatures: &BTreeMap<String, Signature>,
    fields: BTreeMap<String, Binding>,
    signature: &Signature,
    records: &[Record],
    enums: &[Enumeration],
) -> Result<(Function, BTreeSet<String>)> {
    let name = ident(&f.sig.ident)?;
    let mut context = Context {
        enums,
        records,
        signatures,
        fields: fields.clone(),
        variables: BTreeMap::new(),
        declared: fields.keys().cloned().collect(),
        locals: vec![],
        next_id: 0,
        result: signature.result,
        calls: BTreeSet::new(),
        depth: 0,
        loop_depth: 0,
    };
    let mut parameters = Vec::new();
    for (p, t) in f.sig.inputs.iter().zip(&signature.parameters) {
        let syn::FnArg::Typed(p) = p else {
            unreachable!()
        };
        let Pat::Ident(pat) = p.pat.as_ref() else {
            return Err(unsupported(&p.pat));
        };
        if pat.mutability.is_some() || pat.by_ref.is_some() || pat.subpat.is_some() {
            return Err(unsupported(pat));
        }
        attributes(&pat.attrs)?;
        let id = context.bind(&pat.ident, *t, false)?;
        parameters.push(Variable {
            id,
            ty: *t,
            location: p.span().into(),
        });
    }
    let (body, returns) = context.block(&f.block, true)?;
    if !returns {
        return Err(error(
            &f.block,
            "OXIDE-E0005",
            "not every path returns a value",
        ));
    }
    Ok((
        Function {
            name,
            parameters,
            locals: context.locals,
            result: signature.result,
            body,
            location: f.span().into(),
        },
        context.calls,
    ))
}

#[derive(Clone, Copy)]
struct Binding {
    id: usize,
    ty: Type,
    mutable: bool,
}
struct Context<'a> {
    enums: &'a [Enumeration],
    records: &'a [Record],
    fields: BTreeMap<String, Binding>,
    signatures: &'a BTreeMap<String, Signature>,
    variables: BTreeMap<String, Binding>,
    declared: BTreeSet<String>,
    locals: Vec<Variable>,
    next_id: usize,
    result: Type,
    calls: BTreeSet<String>,
    depth: usize,
    loop_depth: usize,
}
impl Context<'_> {
    fn bind(&mut self, name: &syn::Ident, ty: Type, mutable: bool) -> Result<usize> {
        let name_string = ident(name)?;
        if !self.declared.insert(name_string.clone()) {
            return Err(error(
                name,
                "OXIDE-E0004",
                "duplicate binding or shadowing is unsupported",
            ));
        }
        let id = self.next_id;
        self.next_id += 1;
        self.variables
            .insert(name_string, Binding { id, ty, mutable });
        Ok(id)
    }
    fn temp(&mut self, ty: Type, span: Span) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.locals.push(Variable {
            id,
            ty,
            location: span.into(),
        });
        id
    }
    fn value(&self, ty: Type, kind: ExpressionKind, span: Span) -> Expression {
        Expression {
            source_range: span.into(),
            ty,
            kind,
            location: span.into(),
        }
    }
    fn variable(&self, id: usize, ty: Type, span: Span) -> Expression {
        self.value(ty, ExpressionKind::Variable(id), span)
    }
    fn expect(&self, expr: &Expression, expected: Type) -> Result<()> {
        if expr.ty != expected {
            return Err(Diagnostic {
                code: "OXIDE-E0003",
                location: expr.location,
                message: format!("expected {expected:?}, found {:?}", expr.ty),
            });
        }
        Ok(())
    }
    fn block(&mut self, block: &syn::Block, tail_returns: bool) -> Result<(Vec<Statement>, bool)> {
        let outer = self.variables.clone();
        let result = self.block_inner(block, tail_returns);
        self.variables = outer;
        result
    }
    fn block_inner(
        &mut self,
        block: &syn::Block,
        tail_returns: bool,
    ) -> Result<(Vec<Statement>, bool)> {
        let mut output = vec![];
        let mut returns = false;
        for (index, statement) in block.stmts.iter().enumerate() {
            if returns {
                return Err(error(
                    statement,
                    "OXIDE-E0005",
                    "unreachable statement is unsupported",
                ));
            }
            match statement {
                Stmt::Local(local) => {
                    attributes(&local.attrs)?;
                    let (pat, annotation) = match &local.pat {
                        Pat::Type(t) => {
                            attributes(&t.attrs)?;
                            (t.pat.as_ref(), Some(self.local_ty(&t.ty)?))
                        }
                        p => (p, None),
                    };
                    let Pat::Ident(pat) = pat else {
                        return Err(unsupported(pat));
                    };
                    attributes(&pat.attrs)?;
                    if pat.by_ref.is_some() || pat.subpat.is_some() {
                        return Err(unsupported(pat));
                    }
                    let Some(init) = &local.init else {
                        return Err(error(
                            local,
                            "OXIDE-E0005",
                            "local variables require an initializer",
                        ));
                    };
                    if init.diverge.is_some() {
                        return Err(unsupported(local));
                    }
                    let value = self.expr(&init.expr, &mut output)?;
                    if let Some(t) = annotation {
                        self.expect(&value, t)?;
                    }
                    let id = self.bind(&pat.ident, value.ty, pat.mutability.is_some())?;
                    self.locals.push(Variable {
                        id,
                        ty: value.ty,
                        location: pat.span().into(),
                    });
                    output.push(Statement::Assign {
                        variable: id,
                        value,
                    });
                }
                Stmt::Expr(expr, semi) => {
                    if let Expr::Return(r) = expr {
                        attributes(&r.attrs)?;
                        let Some(value) = &r.expr else {
                            return Err(unsupported(r));
                        };
                        let value = self.expr(value, &mut output)?;
                        self.expect(&value, self.result)?;
                        output.push(Statement::Return(value));
                        returns = true;
                    } else if let Expr::ForLoop(node) = expr {
                        self.repeat(node, &mut output)?;
                    } else if tail_returns && semi.is_none() && index + 1 == block.stmts.len() {
                        if let Expr::If(i) = expr {
                            returns = self.if_statement(i, true, &mut output)?;
                        } else {
                            let value = self.expr(expr, &mut output)?;
                            self.expect(&value, self.result)?;
                            output.push(Statement::Return(value));
                            returns = true;
                        }
                    } else if let Expr::Assign(a) = expr {
                        attributes(&a.attrs)?;
                        if matches!(a.left.as_ref(), Expr::Index(_))
                            || matches!(a.left.as_ref(), Expr::Field(f) if !matches!(f.base.as_ref(), Expr::Path(p) if p.qself.is_none() && p.path.is_ident("self")))
                        {
                            let (binding, path, t) = self.assign_place(&a.left)?;
                            let value = self.expr(&a.right, &mut output)?;
                            self.expect(&value, t)?;
                            output.push(Statement::AssignField {
                                variable: binding.id,
                                path,
                                value,
                            });
                            continue;
                        }
                        let (binding, field) = if let Expr::Field(f) = a.left.as_ref() {
                            (self.field(f)?, true)
                        } else {
                            let Expr::Path(p) = a.left.as_ref() else {
                                return Err(unsupported(&a.left));
                            };
                            attributes(&p.attrs)?;
                            let Some(name) = p.path.get_ident().filter(|_| p.qself.is_none())
                            else {
                                return Err(unsupported(p));
                            };
                            let name = ident(name)?;
                            let binding = *self
                                .variables
                                .get(&name)
                                .ok_or_else(|| error(p, "OXIDE-E0006", "unknown variable"))?;
                            if !binding.mutable {
                                return Err(error(
                                    a,
                                    "OXIDE-E0006",
                                    "cannot assign to an immutable binding",
                                ));
                            }
                            (binding, false)
                        };
                        let value = self.expr(&a.right, &mut output)?;
                        self.expect(&value, binding.ty)?;
                        output.push(if field {
                            Statement::StateAssign {
                                field: binding.id,
                                value,
                            }
                        } else {
                            Statement::Assign {
                                variable: binding.id,
                                value,
                            }
                        });
                    } else if let Expr::If(i) = expr {
                        returns = self.if_statement(i, false, &mut output)?;
                    } else {
                        return Err(unsupported(expr));
                    }
                }
                _ => return Err(unsupported(statement)),
            }
        }
        Ok((output, returns))
    }
    fn if_statement(
        &mut self,
        node: &syn::ExprIf,
        tail: bool,
        out: &mut Vec<Statement>,
    ) -> Result<bool> {
        attributes(&node.attrs)?;
        let condition = self.expr(&node.cond, out)?;
        self.expect(&condition, Type::Bool)?;
        let (then_body, then_returns) = self.block(&node.then_branch, tail)?;
        let (else_body, else_returns) = if let Some((_, other)) = &node.else_branch {
            match other.as_ref() {
                Expr::If(i) => {
                    let mut b = vec![];
                    let r = self.if_statement(i, tail, &mut b)?;
                    (b, r)
                }
                Expr::Block(b) if b.label.is_none() => {
                    attributes(&b.attrs)?;
                    self.block(&b.block, tail)?
                }
                _ => return Err(unsupported(other)),
            }
        } else {
            (vec![], false)
        };
        out.push(Statement::If {
            condition,
            then_body,
            else_body,
        });
        Ok(then_returns && else_returns)
    }
    fn expr(&mut self, node: &Expr, out: &mut Vec<Statement>) -> Result<Expression> {
        self.depth += 1;
        if self.depth > 64 {
            return Err(error(node, "OXIDE-E0010", "expression exceeds 64 levels"));
        }
        let result = self.expr_inner(node, out);
        self.depth -= 1;
        result
    }
    fn field(&self, node: &syn::ExprField) -> Result<Binding> {
        attributes(&node.attrs)?;
        let Expr::Path(base) = node.base.as_ref() else {
            return Err(unsupported(node));
        };
        attributes(&base.attrs)?;
        if base.qself.is_some() || !base.path.is_ident("self") {
            return Err(unsupported(base));
        }
        let syn::Member::Named(name) = &node.member else {
            return Err(unsupported(node));
        };
        let name = ident(name)?;
        self.fields.get(&name).copied().ok_or_else(|| {
            error(
                node,
                "OXIDE-E0006",
                "unknown state field or field access outside a cycle",
            )
        })
    }
    fn expr_inner(&mut self, node: &Expr, out: &mut Vec<Statement>) -> Result<Expression> {
        let span = node.span();
        match node {
            Expr::Match(m) => self.match_value(m, out),
            Expr::Array(a) => self.array(&a.attrs, a.elems.iter().collect(), None, a.span(), out),
            Expr::Repeat(a) => self.array(
                &a.attrs,
                vec![&a.expr],
                Some(arrays::length(&a.len)?),
                a.span(),
                out,
            ),
            Expr::Index(i) => {
                attributes(&i.attrs)?;
                let base = self.expr(&i.expr, out)?;
                let Type::Array { element, length } = base.ty else {
                    return Err(error(i, "OXIDE-E0003", "indexing requires an array"));
                };
                let index = arrays::index(&i.index, length)?;
                Ok(self.value(
                    element.ty(),
                    ExpressionKind::Index {
                        base: Box::new(base),
                        index,
                    },
                    span,
                ))
            }
            Expr::Struct(s) => self.construct(s, out),
            Expr::Field(f) => {
                attributes(&f.attrs)?;
                if matches!(f.base.as_ref(), Expr::Path(p) if p.qself.is_none() && p.path.is_ident("self"))
                {
                    let binding = self.field(f)?;
                    Ok(self.value(binding.ty, ExpressionKind::State(binding.id), span))
                } else {
                    let base = self.expr(&f.base, out)?;
                    let field = self.record_field(base.ty, &f.member)?;
                    Ok(self.value(
                        field.ty,
                        ExpressionKind::Field {
                            base: Box::new(base),
                            field: field.id,
                        },
                        span,
                    ))
                }
            }
            Expr::Lit(l) => {
                attributes(&l.attrs)?;
                match &l.lit {
                    syn::Lit::Bool(b) => {
                        Ok(self.value(Type::Bool, ExpressionKind::Bool(b.value), span))
                    }
                    syn::Lit::Int(i) => {
                        if !i.suffix().is_empty() && i.suffix() != "i16" {
                            return Err(error(i, "OXIDE-E0003", "integer suffix must be i16"));
                        }
                        let n = i
                            .base10_parse::<i16>()
                            .map_err(|_| error(i, "OXIDE-E0007", "integer is outside i16 range"))?;
                        Ok(self.value(Type::I16, ExpressionKind::Integer(n), span))
                    }
                    _ => Err(unsupported(l)),
                }
            }
            Expr::Path(p) => {
                attributes(&p.attrs)?;
                if p.path.segments.len() == 2 {
                    let (enumeration, variant) = enums::variant(&p.path, self.enums)?;
                    if p.qself.is_some() {
                        return Err(unsupported(p));
                    }
                    return Ok(self.value(
                        Type::Enum(enumeration),
                        ExpressionKind::Enum {
                            enumeration,
                            variant,
                        },
                        span,
                    ));
                }
                let Some(name) = p.path.get_ident().filter(|_| p.qself.is_none()) else {
                    return Err(unsupported(p));
                };
                let name = ident(name)?;
                let binding = self
                    .variables
                    .get(&name)
                    .ok_or_else(|| error(p, "OXIDE-E0006", "unknown variable"))?;
                Ok(self.variable(binding.id, binding.ty, span))
            }
            Expr::Paren(p) => {
                attributes(&p.attrs)?;
                self.expr(&p.expr, out)
            }
            Expr::Unary(u) => {
                attributes(&u.attrs)?;
                if matches!(u.op, syn::UnOp::Neg(_)) {
                    if let Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Int(i),
                        attrs,
                    }) = u.expr.as_ref()
                    {
                        attributes(attrs)?;
                        if !i.suffix().is_empty() && i.suffix() != "i16" {
                            return Err(error(i, "OXIDE-E0003", "integer suffix must be i16"));
                        }
                        let n = i
                            .base10_parse::<i32>()
                            .ok()
                            .and_then(|n| n.checked_neg())
                            .and_then(|n| i16::try_from(n).ok())
                            .ok_or_else(|| {
                                error(i, "OXIDE-E0007", "negative integer is outside i16 range")
                            })?;
                        return Ok(self.value(Type::I16, ExpressionKind::Integer(n), span));
                    }
                    return Err(error(
                        u,
                        "OXIDE-E0007",
                        "negation is supported only on integer literals; use 0 - value if provably safe",
                    ));
                }
                if !matches!(u.op, syn::UnOp::Not(_)) {
                    return Err(unsupported(u));
                }
                let value = self.expr(&u.expr, out)?;
                self.expect(&value, Type::Bool)?;
                Ok(self.value(Type::Bool, ExpressionKind::Not(Box::new(value)), span))
            }
            Expr::Binary(b) => {
                attributes(&b.attrs)?;
                let left = self.expr(&b.left, out)?;
                if matches!(b.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) {
                    self.expect(&left, Type::Bool)?;
                    let id = self.temp(Type::Bool, span);
                    out.push(Statement::Assign {
                        variable: id,
                        value: left,
                    });
                    let mut right_body = vec![];
                    let right = self.expr(&b.right, &mut right_body)?;
                    self.expect(&right, Type::Bool)?;
                    right_body.push(Statement::Assign {
                        variable: id,
                        value: right,
                    });
                    let mut condition = self.variable(id, Type::Bool, span);
                    if matches!(b.op, syn::BinOp::Or(_)) {
                        condition =
                            self.value(Type::Bool, ExpressionKind::Not(Box::new(condition)), span);
                    }
                    out.push(Statement::If {
                        condition,
                        then_body: right_body,
                        else_body: vec![],
                    });
                    return Ok(self.variable(id, Type::Bool, span));
                }
                let mut right_body = vec![];
                let right = self.expr(&b.right, &mut right_body)?;
                self.expect(&right, left.ty)?;
                if matches!(left.ty, Type::Record(_) | Type::Array { .. }) {
                    return Err(error(
                        b,
                        "OXIDE-E0003",
                        "aggregate operators are unsupported",
                    ));
                }
                // The right operand can assign source locals in an if-expression.
                // Capture the left operand before executing those statements.
                let left = if !right_body.is_empty()
                    && !matches!(
                        left.kind,
                        ExpressionKind::Bool(_) | ExpressionKind::Integer(_)
                    ) {
                    let id = self.temp(left.ty, b.left.span());
                    let captured = self.variable(id, left.ty, b.left.span());
                    out.push(Statement::Assign {
                        variable: id,
                        value: left,
                    });
                    captured
                } else {
                    left
                };
                out.extend(right_body);
                use syn::BinOp as B;
                let (op, result) = match b.op {
                    B::Eq(_) => (Binary::Equal, Type::Bool),
                    B::Ne(_) => (Binary::NotEqual, Type::Bool),
                    B::Lt(_) => (Binary::Less, Type::Bool),
                    B::Le(_) => (Binary::LessEqual, Type::Bool),
                    B::Gt(_) => (Binary::Greater, Type::Bool),
                    B::Ge(_) => (Binary::GreaterEqual, Type::Bool),
                    B::Add(_) => (Binary::Add, Type::I16),
                    B::Sub(_) => (Binary::Subtract, Type::I16),
                    B::Mul(_) => (Binary::Multiply, Type::I16),
                    B::Div(_) => (Binary::Divide, Type::I16),
                    _ => return Err(unsupported(&b.op)),
                };
                if !matches!(op, Binary::Equal | Binary::NotEqual) {
                    self.expect(&left, Type::I16)?;
                }
                let value = self.value(
                    result,
                    ExpressionKind::Binary(op, Box::new(left), Box::new(right)),
                    span,
                );
                if result == Type::I16 && range(&value).is_none() {
                    return Err(error(
                        b,
                        "OXIDE-E0007",
                        "arithmetic may overflow i16 or divide by zero; use provably bounded operands",
                    ));
                }
                Ok(value)
            }
            Expr::Call(c) => {
                attributes(&c.attrs)?;
                let Expr::Path(p) = c.func.as_ref() else {
                    return Err(unsupported(&c.func));
                };
                attributes(&p.attrs)?;
                let Some(name) = p.path.get_ident().filter(|_| p.qself.is_none()) else {
                    return Err(unsupported(p));
                };
                let name = ident(name)?;
                if self.variables.contains_key(&name) {
                    return Err(error(p, "OXIDE-E0006", "local binding is not callable"));
                }
                let signature = self.signatures.get(&name).cloned().ok_or_else(|| {
                    error(
                        p,
                        "OXIDE-E0006",
                        "call must refer to a function in this module",
                    )
                })?;
                if c.args.len() != signature.parameters.len() {
                    return Err(error(c, "OXIDE-E0003", "incorrect function argument count"));
                }
                let mut arguments = vec![];
                for (arg, expected) in c.args.iter().zip(signature.parameters) {
                    let value = self.expr(arg, out)?;
                    self.expect(&value, expected)?;
                    // Materialize each argument before the next, preserving Rust order.
                    let id = self.temp(value.ty, arg.span());
                    arguments.push(self.variable(id, value.ty, arg.span()));
                    out.push(Statement::Assign {
                        variable: id,
                        value,
                    });
                }
                self.calls.insert(name.clone());
                let call = self.value(
                    signature.result,
                    ExpressionKind::Call {
                        function: name,
                        arguments,
                    },
                    span,
                );
                let id = self.temp(call.ty, span);
                out.push(Statement::Assign {
                    variable: id,
                    value: call,
                });
                Ok(self.variable(id, signature.result, span))
            }
            Expr::If(i) => {
                attributes(&i.attrs)?;
                let condition = self.expr(&i.cond, out)?;
                self.expect(&condition, Type::Bool)?;
                let (mut then_body, then_value) = self.value_block(&i.then_branch)?;
                let Some((_, other)) = &i.else_branch else {
                    return Err(error(i, "OXIDE-E0005", "if expressions require else"));
                };
                let mut else_body = vec![];
                let else_value = match other.as_ref() {
                    Expr::Block(b) if b.label.is_none() => {
                        attributes(&b.attrs)?;
                        let (body, value) = self.value_block(&b.block)?;
                        else_body = body;
                        value
                    }
                    Expr::If(_) => self.expr(other, &mut else_body)?,
                    _ => return Err(unsupported(other)),
                };
                self.expect(&else_value, then_value.ty)?;
                let t = then_value.ty;
                let id = self.temp(t, span);
                then_body.push(Statement::Assign {
                    variable: id,
                    value: then_value,
                });
                else_body.push(Statement::Assign {
                    variable: id,
                    value: else_value,
                });
                out.push(Statement::If {
                    condition,
                    then_body,
                    else_body,
                });
                Ok(self.variable(id, t, span))
            }
            _ => Err(unsupported(node)),
        }
    }
    fn value_block(&mut self, block: &syn::Block) -> Result<(Vec<Statement>, Expression)> {
        let Some((Stmt::Expr(tail, None), prefix)) = block.stmts.split_last() else {
            return Err(error(
                block,
                "OXIDE-E0005",
                "value branch needs a tail expression",
            ));
        };
        let outer = self.variables.clone();
        let prefix_block = syn::Block {
            brace_token: block.brace_token,
            stmts: prefix.to_vec(),
        };
        let (mut body, returns) = self.block_inner(&prefix_block, false)?;
        if returns {
            return Err(error(
                block,
                "OXIDE-E0005",
                "early return inside a value expression is unsupported",
            ));
        }
        let value = self.expr(tail, &mut body)?;
        self.variables = outer;
        Ok((body, value))
    }
}

// Conservative intervals: bindings and calls use the full i16 range. No
// assumptions about caller inputs or branch conditions are used.
fn range(expr: &Expression) -> Option<(i64, i64)> {
    match &expr.kind {
        ExpressionKind::Integer(n) => Some((i64::from(*n), i64::from(*n))),
        ExpressionKind::Variable(_)
        | ExpressionKind::State(_)
        | ExpressionKind::Field { .. }
        | ExpressionKind::Index { .. }
        | ExpressionKind::Call { .. } => Some((-32768, 32767)),
        ExpressionKind::Binary(op, a, b) => {
            let (lo, hi) = range(a)?;
            let (bl, bh) = range(b)?;
            let (min, max) = match op {
                Binary::Add => (lo + bl, hi + bh),
                Binary::Subtract => (lo - bh, hi - bl),
                Binary::Multiply => {
                    let v = [lo * bl, lo * bh, hi * bl, hi * bh];
                    (*v.iter().min()?, *v.iter().max()?)
                }
                Binary::Divide => {
                    if bl <= 0 && bh >= 0 || lo == -32768 && bl <= -1 && bh >= -1 {
                        return None;
                    }
                    let v = [lo / bl, lo / bh, hi / bl, hi / bh];
                    (*v.iter().min()?, *v.iter().max()?)
                }
                _ => return None,
            };
            (min >= -32768 && max <= 32767).then_some((min, max))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn integer(n: i16) -> Expression {
        Expression {
            source_range: Span::call_site().into(),
            ty: Type::I16,
            kind: ExpressionKind::Integer(n),
            location: Span::call_site().into(),
        }
    }
    fn binary(op: Binary, a: Expression, b: Expression) -> Expression {
        Expression {
            source_range: Span::call_site().into(),
            ty: Type::I16,
            kind: ExpressionKind::Binary(op, Box::new(a), Box::new(b)),
            location: Span::call_site().into(),
        }
    }
    #[test]
    fn interval_boundaries() {
        assert_eq!(
            range(&binary(Binary::Add, integer(32767), integer(1))),
            None
        );
        assert_eq!(
            range(&binary(Binary::Subtract, integer(-32768), integer(1))),
            None
        );
        assert_eq!(
            range(&binary(Binary::Multiply, integer(-32768), integer(-1))),
            None
        );
        assert_eq!(
            range(&binary(Binary::Divide, integer(-32768), integer(-1))),
            None
        );
        assert_eq!(range(&binary(Binary::Divide, integer(0), integer(0))), None);
        assert_eq!(
            range(&binary(Binary::Divide, integer(-7), integer(2))),
            Some((-3, -3))
        );
        assert_eq!(
            range(&binary(Binary::Multiply, integer(-100), integer(-100))),
            Some((10000, 10000))
        );
    }
}
