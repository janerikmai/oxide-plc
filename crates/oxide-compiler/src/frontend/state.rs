//! Static recognition only: no macro expansion or dependency resolution.
use super::*;

fn visibility(vis: &syn::Visibility) -> Result<()> {
    if matches!(vis, syn::Visibility::Inherited | syn::Visibility::Public(_)) {
        Ok(())
    } else {
        Err(unsupported(vis))
    }
}
pub(super) fn marker(
    node: &impl Spanned,
    attrs: &[syn::Attribute],
    name: &str,
    alias: bool,
) -> Result<()> {
    if attrs.len() != 1 {
        return Err(error(
            node,
            "OXIDE-E0002",
            "exactly one supported annotation required",
        ));
    }
    let a = &attrs[0];
    let path = a.path();
    let segments: Vec<_> = path.segments.iter().collect();
    for segment in &segments {
        ident(&segment.ident)?;
    }
    if !matches!(a.meta, syn::Meta::Path(_))
        || path.leading_colon.is_some()
        || segments.len() != 2
        || segments[1].ident != name
        || !(segments[0].ident == "oxideplc" || alias && segments[0].ident == "plc")
        || segments
            .iter()
            .any(|s| !matches!(s.arguments, syn::PathArguments::None))
    {
        return Err(unsupported(a));
    }
    Ok(())
}
fn retention(field: &syn::Field, alias: bool) -> Result<bool> {
    if field.attrs.is_empty() {
        return Ok(false);
    }
    marker(field, &field.attrs, "retain", alias)?;
    Ok(true)
}
fn simple_path(path: &syn::Path) -> Result<String> {
    path.get_ident()
        .map(ident)
        .unwrap_or_else(|| Err(unsupported(path)))
}
fn signature(sig: &syn::Signature, constructor: bool) -> Result<()> {
    if sig.asyncness.is_some()
        || !matches!(sig.safety, syn::Safety::Default)
        || sig.abi.is_some()
        || !sig.generics.params.is_empty()
        || sig.generics.where_clause.is_some()
        || sig.variadic.is_some()
        || sig.constness.is_some() != constructor
    {
        return Err(unsupported(sig));
    }
    Ok(())
}

