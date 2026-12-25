//! `cargo xtask control-smoke <port> <dir>`: drive an app started with `--control <port>` through the
//! control port: make something, open every panel in the menus and save a screenshot of each into
//! `<dir>`. See `docs/control-protocol.md`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

/// Longest reply read; the menu list is far below this.
const MAX_REPLY: u64 = 16 * 1024 * 1024;

pub fn run(args: &[&str]) -> Result<(), String> {
    let [port, dir] = args else { return Err("usage: cargo xtask control-smoke <port> <dir>".into()) };
    let port: u16 = port.parse().map_err(|_| format!("not a port: `{port}`"))?;
    let dir = std::path::absolute(dir).map_err(|e| format!("{dir}: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stream = TcpStream::connect(("127.0.0.1", port)).map_err(|e| format!("connect to 127.0.0.1:{port}: {e}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(90))).map_err(|e| e.to_string())?;
    let mut app = Client { reader: BufReader::new(stream) };

    app.execute("file.new", json!({"width": 600, "height": 400}))?;
    app.execute("shape.rectangle", json!({"x": 100, "y": 80, "width": 240, "height": 180}))?;
    let panels = panel_ids(&app.call("ui.menu.list", json!({}))?);
    if panels.is_empty() {
        return Err("the menus list no panels".into());
    }
    for panel in &panels {
        app.execute("window.panel", json!({"panel": panel}))?;
        let path = dir.join(format!("panel-{}.png", file_stem(panel)));
        app.call("ui.screenshot", json!({"path": path}))?;
        check_png(&path)?;
    }
    println!("control-smoke: {} panel screenshots in {}", panels.len(), dir.display());
    Ok(())
}

struct Client {
    reader: BufReader<TcpStream>,
}

impl Client {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let request = format!("{}\n", json!({"id": 1, "method": method, "params": params}));
        self.reader.get_mut().write_all(request.as_bytes()).map_err(|e| format!("{method}: {e}"))?;
        let mut line = String::new();
        (&mut self.reader).take(MAX_REPLY).read_line(&mut line).map_err(|e| format!("{method}: {e}"))?;
        result_of(method, &line)
    }

    fn execute(&mut self, command: &str, params: Value) -> Result<Value, String> {
        self.call("engine.execute", json!({"command": command, "params": params})).map_err(|e| format!("{command}: {e}"))
    }
}

/// The `result` of one reply line, or its error.
fn result_of(method: &str, line: &str) -> Result<Value, String> {
    let reply: Value = serde_json::from_str(line).map_err(|e| format!("{method}: bad reply ({e})"))?;
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        return Ok(reply.get("result").cloned().unwrap_or(Value::Null));
    }
    Err(format!("{method}: {}", reply.get("error").and_then(Value::as_str).unwrap_or("no error message")))
}

/// The panels the menus can show, each once, in menu order.
fn panel_ids(menu: &Value) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for entry in menu.as_array().into_iter().flatten() {
        if entry.get("command").and_then(Value::as_str) != Some("window.panel") {
            continue;
        }
        if let Some(id) = entry.get("params").and_then(|p| p.get("panel")).and_then(Value::as_str)
            && !ids.iter().any(|i| i == id)
        {
            ids.push(id.to_string());
        }
    }
    ids
}

/// A panel id as part of a file name.
fn file_stem(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

fn check_png(path: &Path) -> Result<(), String> {
    let mut head = [0u8; 8];
    let read = std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head));
    match read {
        Ok(()) if &head == b"\x89PNG\r\n\x1a\n" => Ok(()),
        Ok(()) => Err(format!("{}: not a PNG", path.display())),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_come_from_the_menu_entries_once_each() {
        let menu = json!([
            {"command": "window.panel", "params": {"panel": "layers"}},
            {"command": "window.panel", "params": {"panel": "layers"}},
            {"command": "file.new", "params": {}},
            {"command": "window.panel", "params": {}},
            {"command": null},
        ]);
        assert_eq!(panel_ids(&menu), ["layers"]);
        assert!(panel_ids(&Value::Null).is_empty());
    }

    #[test]
    fn a_reply_is_its_result_or_its_error() {
        assert_eq!(result_of("m", r#"{"ok":true,"result":3}"#), Ok(json!(3)));
        assert_eq!(result_of("m", r#"{"ok":false,"error":"no"}"#), Err("m: no".into()));
        assert!(result_of("m", "").is_err());
        assert_eq!(file_stem("a/b c"), "a-b-c");
    }
}
