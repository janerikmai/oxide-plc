//! Parser upgrades must not widen the compiler's statically checked subset.
use oxide_compiler::{Target, analyze, check, compile, compile_with_map};

const BLOCK: &str = "#[oxideplc::function_block] struct Motor { running: bool }\n\
impl Motor {\n\
    const fn new() -> Self { Self { running: false } }\n\
    #[oxideplc::cycle] fn update(&mut self, input: bool) -> bool {\n\
        self.running = input; self.running\n\
    }\n\
}\n";
const ENUM: &str = "#[derive(Clone, Copy, PartialEq, Eq)] enum Mode { Off, On }\n\
fn gate(input: bool) -> bool {\n\
    let mode = if input { Mode::On } else { Mode::Off };\n\
    match mode { Mode::Off => false, Mode::On => true }\n\
}\n";

fn rejected(source: &str, code: &str) {
    let diagnostic = analyze(source).expect_err(source);
    assert_eq!(diagnostic.code, code, "{source}: {diagnostic}");
    assert!(diagnostic.location.line > 0 && diagnostic.location.column > 0);
    for target in [Target::S7_1200, Target::S7_1500, Target::IecSt] {
        assert_eq!(check(source, target).unwrap_err(), diagnostic);
        assert_eq!(compile(source, target).unwrap_err(), diagnostic);
        assert_eq!(compile_with_map(source, target).unwrap_err(), diagnostic);
    }
}

#[test]
fn ordinary_signatures_exclusive_cycles_and_exhaustive_matches_remain_supported() {
    for source in [BLOCK, ENUM] {
        analyze(source).unwrap();
        for target in [Target::S7_1200, Target::S7_1500] {
            let mapped = compile_with_map(source, target).unwrap();
            assert_eq!(mapped.code, compile(source, target).unwrap());
            assert!(!mapped.mappings.is_empty());
        }
    }
    let scalar = "pub fn gate(input: bool) -> bool { let result: bool = input; result }";
    for target in [Target::S7_1200, Target::S7_1500, Target::IecSt] {
        check(scalar, target).unwrap();
    }
}

#[test]
fn relocated_match_guards_remain_rejected_even_when_unreachable() {
    for guard in [
        "if input",
        "if false",
        "if include_str!(\"missing-secret-file\")",
    ] {
        let source = ENUM.replace("Mode::Off =>", &format!("Mode::Off {guard} =>"));
        rejected(&source, "OXIDE-E0002");
        // Preserve the original arm-start location rather than pointing into its guard.
        let diagnostic = analyze(&source).unwrap_err();
        assert_eq!(diagnostic.location.line, 4);
        assert_eq!(diagnostic.location.column, 14);
    }
}

#[test]
fn explicit_safety_impl_modifiers_and_noncanonical_receivers_remain_rejected() {
    for source in [
        "unsafe fn gate() -> bool { true }".to_owned(),
        BLOCK.replace("const fn new", "const unsafe fn new"),
        BLOCK.replace("fn update", "unsafe fn update"),
    ] {
        rejected(&source, "OXIDE-E0002");
    }
    rejected("safe fn gate() -> bool { true }", "OXIDE-E0001");
    for source in [
        BLOCK.replace("impl Motor", "default impl Motor"),
        BLOCK.replace("fn update", "default fn update"),
        BLOCK.replace("const fn new", "default const fn new"),
        BLOCK.replace("impl Motor", "unsafe impl Motor"),
        BLOCK.replace("impl Motor", "impl !Send for Motor"),
    ] {
        rejected(&source, "OXIDE-E0002");
    }
    for receiver in [
        "self",
        "mut self",
        "&self",
        "&'static mut self",
        "self: &mut Self",
        "mut self: &mut Self",
    ] {
        rejected(&BLOCK.replace("&mut self", receiver), "OXIDE-E0002");
    }
}

#[test]
fn new_parser_field_defaults_cannot_be_discarded() {
    for source in [
        BLOCK.replace("running: bool }", "running: bool = false }"),
        "#[derive(Clone, Copy)] struct Value { number: i16 = 1 }".into(),
        "#[derive(Clone, Copy)] struct Value<const N: usize> { numbers: [i16; N] = [1; N] }".into(),
    ] {
        rejected(&source, "OXIDE-E0002");
    }
}

#[test]
fn unparsed_type_attributes_remain_located_syntax_errors() {
    for source in [
        "fn gate() -> #[cfg(any())] bool { true }".to_owned(),
        BLOCK.replace("running: bool }", "running: #[cfg(any())] bool }"),
    ] {
        rejected(&source, "OXIDE-E0001");
    }
}
