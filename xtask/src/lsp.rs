use crate::support::*;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

const LIMIT: usize = 8 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(120);
struct Lsp {
    child: Running,
    messages: Receiver<Result<Value>>,
    errors: Receiver<String>,
    stderr: Vec<String>,
    diagnostics: BTreeMap<String, Vec<Value>>,
    checks: u64,
    next_id: u64,
    config: Value,
}
fn read_message(reader: &mut impl BufRead) -> Result<Value> {
    let mut size = None;
    let mut total = 0;
    loop {
        let mut line = String::new();
        require(
            reader.take(8193).read_line(&mut line)? > 0,
            "Language server closed stdout",
        )?;
        total += line.len();
        require(total <= 8192, "LSP headers exceed limit")?;
        if line == "\r\n" || line == "\n" {
            break;
        }
        let (key, value) = line.split_once(':').ok_or("Invalid LSP header")?;
        if key.eq_ignore_ascii_case("content-length") {
            size = Some(value.trim().parse::<usize>()?);
        }
    }
    let size = size.ok_or("Missing LSP Content-Length")?;
    require(size <= LIMIT, "LSP message exceeds capture limit")?;
    let mut bytes = vec![0; size];
    reader.read_exact(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}
impl Lsp {
    fn start(binary: &Path, root: &Path, config: Value) -> Result<Self> {
        let mut child = Running(Some(
            tool(binary, root)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?,
        ));
        let stdout = child.0.as_mut().unwrap().stdout.take().unwrap();
        let stderr = child.0.as_mut().unwrap().stderr.take().unwrap();
        let (send, messages) = mpsc::sync_channel(256);
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let message = read_message(&mut reader);
                let failed = message.is_err();
                if send.send(message).is_err() || failed {
                    break;
                }
            }
        });
        let (send, errors) = mpsc::sync_channel(1024);
        thread::spawn(move || {
            let mut reader = BufReader::new(stderr);
            loop {
                let mut line = String::new();
                match reader.by_ref().take(8192).read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if send.send(line).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Ok(Self {
            child,
            messages,
            errors,
            stderr: Vec::new(),
            diagnostics: BTreeMap::new(),
            checks: 0,
            next_id: 0,
            config,
        })
    }
    fn send(&mut self, value: Value) -> Result<()> {
        let bytes = serde_json::to_vec(&value)?;
        let stdin = self
            .child
            .0
            .as_mut()
            .unwrap()
            .stdin
            .as_mut()
            .ok_or("LSP stdin closed")?;
        write!(stdin, "Content-Length: {}\r\n\r\n", bytes.len())?;
        stdin.write_all(&bytes)?;
        stdin.flush()?;
        Ok(())
    }
    fn notify(&mut self, method: &str, params: Value) -> Result<()> {
        self.send(json!({"jsonrpc":"2.0", "method":method, "params":params}))
    }
    fn receive(&mut self, deadline: Instant) -> Result<Value> {
        require(Instant::now() < deadline, "LSP response timeout")?;
        let message = self
            .messages
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))??;
        self.stderr.extend(self.errors.try_iter());
        require(
            self.stderr.iter().map(String::len).sum::<usize>() <= LIMIT,
            "LSP stderr exceeds capture limit",
        )?;
        if message.get("method").is_some() && message.get("id").is_some() {
            let result = if message["method"] == "workspace/configuration" {
                json!(
                    message["params"]["items"]
                        .as_array()
                        .ok_or("Invalid configuration request")?
                        .iter()
                        .map(|_| self.config.clone())
                        .collect::<Vec<_>>()
                )
            } else {
                Value::Null
            };
            self.send(json!({"jsonrpc":"2.0", "id":message["id"], "result":result}))?;
        } else if message["method"] == "textDocument/publishDiagnostics" {
            let params = &message["params"];
            self.diagnostics.insert(
                params["uri"]
                    .as_str()
                    .ok_or("Missing diagnostics URI")?
                    .into(),
                params["diagnostics"]
                    .as_array()
                    .ok_or("Missing diagnostics")?
                    .clone(),
            );
        } else if message["method"] == "$/progress"
            && message["params"]["token"].to_string().contains("flycheck")
            && message["params"]["value"]["kind"] == "end"
        {
            self.checks += 1;
        }
        Ok(message)
    }
    fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next_id += 1;
        let id = self.next_id;
        self.send(json!({"jsonrpc":"2.0", "id":id, "method":method, "params":params}))?;
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let message = self.receive(deadline)?;
            if message["id"] == id && message.get("method").is_none() {
                require(
                    message.get("error").is_none(),
                    format!("LSP request failed: {message}"),
                )?;
                return Ok(message["result"].clone());
            }
        }
    }
    fn wait(&mut self, predicate: impl Fn(&Self) -> bool) -> Result<()> {
        let deadline = Instant::now() + TIMEOUT;
        while !predicate(self) {
            self.receive(deadline)?;
        }
        Ok(())
    }
    fn diagnostics(&self, uri: &str) -> &[Value] {
        self.diagnostics
            .get(uri)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    fn no_errors(&mut self, since: usize) -> Result<()> {
        self.stderr.extend(self.errors.try_iter());
        require(
            !self.stderr[since..]
                .iter()
                .any(|line| line.contains(" ERROR ") || line.starts_with("error:")),
            format!("Language server stderr: {:?}", &self.stderr[since..]),
        )
    }
    fn change(&mut self, path: &Path, uri: &str, text: &str, version: u64) -> Result<()> {
        fs::write(path, text)?;
        let before = self.checks;
        let errors = self.stderr.len();
        self.notify("textDocument/didChange", json!({"textDocument":{"uri":uri, "version":version}, "contentChanges":[{"text":text}]}))?;
        self.notify("textDocument/didSave", json!({"textDocument":{"uri":uri}}))?;
        self.wait(|s| s.checks > before)?;
        self.no_errors(errors)
    }
    fn close(mut self) -> Result<()> {
        self.request("shutdown", Value::Null)?;
        self.notify("exit", Value::Null)?;
        self.child.0.as_mut().unwrap().stdin.take();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = self.child.0.as_mut().unwrap().try_wait()? {
                self.child.0.take();
                return require(status.success(), "Language server exited unsuccessfully");
            }
            require(
                Instant::now() < deadline,
                "Language server shutdown timeout",
            )?;
            thread::sleep(Duration::from_millis(10));
        }
    }
}
fn tool(binary: impl AsRef<std::ffi::OsStr>, directory: &Path) -> Command {
    let mut cmd = Command::new(binary);
    cmd.current_dir(directory)
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TARGET_DIR", root().join("target/ide-lsp"));
    cmd
}
fn position(text: &str, needle: &str) -> Result<Value> {
    let prefix = &text[..text.find(needle).ok_or("Missing fixture needle")?];
    Ok(
        json!({"line":prefix.bytes().filter(|b| *b == b'\n').count(), "character":prefix.rsplit('\n').next().unwrap().encode_utf16().count()}),
    )
}
fn has_error(diagnostics: &[Value]) -> bool {
    diagnostics.iter().any(|d| d["severity"] == 1)
}
fn has_code(d: &Value, code: &str) -> bool {
    d["code"] == code
}