pub(super) fn lower(
    file: &syn::File,
    functions: &BTreeMap<String, Signature>,
    records: &[Record],
    enums: &[Enumeration],
) -> Result<(Vec<FunctionBlock>, Vec<Instance>)> {
    let mut alias = false;
    for item in &file.items {
        if let Item::Use(u) = item {
            attributes(&u.attrs)?;
            if alias || !matches!(u.vis, syn::Visibility::Inherited) || u.leading_colon.is_some() {
                return Err(unsupported(u));
            }
            let syn::UseTree::Rename(r) = &u.tree else {
                return Err(unsupported(u));
            };
            ident(&r.ident)?;
            ident(&r.rename)?;
            if r.ident != "oxideplc" || r.rename != "plc" {
                return Err(unsupported(u));
            }
            alias = true;
        }
    }
    let mut names = BTreeSet::new();
    if alias {
        names.insert("plc".into());
    }
    // Canonical annotations cannot be shadowed by a local module/type/value either.
    if file
        .items
        .iter()
        .any(|item| matches!(item, Item::Struct(_) | Item::Const(_) | Item::Impl(_)))
    {
        names.insert("oxideplc".into());
    }
    let mut definitions = Vec::new();
    let mut implementations = BTreeMap::new();
    let mut recipes = Vec::new();
    for item in &file.items {
        let name = match item {
            Item::Use(_) => continue,
            Item::Enum(e) => &e.ident,
            Item::Fn(f) => &f.sig.ident,
            Item::Struct(s) => {
                if records::is_record(s) {
                    &s.ident
                } else {
                    marker(s, &s.attrs, "function_block", alias)?;
                    // A user type must not change the meaning of primitive type paths.
                    if matches!(ident(&s.ident)?.as_str(), "bool" | "i16") {
                        return Err(error(
                            &s.ident,
                            "OXIDE-E0004",
                            "block name cannot shadow a scalar type",
                        ));
                    }
                    visibility(&s.vis)?;
                    if !s.generics.params.is_empty() || s.generics.where_clause.is_some() {
                        return Err(unsupported(s));
                    }
                    let syn::Fields::Named(fields) = &s.fields else {
                        return Err(unsupported(s));
                    };
                    if fields.named.is_empty() {
                        return Err(unsupported(s));
                    }
                    let mut field_names = BTreeSet::new();
                    for field in &fields.named {
                        retention(field, alias)?;
                        if !matches!(field.vis, syn::Visibility::Inherited) {
                            return Err(unsupported(field));
                        }
                        let name = ident(field.ident.as_ref().expect("named field"))?;
                        if !field_names.insert(name) {
                            return Err(error(field, "OXIDE-E0004", "duplicate field"));
                        }
                        enums::state_ty(&field.ty, enums)?;
                    }
                    definitions.push(s);
                    &s.ident
                }
            }
            Item::Impl(i) => {
                attributes(&i.attrs)?;
                if i.modifiers.require_empty().is_err()
                    || i.unsafety.is_some()
                    || i.trait_.is_some()
                    || !i.generics.params.is_empty()
                    || i.generics.where_clause.is_some()
                {
                    return Err(unsupported(i));
                }
                let syn::Type::Path(t) = i.self_ty.as_ref() else {
                    return Err(unsupported(i));
                };
                if t.qself.is_some() {
                    return Err(unsupported(t));
                }
                let name = simple_path(&t.path)?;
                if implementations.insert(name, i).is_some() {
                    return Err(error(i, "OXIDE-E0004", "only one inherent impl per block"));
                }
                continue;
            }
            Item::Const(c)
                if tasks::is_task(c) || timers::is_timer(c) || counters::is_counter(c) =>
            {
                &c.ident
            }
            Item::Const(c) => {
                marker(c, &c.attrs, "data_block", alias)?;
                visibility(&c.vis)?;
                if !c.generics.params.is_empty() || c.generics.where_clause.is_some() {
                    return Err(unsupported(c));
                }
                recipes.push(c);
                &c.ident
            }
            _ => return Err(unsupported(item)),
        };
        if !names.insert(ident(name)?.to_ascii_lowercase()) {
            return Err(error(
                name,
                "OXIDE-E0004",
                "duplicate, reserved namespace or case-insensitive declaration collision",
            ));
        }
    }
    let mut blocks = Vec::new();
    for s in definitions {
        let name = ident(&s.ident)?;
        let implementation = implementations.remove(&name).ok_or_else(|| {
            error(
                s,
                "OXIDE-E0002",
                "function block requires one constructor and cycle impl",
            )
        })?;
        let syn::Fields::Named(fields) = &s.fields else {
            unreachable!()
        };
        if implementation.items.len() != 2 {
            return Err(unsupported(implementation));
        }
        let mut constructor = None;
        let mut cycle = None;
        for member in &implementation.items {
            let syn::ImplItem::Fn(f) = member else {
                return Err(unsupported(member));
            };
            visibility(&f.vis)?;
            ident(&f.sig.ident)?;
            if f.modifiers.require_empty().is_err() {
                return Err(unsupported(f));
            }
            if f.sig.ident == "new" {
                attributes(&f.attrs)?;
                if constructor.replace(f).is_some() {
                    return Err(unsupported(f));
                }
            } else {
                marker(f, &f.attrs, "cycle", alias)?;
                ident(&f.sig.ident)?;
                if cycle.replace(f).is_some() {
                    return Err(unsupported(f));
                }
            }
        }
        let constructor = constructor
            .ok_or_else(|| error(implementation, "OXIDE-E0002", "missing new constructor"))?;
        signature(&constructor.sig, true)?;
        if !constructor.sig.inputs.is_empty() {
            return Err(unsupported(constructor));
        }
        let syn::ReturnType::Type(_, output) = &constructor.sig.output else {
            return Err(unsupported(constructor));
        };
        if !matches!(output.as_ref(), syn::Type::Path(p) if p.qself.is_none() && p.path.is_ident("Self"))
        {
            return Err(unsupported(output));
        }
        let [Stmt::Expr(Expr::Struct(init), None)] = constructor.block.stmts.as_slice() else {
            return Err(unsupported(&constructor.block));
        };
        attributes(&init.attrs)?;
        if init.qself.is_some() || !init.path.is_ident("Self") || init.rest.is_some() {
            return Err(unsupported(init));
        }
        let mut initializers = BTreeMap::new();
        for field in &init.fields {
            attributes(&field.attrs)?;
            let syn::Member::Named(n) = &field.member else {
                return Err(unsupported(field));
            };
            if field.colon_token.is_none() || initializers.insert(ident(n)?, &field.expr).is_some()
            {
                return Err(unsupported(field));
            }
        }
        let mut state_fields = Vec::new();
        let mut bindings = BTreeMap::new();
        for (id, field) in fields.named.iter().enumerate() {
            let n = ident(field.ident.as_ref().expect("named field"))?;
            let t = enums::state_ty(&field.ty, enums)?;
            let expr = initializers
                .remove(&n)
                .ok_or_else(|| error(field, "OXIDE-E0006", "missing state initializer"))?;
            // Reuse literal typing/range checks, but allow only literal syntax here.
            if !matches!(
                expr,
                Expr::Lit(_)
                    | Expr::Path(_)
                    | Expr::Unary(syn::ExprUnary {
                        op: syn::UnOp::Neg(_),
                        ..
                    })
            ) {
                return Err(unsupported(expr));
            }
            let mut context = Context {
                enums,
                records,
                fields: BTreeMap::new(),
                signatures: functions,
                variables: BTreeMap::new(),
                declared: BTreeSet::new(),
                locals: vec![],
                next_id: 0,
                result: t,
                calls: BTreeSet::new(),
                depth: 0,
                loop_depth: 0,
            };
            let value = context.expr(expr, &mut vec![])?;
            context.expect(&value, t)?;
            let initial = match value.kind {
                ExpressionKind::Bool(b) => InitialValue::Bool(b),
                ExpressionKind::Integer(n) => InitialValue::Integer(n),
                ExpressionKind::Enum {
                    enumeration,
                    variant,
                } => InitialValue::Enum {
                    enumeration,
                    variant,
                },
                _ => return Err(unsupported(expr)),
            };
            state_fields.push(StateField {
                source_range: field.span().into(),
                initial_range: expr.span().into(),
                retain: retention(field, alias)?,
                id,
                name: n.clone(),
                ty: t,
                initial,
                location: field.span().into(),
            });
            bindings.insert(
                n,
                Binding {
                    id,
                    ty: t,
                    mutable: true,
                },
            );
        }
        if !initializers.is_empty() {
            return Err(error(init, "OXIDE-E0006", "unknown initializer field"));
        }
        let cycle = cycle.ok_or_else(|| error(implementation, "OXIDE-E0002", "missing cycle"))?;
        signature(&cycle.sig, false)?;
        let Some(syn::FnArg::Receiver(receiver)) = cycle.sig.inputs.first() else {
            return Err(unsupported(&cycle.sig));
        };
        attributes(&receiver.attrs)?;
        if !matches!(
            receiver.kind,
            syn::ReceiverKind::Reference(_, None, Some(_))
        ) || receiver.mutability.is_some()
        {
            return Err(unsupported(receiver));
        }
        let mut sig = cycle.sig.clone();
        sig.inputs = sig.inputs.into_iter().skip(1).collect();
        let syn::ReturnType::Type(_, result) = &sig.output else {
            return Err(unsupported(&sig));
        };
        let mut parameters = vec![];
        for p in &sig.inputs {
            let syn::FnArg::Typed(p) = p else {
                return Err(unsupported(p));
            };
            attributes(&p.attrs)?;
            parameters.push(ty(&p.ty)?);
        }
        let cycle_signature = Signature {
            parameters,
            result: ty(result)?,
        };
        let fake = syn::ItemFn {
            attrs: vec![],
            vis: cycle.vis.clone(),
            modifiers: syn::FnModifiers::default(),
            sig,
            block: Box::new(cycle.block.clone()),
        };
        let (function, _) =
            lower_function(&fake, functions, bindings, &cycle_signature, records, enums)?;
        blocks.push(FunctionBlock {
            id: blocks.len(),
            name,
            fields: state_fields,
            cycle: function,
            location: s.span().into(),
        });
    }
    if let Some((_, i)) = implementations.first_key_value() {
        return Err(error(
            *i,
            "OXIDE-E0006",
            "impl must belong to a declared function block",
        ));
    }
    let mut instances = Vec::new();
    for recipe in recipes {
        let syn::Type::Path(t) = recipe.ty.as_ref() else {
            return Err(unsupported(&recipe.ty));
        };
        if t.qself.is_some() {
            return Err(unsupported(t));
        }
        let block_name = simple_path(&t.path)?;
        let block = blocks
            .iter()
            .find(|b| b.name == block_name)
            .ok_or_else(|| error(t, "OXIDE-E0006", "unknown function block type"))?;
        let Expr::Call(call) = recipe.expr.as_ref() else {
            return Err(unsupported(&recipe.expr));
        };
        attributes(&call.attrs)?;
        if !call.args.is_empty() {
            return Err(unsupported(call));
        }
        let Expr::Path(p) = call.func.as_ref() else {
            return Err(unsupported(call));
        };
        attributes(&p.attrs)?;
        let seg: Vec<_> = p.path.segments.iter().collect();
        for segment in &seg {
            ident(&segment.ident)?;
        }
        if p.qself.is_some()
            || p.path.leading_colon.is_some()
            || seg.len() != 2
            || seg[0].ident != block_name
            || seg[1].ident != "new"
            || seg
                .iter()
                .any(|s| !matches!(s.arguments, syn::PathArguments::None))
        {
            return Err(unsupported(p));
        }
        instances.push(Instance {
            id: instances.len(),
            name: ident(&recipe.ident)?,
            block: block.id,
            location: recipe.span().into(),
        });
    }
    Ok((blocks, instances))
}
