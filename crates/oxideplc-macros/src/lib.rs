//! Trusted native annotations; lifecycle operations run only when explicitly invoked.
use proc_macro::TokenStream;
use quote::quote;
use syn::{spanned::Spanned, *};

fn scalar(ty: &Type) -> bool {
    matches!(ty, Type::Path(p) if p.attrs.is_empty() && p.qself.is_none() && (p.path.is_ident("bool") || p.path.is_ident("i16")))
}
fn state_type(t: &Type) -> bool {
    scalar(t)
        || matches!(t,Type::Path(p) if p.attrs.is_empty() && p.qself.is_none() && p.path.get_ident().is_some_and(|n| n.to_string().starts_with(|c:char| c.is_ascii_uppercase()) && !matches!(n.to_string().as_str(),"String"|"Vec"|"Box")))
}
fn fail(node: &impl Spanned, message: &str) -> Error {
    Error::new(node.span(), message)
}
fn plain(g: &Generics) -> bool {
    g.params.is_empty() && g.where_clause.is_none()
}
fn retained(field: &Field) -> Result<bool> {
    if field.attrs.is_empty() {
        return Ok(false);
    }
    if field.attrs.len() == 1 {
        let a = &field.attrs[0];
        let segments: Vec<_> = a.path().segments.iter().collect();
        if matches!(a.meta, Meta::Path(_))
            && a.path().leading_colon.is_none()
            && segments.len() == 2
            && matches!(segments[0].ident.to_string().as_str(), "oxideplc" | "plc")
            && segments[1].ident == "retain"
        {
            return Ok(true);
        }
    }
    Err(fail(
        field,
        "field accepts only one bare oxideplc::retain or plc::retain marker",
    ))
}
fn validate_block(s: &ItemStruct) -> Result<()> {
    if s.ident == "bool" || s.ident == "i16" {
        return Err(fail(&s.ident, "block name cannot shadow a scalar type"));
    }
    let Fields::Named(fields) = &s.fields else {
        return Err(fail(s, "function_block requires named scalar fields"));
    };
    if !plain(&s.generics)
        || fields.named.is_empty()
        || !s.attrs.is_empty()
        || fields.named.iter().any(|f| {
            !state_type(&f.ty)
                || f.default.is_some()
                || f.modifiers.require_empty().is_err()
                || retained(f).is_err()
                || !matches!(f.vis, Visibility::Inherited)
        })
    {
        return Err(fail(
            s,
            "function_block requires plain private bool/i16 or named enum fields and no other attributes",
        ));
    }
    Ok(())
}
fn validate_cycle(f: &ImplItemFn) -> Result<()> {
    let s = &f.sig;
    let Some(FnArg::Receiver(r)) = s.inputs.first() else {
        return Err(fail(s, "cycle requires &mut self"));
    };
    if !matches!(r.kind, ReceiverKind::Reference(_, None, Some(_))) || r.mutability.is_some() || !r.attrs.is_empty()
        || f.modifiers.require_empty().is_err()
        || !f.attrs.is_empty() || !plain(&s.generics) || s.constness.is_some() || s.asyncness.is_some() || !matches!(s.safety, Safety::Default) || s.abi.is_some() || s.variadic.is_some()
        || !matches!(&s.output, ReturnType::Type(_, t) if scalar(t))
        || s.inputs.iter().skip(1).any(|p| !matches!(p, FnArg::Typed(p) if scalar(&p.ty) && p.attrs.is_empty() && matches!(p.pat.as_ref(), Pat::Ident(p) if p.by_ref.is_none() && p.mutability.is_none() && p.subpat.is_none() && p.attrs.is_empty()))) {
        return Err(fail(s, "cycle requires &mut self, immutable scalar inputs and a bool/i16 result"));
    }
    Ok(())
}
fn validate_data(c: &ItemConst) -> Result<()> {
    let Type::Path(t) = c.ty.as_ref() else {
        return Err(fail(c, "data_block requires a named block type"));
    };
    let Some(name) = t
        .path
        .get_ident()
        .filter(|_| t.attrs.is_empty() && t.qself.is_none())
    else {
        return Err(fail(t, "data_block requires a simple block type"));
    };
    let Expr::Call(call) = c.expr.as_ref() else {
        return Err(fail(c, "data_block requires Block::new()"));
    };
    let Expr::Path(p) = call.func.as_ref() else {
        return Err(fail(call, "data_block requires Block::new()"));
    };
    let seg: Vec<_> = p.path.segments.iter().collect();
    if c.modifiers.require_empty().is_err()
        || !c.attrs.is_empty()
        || !plain(&c.generics)
        || !call.attrs.is_empty()
        || !call.args.is_empty()
        || !p.attrs.is_empty()
        || p.qself.is_some()
        || p.path.leading_colon.is_some()
        || seg.len() != 2
        || seg[0].ident != *name
        || seg[1].ident != "new"
        || seg
            .iter()
            .any(|s| !matches!(s.arguments, PathArguments::None))
    {
        return Err(fail(
            c,
            "data_block requires an unannotated typed const initialized by Block::new()",
        ));
    }
    Ok(())
}
fn expand<T: syn::parse::Parse>(
    args: TokenStream,
    item: TokenStream,
    validate: fn(&T) -> Result<()>,
) -> TokenStream {
    if !args.is_empty() {
        return "compile_error!(\"OxidePLC annotations take no arguments\");"
            .parse()
            .expect("fixed tokens");
    }
    match syn::parse::<T>(item.clone()).and_then(|node| validate(&node)) {
        Ok(()) => item,
        Err(error) => error.into_compile_error().into(),
    }
}
/// Mark instance state and implement explicitly invoked native lifecycle events.
#[proc_macro_attribute]
pub fn function_block(args: TokenStream, item: TokenStream) -> TokenStream {
    if !args.is_empty() {
        return quote!(compile_error!("OxidePLC annotations take no arguments");).into();
    }
    let mut node = match syn::parse::<ItemStruct>(item).and_then(|s| {
        validate_block(&s)?;
        Ok(s)
    }) {
        Ok(s) => s,
        Err(e) => return e.into_compile_error().into(),
    };
    let name = &node.ident;
    let reset: Vec<_> = node
        .fields
        .iter()
        .filter(|f| !retained(f).expect("validated marker"))
        .map(|f| f.ident.as_ref().expect("named field"))
        .collect();
    let implementation = quote! {
        impl ::oxideplc::Lifecycle for #name {
            fn apply_lifecycle(&mut self, event: ::oxideplc::LifecycleEvent) {
                match event {
                    ::oxideplc::LifecycleEvent::ColdStart | ::oxideplc::LifecycleEvent::Reinitialize => { *self = Self::new(); }
                    ::oxideplc::LifecycleEvent::WarmRestart => {
                        let _fresh = Self::new();
                        #(self.#reset = _fresh.#reset;)*
                    }
                }
            }
        }
    };
    for field in &mut node.fields {
        field.attrs.clear();
    }
    quote!(#node #implementation).into()
}
/// Mark a scalar-returning exclusive cycle method without wrapping its body.
#[proc_macro_attribute]
pub fn cycle(args: TokenStream, item: TokenStream) -> TokenStream {
    expand(args, item, validate_cycle)
}
/// Mark a typed constant initializer recipe without creating global state.
#[proc_macro_attribute]
pub fn data_block(args: TokenStream, item: TokenStream) -> TokenStream {
    expand(args, item, validate_data)
}

