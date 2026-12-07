//! `cargo xtask ui-preview [PORT]`: the DSM app in a browser, without DSM.
//!
//! Builds nasdepot with the stand-in that skips DSM's sign-in, fills a fresh
//! folder with example packages, a group and an upload that waits, runs the real
//! server and serves `packaging/synology/ui`. Requests of the app go to the real
//! `nasdepot dsm-api`, run as CGI as DSM would. Only on 127.0.0.1.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use spk_format::testing;

/// Example packages: name, version, display name, description, where.
const EXAMPLES: [(&str, &str, &str, &str, Place); 5] = [
    (
        "backup-butler",
        "3.4.0-2",
        "Backup Butler",
        "Keeps nightly copies of chosen folders.",
        Place::Added("stable"),
    ),
    (
        "media-indexer",
        "1.0.0-7",
        "Media Indexer",
        "Finds photos and films and lists them.",
        Place::Added("beta"),
    ),
    (
        "note-board",
        "0.9.2-1",
        "Note Board",
        "A shared pin board for the family.",
        Place::Added("stable"),
    ),
    (
        "home-weather",
        "1.2.0-3",
        "Home Weather",
        "Readings of the weather station in the garden.",
        Place::Folder,
    ),
    (
        "photo-frame",
        "2.0.1-1",
        "Photo Frame",
        "Shows the newest photos on a tablet.",
        Place::Folder,
    ),
];

