//! Finite const-length record specialization, without evaluating input code.
use super::*;
use syn::visit::{self, Visit};

fn argument(path: &syn::Path) -> Result<(String, usize)> {
    if path.leading_colon.is_some() || path.segments.len() != 1 {
        return Err(unsupported(path));
    }
    let segment = &path.segments[0];
    let name = ident(&segment.ident)?;
    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return Err(error(
            path,
            "OXIDE-E0015",
            "explicit literal const argument required",
        ));
    };
    if args.args.len() != 1 {
        return Err(unsupported(args));
    }
    let syn::GenericArgument::Const(value) = &args.args[0] else {
        return Err(error(
            args,
            "OXIDE-E0015",
            "only a literal const length is supported",
        ));
    };
    Ok((name, arrays::length(value)?))
}
fn name(template: &str, length: usize) -> String {
    format!("{template}__n{length}")
}
pub(super) fn record<'a>(path: &syn::Path, records: &'a [Record]) -> Result<&'a Record> {
    let found = if let Some(n) = path.get_ident() {
        let n = ident(n)?;
        records
            .iter()
            .find(|r| r.name == n && r.specialization.is_none())
    } else {
        let (template, length) = argument(path)?;
        records.iter().find(|r| {
            r.specialization
                .as_ref()
                .is_some_and(|s| s.template == template && s.length == length)
        })
    };
    found.ok_or_else(|| error(path, "OXIDE-E0003", "unknown concrete Copy record"))
}
fn substitute(s: &syn::ItemStruct, parameter: &str, length: usize) -> syn::ItemStruct {
    let mut s = s.clone();
    s.generics = syn::Generics::default();
    s.ident = syn::Ident::new(&name(&s.ident.to_string(), length), s.ident.span());
    for field in &mut s.fields {
        if let syn::Type::Array(array) = &mut field.ty
            && let Expr::Path(p) = &array.len
            && p.path.is_ident(parameter)
        {
            array.len = Expr::Lit(syn::ExprLit {
                attrs: vec![],
                lit: syn::Lit::Int(syn::LitInt::new(&format!("{length}usize"), p.span())),
            });
        }
    }
    s
}
struct Requests<'a> {
    templates: &'a BTreeMap<String, (syn::ItemStruct, String)>,
    values: BTreeMap<(String, usize), proc_macro2::Span>,
    failure: Option<Diagnostic>,
}
impl<'ast> Visit<'ast> for Requests<'_> {
    fn visit_path(&mut self, path: &'ast syn::Path) {
        if self.failure.is_some() {
            return;
        }
        if path.segments.len() == 1 {
            let segment = &path.segments[0];
            if self.templates.contains_key(&segment.ident.to_string())
                && !matches!(segment.arguments, syn::PathArguments::None)
            {
                match argument(path) {
                    Ok(key) => {
                        self.values.entry(key).or_insert(path.span());
                        if self.values.len() > 8 {
                            self.failure = Some(error(
                                path,
                                "OXIDE-E0010",
                                "module exceeds 8 concrete generic records",
                            ));
                        }
                    }
                    Err(e) => self.failure = Some(e),
                }
            }
        }
        visit::visit_path(self, path);
    }
}
struct SourceNames<'a> {
    generated: &'a BTreeMap<String, RecordSpecialization>,
    failure: Option<Diagnostic>,
}
impl<'ast> Visit<'ast> for SourceNames<'_> {
    fn visit_path(&mut self, path: &'ast syn::Path) {
        if let Some(id) = path.get_ident()
            && self
                .generated
                .keys()
                .any(|n| n.eq_ignore_ascii_case(&id.to_string()))
        {
            self.failure = Some(error(
                path,
                "OXIDE-E0015",
                "generated record names cannot be referenced directly",
            ));
        }
        visit::visit_path(self, path);
    }
}
pub(super) fn expand(
    file: &syn::File,
) -> Result<(syn::File, BTreeMap<String, RecordSpecialization>)> {
    let mut templates = BTreeMap::new();
    for item in &file.items {
        let Item::Struct(s) = item else { continue };
        if !records::is_record(s) || s.generics.params.is_empty() {
            continue;
        }
        let n = ident(&s.ident)?;
        if matches!(n.as_str(), "bool" | "i16") {
            return Err(error(
                s,
                "OXIDE-E0004",
                "generic record cannot shadow a scalar type",
            ));
        }
        if n.len() > 40 || s.generics.params.len() != 1 || s.generics.where_clause.is_some() {
            return Err(error(
                s,
                "OXIDE-E0015",
                "generic records require one const usize parameter and a name up to 40 bytes",
            ));
        }
        let syn::GenericParam::Const(p) = &s.generics.params[0] else {
            return Err(unsupported(&s.generics));
        };
        attributes(&p.attrs)?;
        let parameter = ident(&p.ident)?;
        if p.default.is_some()
            || !matches!(&p.ty, syn::Type::Path(t) if t.qself.is_none() && t.path.is_ident("usize"))
        {
            return Err(unsupported(p));
        }
        let mut used = false;
        for field in &s.fields {
            if let syn::Type::Array(a) = &field.ty {
                ty(&a.elem)?;
                if matches!(&a.len, Expr::Path(p) if p.qself.is_none() && p.attrs.is_empty() && p.path.is_ident(&parameter))
                {
                    used = true;
                } else {
                    arrays::length(&a.len)?;
                }
            } else {
                ty(&field.ty)?;
            }
        }
        if !used {
            return Err(error(
                s,
                "OXIDE-E0015",
                "const parameter must size a scalar array field",
            ));
        }
        // Validate even unused templates with the same record rules as instances.
        let mut probe = file.clone();
        probe.items = vec![Item::Struct(substitute(s, &parameter, 1))];
        records::collect(&probe)?;
        if templates.insert(n, (s.clone(), parameter)).is_some() {
            return Err(error(s, "OXIDE-E0004", "duplicate generic template"));
        }
    }
    let mut requests = Requests {
        templates: &templates,
        values: BTreeMap::new(),
        failure: None,
    };
    requests.visit_file(file);
    if let Some(e) = requests.failure {
        return Err(e);
    }
    let mut expanded = file.clone();
    expanded.items.retain(
        |i| !matches!(i, Item::Struct(s) if records::is_record(s) && !s.generics.params.is_empty()),
    );
    let mut identities = BTreeMap::new();
    for ((template, length), span) in requests.values {
        let (s, parameter) = &templates[&template];
        let concrete = substitute(s, parameter, length);
        let concrete_name = name(&template, length);
        // All top-level source namespaces participate, including unused declarations.
        for item in &file.items {
            let id = match item {
                Item::Struct(s) => Some(&s.ident),
                Item::Enum(e) => Some(&e.ident),
                Item::Fn(f) => Some(&f.sig.ident),
                Item::Const(c) => Some(&c.ident),
                _ => None,
            };
            if id.is_some_and(|n| n.to_string().eq_ignore_ascii_case(&concrete_name)) {
                return Err(Diagnostic::new(
                    "OXIDE-E0004",
                    span,
                    "generated specialization name collides with a source declaration",
                ));
            }
        }
        identities.insert(concrete_name, RecordSpecialization { template, length });
        expanded.items.push(Item::Struct(concrete));
    }
    let mut source_names = SourceNames {
        generated: &identities,
        failure: None,
    };
    source_names.visit_file(file);
    if let Some(e) = source_names.failure {
        return Err(e);
    }
    // Concrete uses in ordinary record fields resolve through generated identities.
    for item in &mut expanded.items {
        if let Item::Struct(s) = item {
            for field in &mut s.fields {
                if let syn::Type::Path(p) = &mut field.ty
                    && p.path.segments.len() == 1
                    && templates.contains_key(&p.path.segments[0].ident.to_string())
                {
                    let (template, length) = argument(&p.path)?;
                    p.path = syn::Path::from(syn::Ident::new(&name(&template, length), p.span()));
                }
            }
        }
    }
    Ok((expanded, identities))
}