pub fn run(analyzer: &Path, oxideplc: &Path, report: &Path) -> Result<()> {
    let analyzer = analyzer.canonicalize()?;
    let oxideplc = oxideplc.canonicalize()?;
    let repo = root();
    let fixtures = files(&repo.join("examples/ide"))?;
    let before = hashes(&fixtures)?;
    let compiler_hash = sha(fs::read(&oxideplc)?);
    let analyzer_hash = sha(fs::read(&analyzer)?);
    let temporary = tempfile::Builder::new()
        .prefix("oxide-native-ide-")
        .tempdir()?;
    let project = temporary.path().canonicalize()?;
    let version = command(tool(&analyzer, &project).arg("--version"), 30)?;
    let rustc = command(tool("rustc", &project).arg("--version"), 30)?;
    let cargo = command(tool("cargo", &project).arg("--version"), 30)?;
    for file in files(&repo.join("examples/ide/src"))? {
        let destination = project.join(file.strip_prefix(repo.join("examples/ide"))?);
        fs::create_dir_all(destination.parent().unwrap())?;
        fs::copy(file, destination)?;
    }
    let manifest = fs::read_to_string(repo.join("examples/ide/Cargo.toml"))?.replace(
        "\"../../crates/oxideplc\"",
        &serde_json::to_string(&repo.join("crates/oxideplc"))?,
    );
    fs::write(project.join("Cargo.toml"), manifest)?;
    fs::copy(
        repo.join("examples/ide/Cargo.lock"),
        project.join("Cargo.lock"),
    )?;
    let config = json!({"cargo":{"extraArgs":["--locked", "--offline"], "buildScripts":{"enable":true}}, "procMacro":{"enable":true}, "checkOnSave":true, "check":{"command":"check", "extraArgs":[]}});
    let mut server = Lsp::start(&analyzer, &project, config.clone())?;
    let root_uri = file_uri(&project)?;
    let initialized = server.request("initialize", json!({"processId":std::process::id(), "rootUri":root_uri,
        "capabilities":{"workspace":{"configuration":true}, "window":{"workDoneProgress":true}, "textDocument":{"definition":{"linkSupport":true}}},
        "initializationOptions":config, "workspaceFolders":[{"uri":root_uri, "name":"oxide-native-ide"}]}))?;
    require(
        initialized["capabilities"]["definitionProvider"] != false
            && !initialized["capabilities"]["definitionProvider"].is_null(),
        "Missing definition provider",
    )?;
    server.notify("initialized", json!({}))?;
    let logic = project.join("src/logic.rs");
    let lib = project.join("src/lib.rs");
    let uri = file_uri(&logic)?;
    let lib_uri = file_uri(&lib)?;
    let original = fs::read_to_string(&logic)?;
    let host_text = fs::read_to_string(&lib)?;
    for (uri, text) in [(&uri, &original), (&lib_uri, &host_text)] {
        server.notify(
            "textDocument/didOpen",
            json!({"textDocument":{"uri":uri,"languageId":"rust", "version":1,"text":text}}),
        )?;
    }
    server.wait(|s| s.checks > 0)?;
    server.no_errors(0)?;
    require(
        !server.diagnostics.values().any(|ds| has_error(ds)),
        "Valid fixture has native errors",
    )?;
    let definitions = server.request("textDocument/definition", json!({"textDocument":{"uri":lib_uri}, "position":position(&host_text, "update(enabled)")?}))?;
    let locations = definitions
        .as_array()
        .cloned()
        .unwrap_or_else(|| vec![definitions]);
    require(
        locations.iter().any(|loc| {
            loc.get("targetUri").unwrap_or(&loc["uri"]) == &uri
                && loc.get("targetSelectionRange").unwrap_or(&loc["range"])["start"]["line"]
                    == position(&original, "update(").unwrap()["line"]
        }),
        "Definition did not navigate to src/logic.rs",
    )?;
    let hover = server.request("textDocument/hover", json!({"textDocument":{"uri":lib_uri}, "position":position(&host_text, "apply_lifecycle")?}))?;
    require(
        !hover.is_null() && hover.to_string().contains("apply_lifecycle"),
        "Missing generated lifecycle hover",
    )?;
    let mut cases = vec![
        json!({"case":"valid", "errors":0, "navigation_to":"src/logic.rs", "generated_lifecycle_hover":true}),
    ];
    println!(
        "Valid project: native check, definition navigation and generated lifecycle hover PASS"
    );
    let mismatch = original.replace("self.running = enabled;", "self.running = 7i16;");
    server.change(&logic, &uri, &mismatch, 2)?;
    server.wait(|s| s.diagnostics(&uri).iter().any(|d| has_code(d, "E0308")))?;
    require(
        server.diagnostics(&uri).iter().any(|d| {
            has_code(d, "E0308")
                && d["range"]["start"]["line"] == position(&mismatch, "7i16").unwrap()["line"]
        }),
        "Wrong type-error source line",
    )?;
    cases.push(json!({"case":"native-type-error", "code":"E0308", "original_source_range":true}));
    server.change(&logic, &uri, &original, 3)?;
    server.wait(|s| !has_error(s.diagnostics(&uri)))?;
    let macro_error = original.replace("#[plc::cycle]", "#[plc::cycle(unexpected)]");
    server.change(&logic, &uri, &macro_error, 4)?;
    server.wait(|s| {
        s.diagnostics(&uri).iter().any(|d| {
            d["message"]
                .as_str()
                .is_some_and(|s| s.contains("annotations take no arguments"))
        })
    })?;
    let annotation = server
        .diagnostics(&uri)
        .iter()
        .find(|d| {
            d["message"]
                .as_str()
                .is_some_and(|s| s.contains("annotations take no arguments"))
        })
        .unwrap();
    require(
        annotation["range"]["start"]["line"] == position(&macro_error, "#[plc::cycle")?["line"]
            && !annotation["code"]
                .as_str()
                .unwrap_or("")
                .starts_with("OXIDE-"),
        "Wrong annotation diagnostic",
    )?;
    cases.push(json!({"case":"native-annotation-error", "message":"OxidePLC annotations take no arguments", "original_source_range":true}));
    server.change(&logic, &uri, &original, 5)?;
    server.wait(|s| !has_error(s.diagnostics(&uri)))?;
    let native_only = original.replace(
        "self.running = enabled;",
        "let value: u32 = u32::from(enabled);\n        self.running = value != 0;",
    );
    server.change(&logic, &uri, &native_only, 6)?;
    require(!has_error(server.diagnostics(&uri)), "Native u32 rejected")?;
    command(
        tool("cargo", &project).args([
            "clippy",
            "--locked",
            "--offline",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ]),
        60,
    )?;
    plc_check(&oxideplc, &logic, "OXIDE-E0003")?;
    cases.push(
        json!({"case":"native-valid-plc-restricted", "native":"PASS", "plc_code":"OXIDE-E0003"}),
    );
    let retained = original.replace(
        "    running: bool,",
        "    #[plc::retain]\n    running: bool,",
    );
    server.change(&logic, &uri, &retained, 7)?;
    require(
        !has_error(server.diagnostics(&uri)),
        "Retain native marker rejected",
    )?;
    plc_check(&oxideplc, &logic, "OXIDE-E0016")?;
    cases.push(json!({"case":"consumed-retain-marker", "native":"PASS", "plc_code":"OXIDE-E0016"}));
    server.change(&logic, &uri, &original, 8)?;
    server.wait(|s| !s.diagnostics.values().any(|ds| has_error(ds)))?;
    cases.push(json!({"case":"restore-valid", "errors":0}));
    server.close()?;
    require(
        before == hashes(&fixtures)?
            && compiler_hash == sha(fs::read(&oxideplc)?)
            && analyzer_hash == sha(fs::read(&analyzer)?),
        "Fixture/tools changed during LSP check",
    )?;
    println!("Native/macro diagnostics, restoration and distinct PLC restrictions PASS");
    write_json(
        report,
        &json!({"tool":version, "protocol":"LSP over local stdio", "result":"PASS", "cases":cases, "rustc":rustc, "cargo":cargo,
        "fixture_sha256":before, "compiler_sha256":compiler_hash, "rust_analyzer_sha256":analyzer_hash}),
    )
}
fn plc_check(compiler: &Path, source: &Path, code: &str) -> Result<()> {
    let output = capture(
        Command::new(compiler).arg("check").arg(source).args([
            "--target",
            "s7-1500",
            "--message-format",
            "json",
        ]),
        Duration::from_secs(20),
        LIMIT as u64,
        false,
    )?;
    require(
        output.status.code() == Some(1)
            && serde_json::from_slice::<Value>(&output.stderr)?["code"] == code,
        format!("Expected PLC rejection {code}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn utf16_positions_and_framing() {
        assert_eq!(
            position("x\n😀update()", "update").unwrap(),
            json!({"line":1,"character":2})
        );
        let bytes = serde_json::to_vec(&json!({"result":"😀"})).unwrap();
        let framed = [
            format!("Content-Length: {}\r\n\r\n", bytes.len()).into_bytes(),
            bytes,
        ]
        .concat();
        assert_eq!(read_message(&mut &framed[..]).unwrap()["result"], "😀");
        for invalid in [
            "Content-Length: 9000000\r\n\r\n",
            "\r\n",
            "Content-Length: 2\r\n\r\n{",
        ] {
            assert!(read_message(&mut invalid.as_bytes()).is_err());
        }
    }
    #[test]
    fn local_uri_encodes_spaces_and_unicode() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("a #😀.rs");
        fs::write(&path, "").unwrap();
        let uri = file_uri(&path).unwrap();
        assert!(uri.starts_with("file://"));
        assert!(uri.ends_with("a%20%23%F0%9F%98%80.rs"));
    }
}
