//! Source provenance and emission metadata; no paths or generated strings enter semantic IR.
use crate::{Target, diagnostic::Location};
use serde_json::{Value, json};
use std::fmt;

pub use crate::diagnostic::SourceRange;
/// Caller-selected identity; package-relative for Cargo integration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceIdentity {
    pub package: Option<String>,
    pub path: String,
}
impl SourceIdentity {
    pub fn json(&self) -> Value {
        json!({"package":self.package,"path":self.path})
    }
}
pub fn position_json(p: Location) -> Value {
    json!({"line":p.line,"column":p.column})
}
/// Serialize valid JSON without raw terminal/bidi controls. Decoding preserves data.
pub fn json_text(value: Value) -> String {
    let encoded = serde_json::to_string(&value).expect("JSON Value serialization");
    let mut out = String::new();
    for c in encoded.chars() {
        if matches!(c,'\u{7f}'..='\u{9f}'|'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        {
            use std::fmt::Write;
            write!(out, "\\u{:04x}", c as u32).unwrap();
        } else {
            out.push(c);
        }
    }
    out
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mapping {
    pub start: usize,
    pub end: usize,
    pub source: SourceRange,
    pub origin: &'static str,
}
#[derive(Clone, Debug)]
pub struct Compilation {
    pub code: String,
    pub mappings: Vec<Mapping>,
}
impl Compilation {
    pub fn map_json(&self, source: &SourceIdentity, target: Target) -> String {
        let entries:Vec<_>=self.mappings.iter().map(|m|json!({"generated":{"start":m.start,"end":m.end},"source":{"start":position_json(m.source.start),"end":position_json(m.source.end)},"origin":m.origin})).collect();
        json_text(
            json!({"schema_version":1,"kind":"source_map","source":source.json(),"target":target.name(),"generated_bytes":self.code.len(),"mappings":entries}),
        )
    }
}
pub(crate) struct Emission {
    pub result: Compilation,
    enabled: bool,
}
impl Emission {
    pub fn new(header: &str, enabled: bool) -> Self {
        Self {
            result: Compilation {
                code: header.into(),
                mappings: vec![],
            },
            enabled,
        }
    }
    pub fn position(&self) -> usize {
        self.result.code.len()
    }
    pub fn record(&mut self, start: usize, source: SourceRange, origin: &'static str) {
        if self.enabled && start < self.position() {
            self.result.mappings.push(Mapping {
                start,
                end: self.position(),
                source,
                origin,
            });
        }
    }
}
impl fmt::Write for Emission {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.result.code.push_str(s);
        Ok(())
    }
}

/// Operational errors omit hidden tool/OS paths; text mode retains detailed context.
pub fn operational_json() -> String {
    json_text(
        json!({"schema_version":1,"kind":"diagnostic","severity":"error","code":null,"location":null,"source":null,"message":"operation failed; use text diagnostics for details"}),
    )
}
pub fn success_json(action: &str, source: &SourceIdentity) -> String {
    json_text(json!({"schema_version":1,"kind":"success","action":action,"source":source.json()}))
}