#[derive(Clone, Copy)]
enum Place {
    Added(&'static str),
    Folder,
}

pub(crate) fn run(root: &Path, port: u16) -> Result<String, String> {
    let status = Command::new(env!("CARGO"))
        .args(["build", "-p", "nasdepot", "--features", "dsm-stand-in"])
        .current_dir(root)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("cargo build failed".into());
    }
    let program = root.join("target/debug/nasdepot");
    let var = root.join("target/ui-preview");
    if var.exists() {
        std::fs::remove_dir_all(&var).map_err(|e| e.to_string())?;
    }
    let folder = var.join("SPK");
    let seed = var.join("seed");
    for dir in [&folder, &seed] {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let server_port = port.checked_add(1).ok_or("port")?;
    let config = format!(
        "folder = \"{}\"\ndata = \"{}\"\nlisten = \"127.0.0.1:{server_port}\"\nbeta = \"channel\"\n\n[uploads]\nenabled = true\nallow_http = true\n",
        folder.display(),
        var.join("data").display()
    );
    std::fs::write(var.join("nasdepot.toml"), config).map_err(|e| e.to_string())?;
    let nasdepot = |args: &[&str]| -> Result<String, String> {
        let output = Command::new(&program)
            .args(args)
            .env("NASDEPOT_CONFIG", var.join("nasdepot.toml"))
            .env("NASDEPOT_LANGUAGE", "en")
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(format!(
                "{args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    };
    for (name, version, title, description, place) in EXAMPLES {
        let bytes = example(name, version, title, description);
        match place {
            Place::Folder => write(&folder.join(format!("{name}.spk")), &bytes)?,
            Place::Added(channel) => {
                let file = seed.join(format!("{name}.spk"));
                write(&file, &bytes)?;
                nasdepot(&["add", &file.to_string_lossy(), "--channel", channel])?;
            }
        }
    }
    nasdepot(&["feed", "create", "family"])?;
    nasdepot(&["feed", "add", "family", "note-board"])?;
    nasdepot(&["feed", "key", "family", "annas-ds923"])?;
    nasdepot(&["feed", "key", "family", "living-room", "--days", "365"])?;
    let token = nasdepot(&[
        "token",
        "create",
        "github-ci",
        "--right",
        "upload",
        "--package",
        "*",
    ])?;
    let token = token.lines().last().unwrap_or_default().trim().to_owned();
    std::fs::write(var.join("nasdepot.log"), "").map_err(|e| e.to_string())?;
    serve_in_loop(&program, &var)?;
    wait_for(server_port)?;
    let waiting = example(
        "media-indexer",
        "1.1.0-1",
        "Media Indexer",
        "Finds photos and films and lists them.",
    );
    upload(server_port, &token, &waiting)?;
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    let ui = root.join("packaging/synology/ui");
    eprintln!("The app: http://127.0.0.1:{port}/index.html  (German: ?lang=ger)");
    for stream in listener.incoming().flatten() {
        let (ui, program, var) = (ui.clone(), program.clone(), var.clone());
        std::thread::spawn(move || {
            let _ = answer(stream, &ui, &program, &var);
        });
    }
    Ok(String::new())
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// An SPK that passes every check, with a name a person would give it.
fn example(name: &str, version: &str, title: &str, description: &str) -> Vec<u8> {
    let info = testing::INFO
        .replace("\"demo\"", &format!("\"{name}\""))
        .replace("1.0.0-1", version)
        .replace("Demonstration package", description)
        + &format!("displayname=\"{title}\"\n");
    testing::build(&testing::complete(&info))
}

/// Runs the server as the DSM package does: again whenever it stops with 75.
fn serve_in_loop(program: &Path, var: &Path) -> Result<(), String> {
    let (program, var) = (program.to_owned(), var.to_owned());
    std::thread::Builder::new()
        .name("server".into())
        .spawn(move || {
            loop {
                let log = std::fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(var.join("nasdepot.log"));
                let Ok(log) = log else { return };
                let Ok(errors) = log.try_clone() else { return };
                let status = Command::new(&program)
                    .args(["serve", "--config"])
                    .arg(var.join("nasdepot.toml"))
                    .arg("--exit-on-config-change")
                    .env("NASDEPOT_LANGUAGE", "en")
                    .stdout(log)
                    .stderr(errors)
                    .status();
                if status.ok().and_then(|s| s.code()) != Some(75) {
                    eprintln!("The server stopped.");
                    return;
                }
            }
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn wait_for(port: u16) -> Result<(), String> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("the server did not start".into())
}

/// What a CI would send, so that something waits for a decision.
fn upload(port: u16, token: &str, spk: &[u8]) -> Result<(), String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    let head = format!(
        "POST /api/packages HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        spk.len()
    );
    stream
        .write_all(head.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.write_all(spk).map_err(|e| e.to_string())?;
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    if answer.starts_with("HTTP/1.1 20") {
        Ok(())
    } else {
        Err(format!(
            "upload: {}",
            answer.lines().next().unwrap_or_default()
        ))
    }
}

/// One request of the browser: a file of the app, or the app's interface.
fn answer(stream: TcpStream, ui: &Path, program: &Path, var: &Path) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    let mut length = 0_usize;
    let mut headers = Vec::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.trim().split_once(':') {
            let (name, value) = (name.trim().to_ascii_lowercase(), value.trim().to_owned());
            if name == "content-length" {
                length = value.parse().unwrap_or(0);
            }
            headers.push((name, value));
        }
    }
    let mut body = vec![0_u8; length];
    reader.read_exact(&mut body)?;
    let (path, query) = target.split_once('?').unwrap_or((target.as_str(), ""));
    let mut out = stream;
    if path == "/api.cgi" {
        let header = |name: &str| {
            headers
                .iter()
                .find(|(n, _)| n == name)
                .map_or(String::new(), |(_, v)| v.clone())
        };
        let mut child = Command::new(program)
            .arg("dsm-api")
            .arg(var)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("NASDEPOT_DSM_STAND_IN", "1")
            .env("REQUEST_METHOD", &method)
            .env("QUERY_STRING", query)
            .env("CONTENT_LENGTH", length.to_string())
            .env("HTTP_X_NASDEPOT", header("x-nasdepot"))
            .env("HTTP_ACCEPT_LANGUAGE", header("accept-language"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        if let Some(mut input) = child.stdin.take() {
            input.write_all(&body)?;
        }
        let output = child.wait_with_output()?;
        let text = output.stdout;
        let split = text
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .map_or(text.len(), |p| p.saturating_add(4));
        let (head, rest) = text.split_at(split);
        let head = String::from_utf8_lossy(head).replace("Status: ", "HTTP/1.1 ");
        out.write_all(head.trim_end().as_bytes())?;
        out.write_all(
            format!(
                "\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                rest.len()
            )
            .as_bytes(),
        )?;
        out.write_all(rest)?;
        return Ok(());
    }
    let name = path.trim_start_matches('/');
    let name = if name.is_empty() { "index.html" } else { name };
    let safe = !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c));
    let file: PathBuf = ui.join(name);
    match std::fs::read(&file).ok().filter(|_| safe) {
        Some(bytes) => {
            let kind = match file.extension().and_then(|e| e.to_str()) {
                Some("html") => "text/html; charset=utf-8",
                Some("css") => "text/css",
                Some("js") => "text/javascript",
                Some("png") => "image/png",
                Some("svg") => "image/svg+xml",
                _ => "application/octet-stream",
            };
            write!(
                out,
                "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                bytes.len()
            )?;
            out.write_all(&bytes)
        }
        None => out
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    }
}
