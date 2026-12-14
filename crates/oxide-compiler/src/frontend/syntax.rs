//! Reject additional parser data before lowering can discard it.
//! syn's visitors intentionally skip non-exhaustive modifier structs.
use super::*;
use syn::visit::{self, Visit};

pub(super) fn validate(file: &syn::File) -> Result<()> {
    if file.frontmatter.is_some() {
        return Err(unsupported(file));
    }
    let mut validator = Extensions { failure: None };
    validator.visit_file(file);
    validator.failure.map_or(Ok(()), Err)
}
struct Extensions {
    failure: Option<Diagnostic>,
}
impl Extensions {
    fn reject(&mut self, node: &impl Spanned) {
        if self.failure.is_none() {
            self.failure = Some(unsupported(node));
        }
    }
    fn type_attributes(&mut self, attrs: &[syn::Attribute]) {
        if let Some(attr) = attrs.first() {
            self.reject(attr);
        }
    }
}
impl<'ast> Visit<'ast> for Extensions {
    fn visit_item_const(&mut self, node: &'ast syn::ItemConst) {
        if node.modifiers.require_empty().is_err() {
            self.reject(node);
        }
        visit::visit_item_const(self, node);
    }
    fn visit_field(&mut self, node: &'ast syn::Field) {
        if node.default.is_some() || node.modifiers.require_empty().is_err() {
            self.reject(node);
        }
        visit::visit_field(self, node);
    }
    fn visit_local(&mut self, node: &'ast syn::Local) {
        if node.modifiers.require_empty().is_err() {
            self.reject(node);
        }
        visit::visit_local(self, node);
    }
    fn visit_type_path(&mut self, node: &'ast syn::TypePath) {
        self.type_attributes(&node.attrs);
        visit::visit_type_path(self, node);
    }
    fn visit_type_array(&mut self, node: &'ast syn::TypeArray) {
        self.type_attributes(&node.attrs);
        visit::visit_type_array(self, node);
    }
    fn visit_type_group(&mut self, node: &'ast syn::TypeGroup) {
        self.type_attributes(&node.attrs);
        visit::visit_type_group(self, node);
    }
    fn visit_type_paren(&mut self, node: &'ast syn::TypeParen) {
        self.type_attributes(&node.attrs);
        visit::visit_type_paren(self, node);
    }
}
