//! Bounded Copy value structs; all layout data is logical, not ABI layout.
use super::*;

pub(super) fn is_record(s: &syn::ItemStruct) -> bool {
    !s.attrs.iter().any(|a| {
        a.path()
            .segments
            .last()
            .is_some_and(|s| s.ident == "function_block")
    })
}
pub(super) fn resolve(node: &syn::Type, records: &[Record]) -> Result<Type> {
    if let syn::Type::Array(a) = node {
        let element = match ty(&a.elem)? {
            Type::Bool => ArrayElement::Bool,
            Type::I16 => ArrayElement::I16,
            _ => return Err(unsupported(&a.elem)),
        };
        return Ok(Type::Array {
            element,
            length: arrays::length(&a.len)?,
        });
    }
    if let Ok(t) = ty(node) {
        return Ok(t);
    }
    if let syn::Type::Path(p) = node
        && p.qself.is_none()
    {
        return Ok(Type::Record(generics::record(&p.path, records)?.id));
    }
    Err(error(
        node,
        "OXIDE-E0003",
        "expected bool, i16 or a declared Copy struct",
    ))
}
pub(super) fn collect(file: &syn::File) -> Result<Vec<Record>> {
    let mut records = Vec::new();
    for item in &file.items {
        let Item::Struct(s) = item else { continue };
        if !is_record(s) {
            continue;
        }
        if s.attrs.len() != 1 || !s.attrs[0].path().is_ident("derive") {
            return Err(unsupported(s));
        }
        let paths = s.attrs[0]
            .parse_args_with(
                syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated,
            )
            .map_err(|e| {
                Diagnostic::new(
                    "OXIDE-E0002",
                    e.span(),
                    "only derive(Clone, Copy) is supported on value structs",
                )
            })?;
        if paths.len() != 2
            || !paths.iter().any(|p| p.is_ident("Copy"))
            || !paths.iter().any(|p| p.is_ident("Clone"))
        {
            return Err(unsupported(&s.attrs[0]));
        }
        if !s.generics.params.is_empty()
            || s.generics.where_clause.is_some()
            || !matches!(
                s.vis,
                syn::Visibility::Inherited | syn::Visibility::Public(_)
            )
        {
            return Err(unsupported(s));
        }
        let name = ident(&s.ident)?;
        if matches!(name.as_str(), "bool" | "i16") {
            return Err(error(
                &s.ident,
                "OXIDE-E0004",
                "struct cannot shadow a scalar type",
            ));
        }
        let syn::Fields::Named(fields) = &s.fields else {
            return Err(unsupported(s));
        };
        if fields.named.is_empty() || fields.named.len() > 32 {
            return Err(error(
                s,
                "OXIDE-E0010",
                "struct requires 1..=32 named fields",
            ));
        }
        if records
            .iter()
            .any(|r: &Record| r.name.eq_ignore_ascii_case(&name))
        {
            return Err(error(
                s,
                "OXIDE-E0004",
                "duplicate or case-insensitive struct name",
            ));
        }
        records.push(Record {
            id: records.len(),
            specialization: None,
            name,
            fields: vec![],
            depth: 0,
            leaf_count: 0,
            logical_bits: 0,
            location: s.span().into(),
        });
    }
    for item in &file.items {
        let Item::Struct(s) = item else { continue };
        if !is_record(s) {
            continue;
        }
        let id = records
            .iter()
            .position(|r| s.ident == r.name)
            .expect("collected type");
        let syn::Fields::Named(fields) = &s.fields else {
            unreachable!()
        };
        let mut names = BTreeSet::new();
        for (field_id, field) in fields.named.iter().enumerate() {
            attributes(&field.attrs)?;
            if !matches!(field.vis, syn::Visibility::Inherited) {
                return Err(unsupported(field));
            }
            let name = ident(field.ident.as_ref().expect("named field"))?;
            if !names.insert(name.clone()) {
                return Err(error(field, "OXIDE-E0004", "duplicate struct field"));
            }
            let t = resolve(&field.ty, &records)?;
            records[id].fields.push(RecordField {
                id: field_id,
                name,
                ty: t,
                location: field.span().into(),
            });
        }
    }
    fn layout(id: usize, records: &mut [Record], active: &mut BTreeSet<usize>) -> Result<()> {
        if records[id].depth != 0 {
            return Ok(());
        }
        if !active.insert(id) {
            return Err(Diagnostic {
                code: "OXIDE-E0003",
                location: records[id].location,
                message: "recursive-sized structs are unsupported".into(),
            });
        }
        let mut depth = 1;
        let mut leaves = 0;
        let mut bits = 0;
        for field in records[id].fields.clone() {
            let (d, l, b) = match field.ty {
                Type::Bool => (0, 1, 1),
                Type::I16 => (0, 1, 16),
                Type::Enum(_) => {
                    return Err(Diagnostic {
                        code: "OXIDE-E0003",
                        location: field.location,
                        message: "enum record fields are not supported".into(),
                    });
                }
                Type::Array { element, length } => (
                    1,
                    length,
                    length * if element == ArrayElement::Bool { 1 } else { 16 },
                ),
                Type::Record(child) => {
                    layout(child, records, active)?;
                    (
                        records[child].depth,
                        records[child].leaf_count,
                        records[child].logical_bits,
                    )
                }
            };
            depth = depth.max(d + 1);
            leaves += l;
            bits += b;
            if depth > 4 || leaves > 32 {
                return Err(Diagnostic {
                    code: "OXIDE-E0010",
                    location: field.location,
                    message: "aggregate exceeds depth 4 or 32 scalar leaves".into(),
                });
            }
        }
        active.remove(&id);
        records[id].depth = depth;
        records[id].leaf_count = leaves;
        records[id].logical_bits = bits;
        Ok(())
    }
    for id in 0..records.len() {
        layout(id, &mut records, &mut BTreeSet::new())?;
    }
    Ok(records)
}

