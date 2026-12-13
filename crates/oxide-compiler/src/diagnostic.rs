use std::fmt;

/// Escape untrusted text used as one diagnostic value (including embedded layout).
pub fn escape_controls(value: &str) -> String {
    escaped(value, false)
}
/// Keep formatted diagnostic layout while neutralizing terminal/bidi controls.
pub fn terminal_text(value: &str) -> String {
    escaped(value, true)
}
fn escaped(value: &str, layout: bool) -> String {
    let mut result = String::new();
    for ch in value.chars() {
        let bidi = matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
        if (ch.is_control() && !(layout && matches!(ch, '\n' | '\t'))) || bidi {
            result.extend(ch.escape_default());
        } else {
            result.push(ch);
        }
    }
    result
}

/// One-based source location. Columns count Unicode scalar values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    pub line: usize,
    pub column: usize,
}

impl From<proc_macro2::Span> for Location {
    fn from(span: proc_macro2::Span) -> Self {
        let start = span.start();
        Self {
            line: start.line,
            column: start.column + 1,
        }
    }
}

/// Stable diagnostic identifier and actionable explanation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub location: Location,
    pub message: String,
}

impl Diagnostic {
    pub(crate) fn new(
        code: &'static str,
        span: proc_macro2::Span,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            location: span.into(),
            message: message.into(),
        }
    }

    /// Structured point diagnostic; no source excerpt or implicit absolute path.
    pub fn json(&self, source: &crate::source_map::SourceIdentity) -> String {
        crate::source_map::json_text(
            serde_json::json!({"schema_version":1,"kind":"diagnostic","severity":"error","code":self.code,"location":crate::source_map::position_json(self.location),"source":source.json(),"message":self.message}),
        )
    }
    pub fn render(&self, path: &str, source: &str) -> String {
        let line = source
            .lines()
            .nth(self.location.line.saturating_sub(1))
            .unwrap_or("");
        let prefix: String = line
            .chars()
            .take(self.location.column.saturating_sub(1))
            .collect();
        let caret = escape_controls(&prefix).chars().count();
        format!(
            "error[{}]: {}\n  --> {}:{}:{}\n   |\n{:>3} | {}\n   | {}^\n",
            self.code,
            escape_controls(&self.message),
            escape_controls(path),
            self.location.line,
            self.location.column,
            self.location.line,
            escape_controls(line),
            " ".repeat(caret)
        )
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "error[{}] at {}:{}: {}",
            self.code,
            self.location.line,
            self.location.column,
            escape_controls(&self.message)
        )
    }
}
impl std::error::Error for Diagnostic {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostics_escape_control_and_bidi_data_and_bound_caret_allocation() {
        let d = Diagnostic {
            code: "OXIDE-E0003",
            location: Location { line: 1, column: 4 },
            message: "bad\x1b[2J\u{202e}\nvalue".into(),
        };
        let result = d.render("evil\x1b.rs\nother", "a\t\u{202e}b");
        assert!(!result.contains('\x1b'));
        assert!(!result.contains('\u{202e}'));
        assert!(result.contains("\\u{1b}"));
        assert!(result.contains("\\u{202e}"));
        assert!(result.contains("evil\\u{1b}.rs\\nother"));
        let shown = escape_controls("a\t\u{202e}");
        assert!(result.ends_with(&format!("   | {}^\n", " ".repeat(shown.chars().count()))));
        let forged = Diagnostic {
            location: Location {
                line: 1,
                column: usize::MAX,
            },
            ..d
        };
        assert!(forged.render("input.rs", "abc").len() < 1000);
        assert!(!forged.to_string().contains('\x1b'));
    }
    #[test]
    fn terminal_text_keeps_only_intended_layout_controls() {
        assert_eq!(
            terminal_text("a\nb\tc\x1b\u{2066}\r"),
            "a\nb\tc\\u{1b}\\u{2066}\\r"
        );
    }
}

/// Half-open original source range, in one-based Unicode scalar positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceRange {
    pub start: Location,
    pub end: Location,
}
impl From<proc_macro2::Span> for SourceRange {
    fn from(span: proc_macro2::Span) -> Self {
        let end = span.end();
        Self {
            start: span.into(),
            end: Location {
                line: end.line,
                column: end.column + 1,
            },
        }
    }
}