/// Mark a declarative scan plan. Binding validation happens during analysis/bind.
#[proc_macro_attribute]
pub fn task(args: TokenStream, item: TokenStream) -> TokenStream {
    expand(args, item, |c: &ItemConst| {
        if c.modifiers.require_empty().is_err() || !c.attrs.is_empty() || !plain(&c.generics) {
            return Err(fail(c, "task requires a plain Task constant"));
        }
        Ok(())
    })
}

/// Mark a fixed-preset logical timer recipe; analysis validates its constructor.
#[proc_macro_attribute]
pub fn timer(args: TokenStream, item: TokenStream) -> TokenStream {
    expand(args, item, |c: &ItemConst| {
        if c.modifiers.require_empty().is_err() || !c.attrs.is_empty() || !plain(&c.generics) {
            return Err(fail(c, "timer requires a plain Timer constant"));
        }
        Ok(())
    })
}

/// Mark a fixed-preset logical counter recipe; analysis validates its constructor.
#[proc_macro_attribute]
pub fn counter(args: TokenStream, item: TokenStream) -> TokenStream {
    expand(args, item, |c: &ItemConst| {
        if c.modifiers.require_empty().is_err() || !c.attrs.is_empty() || !plain(&c.generics) {
            return Err(fail(c, "counter requires a plain Counter constant"));
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_requires_default_safety_and_exact_exclusive_receiver() {
        let source = "fn update(&mut self, input: bool) -> bool { input }";
        validate_cycle(&syn::parse_str(source).unwrap()).unwrap();
        let mut explicit_safe: ImplItemFn = syn::parse_str(source).unwrap();
        explicit_safe.sig.safety = Safety::Safe(Default::default());
        assert!(validate_cycle(&explicit_safe).is_err());
        for receiver in [
            "self",
            "mut self",
            "&self",
            "&'static mut self",
            "self: &mut Self",
            "mut self: &mut Self",
        ] {
            let node = syn::parse_str(&source.replace("&mut self", receiver)).unwrap();
            assert!(validate_cycle(&node).is_err(), "{receiver}");
        }
        for qualifier in ["unsafe ", "default ", "const ", "async "] {
            let node = syn::parse_str(&format!("{qualifier}{source}")).unwrap();
            assert!(validate_cycle(&node).is_err(), "{qualifier}");
        }
    }

    #[test]
    fn field_defaults_and_type_attributes_are_not_native_annotation_support() {
        let mut state: ItemStruct = syn::parse_str("struct State { flag: bool }").unwrap();
        let field = state.fields.iter_mut().next().unwrap();
        let Type::Path(ty) = &mut field.ty else {
            unreachable!()
        };
        ty.attrs.push(syn::parse_quote!(#[cfg(any())]));
        assert!(validate_block(&state).is_err());
        let default_field = syn::parse_str("struct State { flag: bool = false }").unwrap();
        assert!(validate_block(&default_field).is_err());
        let default_method =
            syn::parse_str("default fn update(&mut self) -> bool { true }").unwrap();
        assert!(validate_cycle(&default_method).is_err());
    }
}