impl Context<'_> {
    pub(super) fn record_field(&self, t: Type, member: &syn::Member) -> Result<&RecordField> {
        let Type::Record(id) = t else {
            return Err(error(
                member,
                "OXIDE-E0003",
                "field access requires a struct",
            ));
        };
        let syn::Member::Named(name) = member else {
            return Err(unsupported(member));
        };
        let name = ident(name)?;
        self.records[id]
            .fields
            .iter()
            .find(|f| f.name == name)
            .ok_or_else(|| error(member, "OXIDE-E0006", "unknown struct field"))
    }
    pub(super) fn construct(
        &mut self,
        node: &syn::ExprStruct,
        out: &mut Vec<Statement>,
    ) -> Result<Expression> {
        attributes(&node.attrs)?;
        if node.qself.is_some() || node.rest.is_some() {
            return Err(unsupported(node));
        }
        let record = generics::record(&node.path, self.records)?.clone();
        if node.fields.len() != record.fields.len() {
            return Err(error(
                node,
                "OXIDE-E0006",
                "struct initializer must supply every field once",
            ));
        }
        let id = self.temp(Type::Record(record.id), node.span());
        let mut names = BTreeSet::new();
        for init in &node.fields {
            attributes(&init.attrs)?;
            let syn::Member::Named(name) = &init.member else {
                return Err(unsupported(init));
            };
            let name = ident(name)?;
            if init.colon_token.is_none() || !names.insert(name.clone()) {
                return Err(unsupported(init));
            }
            let field = record
                .fields
                .iter()
                .find(|f| f.name == name)
                .ok_or_else(|| error(init, "OXIDE-E0006", "unknown initializer field"))?;
            let value = self.expr(&init.expr, out)?;
            self.expect(&value, field.ty)?;
            out.push(Statement::AssignField {
                variable: id,
                path: vec![Projection::Field(field.id)],
                value,
            });
        }
        Ok(self.variable(id, Type::Record(record.id), node.span()))
    }
}
