//! Compile trusted negative fixtures through the real procedural macro boundary.
use std::{fs, path::PathBuf, process::Command};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn native_macros_reject_invalid_annotations() {
    let root = std::env::temp_dir().join(format!("oxide-macro-errors-{}", std::process::id()));
    fs::create_dir(&root).expect("new private test directory");
    let scratch = Scratch(root);
    fs::create_dir(scratch.0.join("src")).unwrap();
    let support = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let support = support.to_str().unwrap().replace('\\', "/");
    fs::write(scratch.0.join("Cargo.toml"), format!("[package]\nname = \"native-negative\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n[workspace]\n[dependencies]\noxideplc = {{ path = {support:?} }}\n")).unwrap();
    let cases = [
        (
            "#[oxideplc::counter(retain)] const C:bool=true;",
            "take no arguments",
        ),
        ("#[oxideplc::counter] fn bad() {}", "const"),
        (
            "#[oxideplc::timer(retain)] const T:bool=true;",
            "take no arguments",
        ),
        ("#[oxideplc::timer] fn bad() {}", "const"),
        (
            "#[oxideplc::task(period_ms=10)] const T:bool=true;",
            "take no arguments",
        ),
        ("#[oxideplc::task] fn bad() {}", "const"),
        (
            "#[oxideplc::function_block] struct Bad { #[oxideplc::retain(warm)] value:bool }",
            "no other attributes",
        ),
        (
            "#[oxideplc::function_block] struct Bad { #[oxideplc::retain] #[oxideplc::retain] value:bool }",
            "no other attributes",
        ),
        (
            "#[oxideplc::function_block] struct Bad { #[other::retain] value:bool }",
            "no other attributes",
        ),
        (
            "#[oxideplc::function_block] struct i16 { state: bool }",
            "cannot shadow a scalar type",
        ),
        (
            "#[oxideplc::function_block(retain)] struct Bad { state: bool }",
            "take no arguments",
        ),
        (
            "#[oxideplc::function_block(include_str!(\"missing-secret-file\"))] struct Bad { state: bool }",
            "take no arguments",
        ),
        ("#[oxideplc::function_block] fn bad() {}", "struct"),
        (
            "#[oxideplc::function_block] struct Bad { state: String }",
            "private bool/i16",
        ),
        (
            "#[oxideplc::function_block] struct Bad { pub state: bool }",
            "private bool/i16",
        ),
        (
            "struct Bad; impl Bad { #[oxideplc::cycle] fn update(&self) -> bool { true } }",
            "cycle requires",
        ),
        (
            "struct Bad; impl Bad { #[oxideplc::cycle] fn update(&mut self) {} }",
            "cycle requires",
        ),
        (
            "struct Bad; impl Bad { #[oxideplc::cycle] unsafe fn update(&mut self) -> bool { true } }",
            "cycle requires",
        ),
        (
            "struct Bad; impl Bad { #[oxideplc::cycle] fn update(self: &mut Self) -> bool { true } }",
            "cycle requires",
        ),
        (
            "struct Bad; impl Bad { #[oxideplc::cycle] fn update(&'static mut self) -> bool { true } }",
            "cycle requires",
        ),
        (
            "#[oxideplc::data_block] const BAD: bool = true;",
            "Block::new()",
        ),
        (
            "#[oxideplc::data_block] const BAD: Bad = Other::new();",
            "Block::new()",
        ),
        (
            "#[oxideplc::function_block] #[oxideplc::function_block] struct Bad { state: bool }",
            "no other attributes",
        ),
        ("#[oxideplc::unknown] struct Bad { state: bool }", "unknown"),
    ];
    for (source, expected) in cases {
        fs::write(scratch.0.join("src/lib.rs"), source).unwrap();
        let output = Command::new(env!("CARGO"))
            .args(["check", "--offline", "--quiet", "--manifest-path"])
            .arg(scratch.0.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(scratch.0.join("target"))
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success(),
            "invalid fixture compiled: {source}"
        );
        assert!(stderr.contains(expected), "{source}: {stderr}");
        assert!(
            stderr.contains("src"),
            "located native diagnostic required: {stderr}"
        );
    }
}
