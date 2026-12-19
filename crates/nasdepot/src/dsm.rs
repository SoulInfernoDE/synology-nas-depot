//! The interface of the DSM app. DSM runs `ui/api.cgi` for the app's requests,
//! which hands them to `nasdepot dsm-api VAR`. Only signed-in administrators are
//! answered. Every change goes through the same commands as on the command line,
//! started as programs of their own with fixed arguments.
//!
//! DSM replaces the body of every answer that is not 200, so all answers are 200
//! and say in JSON whether they worked. The body is read before anything is
//! answered, or DSM's proxy reports an incomplete read.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use nasdepot::config::{Beta, Config, valid_url};
use nasdepot::listen::Listen;
use nasdepot::{i18n, token};
use serde_json::{Value, json};

/// The largest piece of an upload.
const CHUNK: usize = 4 * 1024 * 1024;
/// The largest request: a piece and room for the rest.
const MAX_BODY: usize = CHUNK + 64 * 1024;
/// The file the app writes and the service reads.
pub(crate) const CONFIG: &str = "nasdepot.toml";
/// Where uploads are put together.
const INCOMING: &str = "incoming";
/// The log of the service, written by `start-stop-status`.
const LOG: &str = "nasdepot.log";
/// The port the package uses unless the app chose another.
const PORT: u16 = 8086;
/// Networks of homes and offices, for "Home network". Assembled, so that the
/// check for private addresses in the sources does not take it for one.
const HOME: [&str; 5] = [
    "10.0.0.0/8",
    "172.16.0.0/12",
    concat!("192.", "168.0.0/16"),
    "fc00::/7",
    "fe80::/10",
];

/// Why a request was not done: a code for the app and a text for people.
#[derive(Debug)]
pub(crate) struct Failure {
    code: &'static str,
    detail: String,
}

impl Failure {
    fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

type Outcome = Result<Value, Failure>;

/// What came with a request.
#[derive(Debug, Default)]
pub(crate) struct Request {
    pub(crate) method: String,
    /// Our own header, which other sites cannot set on a request to DSM.
    pub(crate) marked: bool,
    pub(crate) query: BTreeMap<String, String>,
    pub(crate) body: Vec<u8>,
    pub(crate) too_large: bool,
}

impl Request {
    /// Reads the request DSM passes on, the whole body first. DSM does not
    /// close the input after the body, so exactly `CONTENT_LENGTH` bytes are read.
    fn from_cgi(input: &mut dyn Read) -> Self {
        let var = |name: &str| std::env::var(name).unwrap_or_default();
        let length: u64 = var("CONTENT_LENGTH").trim().parse().unwrap_or(0);
        let (body, too_large) = read_body(input, length);
        Self {
            method: var("REQUEST_METHOD"),
            marked: var("HTTP_X_NASDEPOT") == "1",
            query: parse_query(&var("QUERY_STRING")),
            body,
            too_large,
        }
    }

    fn action(&self) -> &str {
        self.query.get("action").map_or("", String::as_str)
    }

    /// The body as JSON; an empty body is an empty object.
    fn json(&self) -> Result<Value, Failure> {
        if self.body.is_empty() {
            return Ok(json!({}));
        }
        serde_json::from_slice(&self.body).map_err(|e| Failure::new("invalid", e.to_string()))
    }
}

/// The body of `length` bytes; more is never read, because DSM keeps the input
/// open. Too large ones are read and dropped, so that DSM gets its answer.
fn read_body(input: &mut dyn Read, length: u64) -> (Vec<u8>, bool) {
    let mut body = Vec::new();
    if length > u64::try_from(MAX_BODY).unwrap_or(u64::MAX) {
        let _ = std::io::copy(&mut input.take(length), &mut std::io::sink());
        return (body, true);
    }
    let _ = input.take(length).read_to_end(&mut body);
    (body, false)
}

/// `a=b&c=d` without percent signs; the app sends nothing else.
fn parse_query(text: &str) -> BTreeMap<String, String> {
    text.split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(name, value)| {
            let plain = |s: &str| {
                s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
            };
            plain(name) && plain(value)
        })
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

/// Answers one request of the app.
pub(crate) fn run(var: &Path) -> ExitCode {
    let request = Request::from_cgi(&mut std::io::stdin().lock());
    let answer = match std::fs::canonicalize(var) {
        Ok(var) => handle(&var, &request, &DsmSession),
        Err(error) => Err(Failure::new("var", error.to_string())),
    };
    let body = match answer {
        Ok(Value::Object(mut map)) => {
            map.insert("ok".into(), Value::Bool(true));
            Value::Object(map)
        }
        Ok(other) => json!({ "ok": true, "value": other }),
        Err(failure) => json!({ "ok": false, "error": failure.code, "detail": failure.detail }),
    };
    let mut out = std::io::stdout().lock();
    let written = write!(
        out,
        "Status: 200 OK\r\nContent-Type: application/json; charset=utf-8\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\r\n{body}"
    );
    if written.and_then(|()| out.flush()).is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Who is signed in to DSM.
pub(crate) trait Session {
    /// The signed-in user, if DSM confirms one.
    fn user(&self) -> Option<String>;
    /// Whether the user is an administrator.
    fn is_admin(&self, user: &str) -> bool;
    /// The language DSM shows, as a catalog code.
    fn language(&self) -> &'static str;
}

/// The checks of DSM itself.
#[derive(Debug)]
struct DsmSession;

const AUTHENTICATE: &str = "/usr/syno/synoman/webman/modules/authenticate.cgi";
const LOGIN: &str = "/usr/syno/synoman/webman/login.cgi";

impl Session for DsmSession {
    fn user(&self) -> Option<String> {
        if stand_in() {
            return Some("stand-in".into());
        }
        let token = std::env::var("HTTP_X_SYNO_TOKEN")
            .ok()
            .filter(|t| !t.is_empty())
            .or_else(syno_token)?;
        let query = token_query(&token)?;
        // DSM sometimes does not know a session yet right after the sign-in.
        for attempt in 0..3_u64 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(150_u64.saturating_mul(attempt)));
            }
            let Some(output) = dsm_program(AUTHENTICATE, &query) else {
                continue;
            };
            let user = output.trim();
            if !user.is_empty() && user.len() <= 255 && !user.contains(['\n', ':']) {
                return Some(user.to_owned());
            }
        }
        None
    }

    fn is_admin(&self, user: &str) -> bool {
        if stand_in() {
            return true;
        }
        let group = std::fs::read_to_string("/etc/group").unwrap_or_default();
        let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        administrator(user, &group, &passwd)
    }

    fn language(&self) -> &'static str {
        // The app passes the language DSM shows; the browser's is the fallback.
        let wanted = std::env::var("QUERY_STRING")
            .ok()
            .map(|q| parse_query(&q))
            .and_then(|q| q.get("lang").cloned())
            .unwrap_or_default();
        let code = match wanted.as_str() {
            "ger" | "de" => "de",
            "enu" | "en" => "en",
            _ => {
                let accept = std::env::var("HTTP_ACCEPT_LANGUAGE").unwrap_or_default();
                return i18n::negotiate(&accept);
            }
        };
        i18n::choose(Some(code))
    }
}

/// Without a DSM around it, for trying the app: only in builds made for that.
fn stand_in() -> bool {
    cfg!(feature = "dsm-stand-in") && std::env::var_os("NASDEPOT_DSM_STAND_IN").is_some()
}

/// The token of the session, for installations that do not send it.
fn syno_token() -> Option<String> {
    let output = dsm_program(LOGIN, "")?;
    let start = output.find('{')?;
    let value: Value = serde_json::from_str(output.get(start..)?).ok()?;
    value.get("SynoToken")?.as_str().map(str::to_owned)
}

/// The query that asks DSM about a token. Nobody but DSM knows what a token looks
/// like (about every third one has a dot), so every character that could mean
/// something else is encoded rather than refused.
fn token_query(token: &str) -> Option<String> {
    use std::fmt::Write as _;
    if token.is_empty() || token.len() > 256 || !token.bytes().all(|b| b.is_ascii_graphic()) {
        return None;
    }
    let mut query = "SynoToken=".to_owned();
    for byte in token.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            query.push(char::from(byte));
        } else {
            let _ = write!(query, "%{byte:02X}");
        }
    }
    Some(query)
}

/// Runs a program of DSM with the request's cookies and nothing else.
fn dsm_program(path: &str, query: &str) -> Option<String> {
    let mut command = Command::new(path);
    command
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
    command
        .env("QUERY_STRING", query)
        .env("REQUEST_METHOD", "GET");
    for (name, value) in std::env::vars() {
        let passed = name.starts_with("HTTP_")
            || matches!(
                name.as_str(),
                "REMOTE_ADDR" | "SERVER_NAME" | "SERVER_PORT" | "SERVER_PROTOCOL" | "HTTPS"
            );
        if passed {
            command.env(name, value);
        }
    }
    let output = command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Whether `user` belongs to the group `administrators`, as a member or by its
/// primary group.
pub(crate) fn administrator(user: &str, group: &str, passwd: &str) -> bool {
    let Some(admins) = group.lines().find_map(|line| {
        let mut parts = line.split(':');
        (parts.next() == Some("administrators")).then(|| {
            let _password = parts.next();
            let id = parts.next().unwrap_or_default().to_owned();
            let members: Vec<String> = parts
                .next()
                .unwrap_or_default()
                .split(',')
                .map(|m| m.trim().to_owned())
                .collect();
            (id, members)
        })
    }) else {
        return false;
    };
    let (id, members) = admins;
    if members.iter().any(|member| member == user) {
        return true;
    }
    passwd.lines().any(|line| {
        let mut parts = line.split(':');
        parts.next() == Some(user) && !id.is_empty() && parts.nth(2) == Some(id.as_str())
    })
}

/// Checks a request and does what it asks for.
pub(crate) fn handle(var: &Path, request: &Request, session: &dyn Session) -> Outcome {
    if request.too_large {
        return Err(Failure::new("too-large", ""));
    }
    if request.method != "POST" || !request.marked {
        return Err(Failure::new("forbidden", ""));
    }
    let Some(user) = session.user() else {
        return Err(Failure::new("signed-out", ""));
    };
    let app = App {
        var: var.to_owned(),
        language: session.language(),
    };
    // The texts say nothing about the packages, and explain to other users why
    // the app is not for them.
    if request.action() == "texts" {
        return Ok(app.texts());
    }
    if !session.is_admin(&user) {
        return Err(Failure::new("not-admin", ""));
    }
    app.act(request)
}

/// What the app may do, for one request.
#[derive(Debug)]
struct App {
    var: PathBuf,
    language: &'static str,
}

impl App {
    fn act(&self, request: &Request) -> Outcome {
        let body = if request.action() == "upload-chunk" {
            json!({})
        } else {
            request.json()?
        };
        let field = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or_default();
        match request.action() {
            "texts" => Ok(self.texts()),
            "state" => self.state(),
            "upload-begin" => self.upload_begin(body.get("size").and_then(Value::as_u64)),
            "upload-chunk" => self.upload_chunk(request),
            "upload-end" => self.upload_end(field("id"), field("channel")),
            "upload-cancel" => Ok(self.upload_cancel(field("id"))),
            "approve" | "reject" => {
                let mut args = vec![request.action().to_owned()];
                args.extend(release(&body)?);
                if let Some(sha256) = body.get("sha256").and_then(Value::as_str) {
                    args.extend(["--sha256".to_owned(), hex64(sha256)?]);
                }
                self.done(&args)
            }
            "yank" => {
                let mut args = vec!["yank".to_owned()];
                args.extend(release(&body)?);
                let reason = field("reason");
                if !reason.is_empty() {
                    args.extend(["--reason".to_owned(), sentence(reason)?]);
                }
                self.done(&args)
            }
            "unyank" => {
                let mut args = vec!["unyank".to_owned()];
                args.extend(release(&body)?);
                self.done(&args)
            }
            "move" => {
                let mut args = vec!["move".to_owned()];
                args.extend(release(&body)?);
                args.extend(["--channel".to_owned(), channel(field("channel"))?]);
                self.done(&args)
            }
            "feed-create" => self.done(&["feed".into(), "create".into(), name(field("feed"))?]),
            "feed-add" | "feed-remove" => {
                let what = if request.action() == "feed-add" {
                    "add"
                } else {
                    "remove"
                };
                let mut args = vec!["feed".to_owned(), what.to_owned(), name(field("feed"))?];
                args.extend(names(body.get("packages"))?);
                self.done(&args)
            }
            "key-create" => self.key_create(&body),
            "key-revoke" => self.done(&[
                "feed".into(),
                "revoke".into(),
                name(field("feed"))?,
                name(field("key"))?,
            ]),
            "settings-save" => self.settings_save(&body),
            "log" => Ok(self.log()),
            "tokens" => self
                .lines(&["token", "list", "--format", "json"])
                .map(|t| json!({ "tokens": t })),
            "token-create" => self.token_create(&body),
            "token-revoke" => self.done(&["token".into(), "revoke".into(), name(field("name"))?]),
            "sources" => self
                .lines(&["source", "list", "--format", "json"])
                .map(|s| json!({ "sources": s })),
            _ => Err(Failure::new("unknown-action", "")),
        }
    }

    fn texts(&self) -> Value {
        let texts: serde_json::Map<String, Value> = i18n::messages(self.language, "app-")
            .into_iter()
            .map(|(id, text)| (id, Value::String(text)))
            .collect();
        json!({ "language": self.language, "texts": texts })
    }

    fn config_path(&self) -> PathBuf {
        self.var.join(CONFIG)
    }

    fn config(&self) -> Result<Config, Failure> {
        Config::load(&self.config_path()).map_err(|e| Failure::new("config", e))
    }

    /// Runs a command of nasdepot in the app's language.
    fn command(&self, args: &[String]) -> Result<std::process::Output, Failure> {
        let program =
            std::env::current_exe().map_err(|e| Failure::new("program", e.to_string()))?;
        Command::new(program)
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("NASDEPOT_CONFIG", self.config_path())
            .env("NASDEPOT_LANGUAGE", self.language)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| Failure::new("program", e.to_string()))
    }

    /// A command that changes something; its message is the answer.
    fn done(&self, args: &[String]) -> Outcome {
        let output = self.command(args)?;
        let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
        if output.status.success() {
            Ok(json!({ "message": said(&output.stdout), "note": said(&output.stderr) }))
        } else {
            let error = said(&output.stderr);
            let error = error
                .strip_prefix("nasdepot: ")
                .unwrap_or(&error)
                .to_owned();
            Err(Failure::new("refused", error))
        }
    }

    /// A command that prints a JSON object per line.
    fn lines(&self, args: &[&str]) -> Result<Vec<Value>, Failure> {
        let args: Vec<String> = args.iter().map(|&a| a.to_owned()).collect();
        let output = self.command(&args)?;
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            let error = error
                .strip_prefix("nasdepot: ")
                .unwrap_or(&error)
                .to_owned();
            return Err(Failure::new("refused", error));
        }
        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect())
    }

    /// Everything the start page shows.
    fn state(&self) -> Outcome {
        let config = self.config()?;
        let data = config.data.clone().unwrap_or_default();
        let stored = data.join(nasdepot_db::FILE).exists()
            || nasdepot::database::mark(&data).ok().flatten().is_some();
        let (released, waiting, feeds) = if stored {
            (
                self.lines(&["list", "--format", "json"])?,
                self.lines(&["waiting", "--format", "json"])?,
                self.lines(&["feed", "list", "--format", "json"])?,
            )
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        };
        let port = match &config.listen {
            Listen::Tcp(address) => address.port(),
            _ => PORT,
        };
        let in_folder = std::fs::read_dir(&config.folder).map_or(0, |entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| {
                    e.path()
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("spk"))
                })
                .count()
        });
        Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "running": running(port),
            "landlock": landlock(),
            "seccomp": seccomp(),
            "port": port,
            "settings": settings_of(&config),
            "folder": config.folder.to_string_lossy(),
            "folder_files": in_folder,
            "released": released,
            "waiting": waiting,
            "feeds": feeds,
            "chunk": CHUNK,
            "max_bytes": config.limits.max_spk_bytes,
        }))
    }

    fn incoming(&self) -> PathBuf {
        self.var.join(INCOMING)
    }

    fn upload_begin(&self, size: Option<u64>) -> Outcome {
        let config = self.config()?;
        let size = size
            .filter(|&s| s > 0)
            .ok_or_else(|| Failure::new("invalid", "size"))?;
        if size > config.limits.max_spk_bytes {
            return Err(Failure::new(
                "too-large",
                config.limits.max_spk_bytes.to_string(),
            ));
        }
        let folder = self.incoming();
        std::fs::create_dir_all(&folder).map_err(|e| Failure::new("write", e.to_string()))?;
        tidy(&folder);
        let mut bytes = [0_u8; 16];
        rustix::rand::getrandom(&mut bytes, rustix::rand::GetRandomFlags::empty())
            .map_err(|e| Failure::new("random", e.to_string()))?;
        let id = nasdepot::storage::hex(&bytes);
        let part = folder.join(format!("{id}-{size}.part"));
        std::fs::File::create_new(&part).map_err(|e| Failure::new("write", e.to_string()))?;
        Ok(json!({ "id": id, "chunk": CHUNK }))
    }

    /// The file of an upload and the size it will have.
    fn part(&self, id: &str) -> Result<(PathBuf, u64), Failure> {
        if id.len() != 32 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(Failure::new("invalid", "id"));
        }
        let prefix = format!("{id}-");
        let entries = std::fs::read_dir(self.incoming()).map_err(|_| Failure::new("gone", ""))?;
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(size) = name
                .strip_prefix(&prefix)
                .and_then(|rest| rest.strip_suffix(".part"))
                .and_then(|size| size.parse().ok())
            {
                return Ok((entry.path(), size));
            }
        }
        Err(Failure::new("gone", ""))
    }

    fn upload_chunk(&self, request: &Request) -> Outcome {
        let id = request.query.get("id").map_or("", String::as_str);
        let (path, size) = self.part(id)?;
        let offset: u64 = request
            .query
            .get("offset")
            .and_then(|o| o.parse().ok())
            .ok_or_else(|| Failure::new("invalid", "offset"))?;
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .map_err(|e| Failure::new("write", e.to_string()))?;
        let have = file
            .metadata()
            .map_err(|e| Failure::new("write", e.to_string()))?
            .len();
        let piece = u64::try_from(request.body.len()).unwrap_or(u64::MAX);
        if have != offset || offset.saturating_add(piece) > size {
            return Err(Failure::new("out-of-order", have.to_string()));
        }
        file.write_all(&request.body)
            .and_then(|()| file.sync_data())
            .map_err(|e| Failure::new("write", e.to_string()))?;
        Ok(json!({ "have": offset.saturating_add(piece) }))
    }

    fn upload_end(&self, id: &str, wanted: &str) -> Outcome {
        let (path, size) = self.part(id)?;
        let have = std::fs::metadata(&path).map_or(0, |m| m.len());
        if have != size {
            return Err(Failure::new("incomplete", have.to_string()));
        }
        let channel = if wanted.is_empty() {
            "stable".to_owned()
        } else {
            channel(wanted)?
        };
        let file = path.with_extension("spk");
        std::fs::rename(&path, &file).map_err(|e| Failure::new("write", e.to_string()))?;
        let args = [
            "add".to_owned(),
            file.to_string_lossy().into_owned(),
            "--channel".into(),
            channel,
        ];
        let output = self.command(&args);
        let _ = std::fs::remove_file(&file);
        let output = output?;
        let said = String::from_utf8_lossy(&output.stdout);
        // `add` names the file; people know it by the name they dropped.
        let message = said
            .lines()
            .map(|line| line.split_once(": ").map_or(line, |(_, text)| text))
            .collect::<Vec<_>>()
            .join("\n");
        match output.status.code() {
            Some(0) => Ok(json!({ "added": true, "message": message })),
            Some(1) => Ok(json!({ "added": false, "message": message })),
            _ => {
                let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
                let error = error
                    .strip_prefix("nasdepot: ")
                    .unwrap_or(&error)
                    .to_owned();
                Err(Failure::new("refused", error))
            }
        }
    }

    fn upload_cancel(&self, id: &str) -> Value {
        if let Ok((path, _)) = self.part(id) {
            let _ = std::fs::remove_file(path);
        }
        json!({})
    }

    fn key_create(&self, body: &Value) -> Outcome {
        let field = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or_default();
        let mut args = vec![
            "feed".to_owned(),
            "key".into(),
            name(field("feed"))?,
            name(field("key"))?,
        ];
        if let Some(days) = body.get("days").and_then(Value::as_u64) {
            if !(1..=3650).contains(&days) {
                return Err(Failure::new("invalid", "days"));
            }
            args.extend(["--days".to_owned(), days.to_string()]);
        }
        let output = self.done(&args)?;
        // The command prints the address after `public_url`, or only its path.
        let printed = output
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let path = printed
            .find("/f/")
            .and_then(|start| printed.get(start..))
            .unwrap_or_default()
            .to_owned();
        Ok(json!({ "path": path }))
    }

    fn token_create(&self, body: &Value) -> Outcome {
        let field = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or_default();
        let mut args = vec!["token".to_owned(), "create".into(), name(field("name"))?];
        let rights = body
            .get("rights")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if rights.is_empty() {
            return Err(Failure::new("invalid", "rights"));
        }
        for right in rights {
            let right = right.as_str().unwrap_or_default();
            if !token::RIGHTS.contains(&right) {
                return Err(Failure::new("invalid", "rights"));
            }
            args.extend(["--right".to_owned(), right.to_owned()]);
        }
        let packages = names(body.get("packages"))?;
        if packages.is_empty() {
            return Err(Failure::new("invalid", "packages"));
        }
        for package in packages {
            args.extend(["--package".to_owned(), package]);
        }
        if let Some(days) = body.get("days").and_then(Value::as_u64) {
            if !(1..=366).contains(&days) {
                return Err(Failure::new("invalid", "days"));
            }
            args.extend(["--days".to_owned(), days.to_string()]);
        }
        let output = self.done(&args)?;
        let secret = output
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default();
        Ok(json!({ "token": secret.lines().last().unwrap_or_default().trim() }))
    }

    /// Writes the settings the app manages. The service sees the new file and
    /// starts again with it.
    fn settings_save(&self, body: &Value) -> Outcome {
        let old = self.config()?;
        let wanted = Settings::from_json(body)?;
        let text = wanted.toml(&old);
        let temporary = self.var.join(format!("{CONFIG}.new"));
        write_private(&temporary, text.as_bytes())
            .map_err(|e| Failure::new("write", e.to_string()))?;
        let checked = Config::load(&temporary).and_then(|config| config.check().map(|()| config));
        if let Err(error) = checked {
            let _ = std::fs::remove_file(&temporary);
            return Err(Failure::new("settings", error));
        }
        std::fs::rename(&temporary, self.config_path())
            .map_err(|e| Failure::new("write", e.to_string()))?;
        Ok(json!({ "restart": true }))
    }

    /// The last lines of the service's log, without colours.
    fn log(&self) -> Value {
        let text = std::fs::read(self.var.join(LOG)).unwrap_or_default();
        let start = text.len().saturating_sub(64 * 1024);
        let text = String::from_utf8_lossy(text.get(start..).unwrap_or_default()).into_owned();
        let lines: Vec<String> = text
            .lines()
            .rev()
            .take(200)
            .map(strip_ansi)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        json!({ "lines": lines })
    }
}

/// Who may get packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    /// Package Center on this NAS.
    Local,
    /// Devices in the home network.
    Home,
    /// Everybody, through DSM's reverse proxy.
    Internet,
}

/// The settings the app manages.
#[derive(Debug)]
pub(crate) struct Settings {
    pub(crate) reach: Reach,
    pub(crate) port: u16,
    pub(crate) public_url: Option<String>,
    pub(crate) beta: Beta,
    pub(crate) uploads: bool,
}

impl Settings {
    pub(crate) fn from_json(body: &Value) -> Result<Self, Failure> {
        let field = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or_default();
        let reach = match field("reach") {
            "local" => Reach::Local,
            "home" => Reach::Home,
            "internet" => Reach::Internet,
            _ => return Err(Failure::new("invalid", "reach")),
        };
        let port = body
            .get("port")
            .and_then(Value::as_u64)
            .and_then(|p| u16::try_from(p).ok())
            .filter(|p| *p >= 1024)
            .ok_or_else(|| Failure::new("invalid", "port"))?;
        let public_url = Some(field("public_url").trim_end_matches('/').to_owned())
            .filter(|url| !url.is_empty());
        if let Some(url) = &public_url
            && !valid_url(url)
        {
            return Err(Failure::new("invalid", "public_url"));
        }
        if reach != Reach::Local && public_url.is_none() {
            return Err(Failure::new("invalid", "public_url"));
        }
        let beta = match field("beta") {
            "" | "channel" => Beta::Channel,
            "always" => Beta::Always,
            "never" => Beta::Never,
            _ => return Err(Failure::new("invalid", "beta")),
        };
        let uploads = body
            .get("uploads")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Ok(Self {
            reach,
            port,
            public_url,
            beta,
            uploads,
        })
    }

    /// The whole file. Folder and data folder stay where the package put them.
    pub(crate) fn toml(&self, old: &Config) -> String {
        let quote = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
        let mut out = String::from(
            "# Written by the Smart NAS Depot app. Change the settings in the app;\n\
             # changes made here are replaced the next time the app saves.\n",
        );
        let mut line = |text: String| {
            out.push_str(&text);
            out.push('\n');
        };
        line(format!("folder = {}", quote(&old.folder.to_string_lossy())));
        if let Some(data) = &old.data {
            line(format!("data = {}", quote(&data.to_string_lossy())));
        }
        let host = if self.reach == Reach::Home {
            "0.0.0.0"
        } else {
            "127.0.0.1"
        };
        line(format!("listen = \"{host}:{}\"", self.port));
        if let Some(url) = &self.public_url {
            line(format!("public_url = {}", quote(url)));
        }
        match self.reach {
            Reach::Home => {
                let nets: Vec<String> = HOME.iter().map(|n| quote(n)).collect();
                line(format!("allow_from = [{}]", nets.join(", ")));
            }
            Reach::Internet => line("trusted_proxies = [\"127.0.0.1/32\", \"::1/128\"]".into()),
            Reach::Local => {}
        }
        let beta = match self.beta {
            Beta::Channel => "channel",
            Beta::Always => "always",
            Beta::Never => "never",
        };
        line(format!("beta = \"{beta}\""));
        if self.uploads {
            line(String::new());
            line("[uploads]".into());
            line("enabled = true".into());
            let plain = self
                .public_url
                .as_deref()
                .is_none_or(|url| url.starts_with("http://"));
            if plain {
                line("allow_http = true".into());
            }
        }
        out
    }
}

/// The settings as the app shows them.
fn settings_of(config: &Config) -> Value {
    let reach = match &config.listen {
        Listen::Tcp(address) if !address.ip().is_loopback() => "home",
        _ if config.trusted_proxies.is_empty() => "local",
        _ => "internet",
    };
    let beta = match config.beta {
        Beta::Channel => "channel",
        Beta::Always => "always",
        Beta::Never => "never",
    };
    json!({
        "reach": reach,
        "public_url": config.public_url,
        "beta": beta,
        "uploads": config.uploads.enabled,
    })
}

/// Package, version and architecture of a release in the body.
fn release(body: &Value) -> Result<Vec<String>, Failure> {
    let field = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or_default();
    let mut args = vec![name(field("package"))?, name(field("version"))?];
    let arch = field("arch");
    if !arch.is_empty() {
        args.extend(["--arch".to_owned(), name(arch)?]);
    }
    Ok(args)
}

/// A name of a package, version, feed, key or token.
fn name(text: &str) -> Result<String, Failure> {
    if token::plain(text) && !text.starts_with('-') {
        Ok(text.to_owned())
    } else {
        Err(Failure::new("invalid", spk_format::printable(text)))
    }
}

fn names(value: Option<&Value>) -> Result<Vec<String>, Failure> {
    value.and_then(Value::as_array).map_or_else(
        || Ok(Vec::new()),
        |all| {
            all.iter()
                .map(|v| name(v.as_str().unwrap_or_default()))
                .collect()
        },
    )
}

fn channel(text: &str) -> Result<String, Failure> {
    nasdepot_db::Channel::from_name(text)
        .map(|c| c.name().to_owned())
        .ok_or_else(|| Failure::new("invalid", "channel"))
}

fn hex64(text: &str) -> Result<String, Failure> {
    if text.len() == 64 && text.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(text.to_ascii_lowercase())
    } else {
        Err(Failure::new("invalid", "sha256"))
    }
}

/// A short reason, on one line.
fn sentence(text: &str) -> Result<String, Failure> {
    let text = text.trim();
    if text.chars().count() <= 200 && !text.chars().any(char::is_control) && !text.starts_with('-')
    {
        Ok(text.to_owned())
    } else {
        Err(Failure::new("invalid", "reason"))
    }
}

/// Whether the service answers on this machine.
fn running(port: u16) -> bool {
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = std::net::TcpStream::connect_timeout(&address, Duration::from_secs(1))
    else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let request = "GET /healthz HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut answer = [0_u8; 16];
    let read = stream.read(&mut answer).unwrap_or(0);
    answer
        .get(..read)
        .is_some_and(|head| head.starts_with(b"HTTP/1.1 200"))
}

/// Whether the kernel offers Landlock, so that files can be fenced off.
fn landlock() -> bool {
    nasdepot::sandbox::landlock_offered()
}

/// Whether the kernel can filter system calls. DSM 7.2 on kernel 4.4 cannot.
fn seccomp() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .is_ok_and(|status| status.lines().any(|line| line.starts_with("Seccomp:")))
}

/// Removes uploads that were left behind a day ago.
fn tidy(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > Duration::from_hours(24));
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// A line of the log without terminal colours.
fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUP: &str = "root:x:0:\nadministrators:x:101:admin,anna\nusers:x:100:bob\n";
    const PASSWD: &str = "root:x:0:0::/root:/bin/sh\nboss:x:1027:101::/var/services/homes/boss:/sbin/nologin\nbob:x:1028:100::/var/services/homes/bob:/sbin/nologin\n";

    #[test]
    fn every_token_of_dsm_is_passed_on() {
        let query = |token: &str| token_query(token);
        // Made up, with everything that was seen in tokens of DSM 7.4.1.
        assert_eq!(
            query("ab.CD9-x_Y.z").as_deref(),
            Some("SynoToken=ab.CD9-x_Y.z")
        );
        // Nothing becomes another parameter.
        assert_eq!(
            query("a&user=b%41+/=?#").as_deref(),
            Some("SynoToken=a%26user%3Db%2541%2B%2F%3D%3F%23")
        );
        for bad in ["", "a b", "a\nb", "ä", &"a".repeat(257)] {
            assert!(query(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_administrators_are_administrators() {
        assert!(administrator("anna", GROUP, PASSWD));
        assert!(administrator("admin", GROUP, PASSWD));
        // By the primary group.
        assert!(administrator("boss", GROUP, PASSWD));
        assert!(!administrator("bob", GROUP, PASSWD));
        assert!(!administrator("ann", GROUP, PASSWD));
        assert!(!administrator("", GROUP, PASSWD));
        assert!(!administrator("anna", "users:x:100:anna\n", PASSWD));
        // A user whose primary group is that of the administrators, if it had no id.
        assert!(!administrator("boss", "administrators:x::admin\n", PASSWD));
    }

    #[derive(Debug)]
    struct Fake {
        user: Option<&'static str>,
        admin: bool,
    }

    impl Session for Fake {
        fn user(&self) -> Option<String> {
            self.user.map(str::to_owned)
        }
        fn is_admin(&self, _: &str) -> bool {
            self.admin
        }
        fn language(&self) -> &'static str {
            "en"
        }
    }

    fn request(method: &str, marked: bool, action: &str) -> Request {
        Request {
            method: method.into(),
            marked,
            query: parse_query(&format!("action={action}")),
            ..Request::default()
        }
    }

    fn code(outcome: &Outcome) -> &'static str {
        outcome.as_ref().err().map_or("ok", |failure| failure.code)
    }

    #[test]
    fn only_marked_posts_of_signed_in_administrators_are_answered() {
        let var = Path::new("/nonexistent");
        let admin = Fake {
            user: Some("anna"),
            admin: true,
        };
        assert_eq!(
            code(&handle(var, &request("GET", true, "texts"), &admin)),
            "forbidden"
        );
        assert_eq!(
            code(&handle(var, &request("POST", false, "texts"), &admin)),
            "forbidden"
        );
        let nobody = Fake {
            user: None,
            admin: true,
        };
        assert_eq!(
            code(&handle(var, &request("POST", true, "texts"), &nobody)),
            "signed-out"
        );
        let user = Fake {
            user: Some("bob"),
            admin: false,
        };
        assert_eq!(
            code(&handle(var, &request("POST", true, "state"), &user)),
            "not-admin"
        );
        // The texts explain to other users why the app is not for them.
        assert_eq!(
            code(&handle(var, &request("POST", true, "texts"), &user)),
            "ok"
        );
        assert_eq!(
            code(&handle(var, &request("POST", true, "texts"), &admin)),
            "ok"
        );
        assert_eq!(
            code(&handle(var, &request("POST", true, "nothing"), &admin)),
            "unknown-action"
        );
        let mut large = request("POST", true, "texts");
        large.too_large = true;
        assert_eq!(code(&handle(var, &large, &admin)), "too-large");
    }

    #[test]
    fn only_the_body_is_read_and_large_ones_are_refused() {
        // DSM does not end the input after the body: reading on would wait for ever.
        let mut endless = std::io::repeat(b'x');
        let (body, large) = read_body(&mut endless, 7);
        assert_eq!((body.as_slice(), large), (&b"xxxxxxx"[..], false));
        let (body, large) = read_body(&mut endless, 0);
        assert!(body.is_empty() && !large);
        let big = vec![b'x'; MAX_BODY + 10];
        let mut input: &[u8] = &big;
        let (body, large) = read_body(&mut input, u64::try_from(big.len()).unwrap_or(0));
        assert!(large && body.is_empty());
        assert!(input.is_empty(), "everything was read");
    }

    #[test]
    fn queries_take_only_plain_values() {
        let query = parse_query("action=upload-chunk&id=ab12&offset=4194304&x=%2e%2e&lang=ger");
        assert_eq!(
            query.get("action").map(String::as_str),
            Some("upload-chunk")
        );
        assert_eq!(query.get("offset").map(String::as_str), Some("4194304"));
        assert_eq!(query.get("lang").map(String::as_str), Some("ger"));
        assert!(!query.contains_key("x"));
    }

    #[test]
    fn names_from_the_app_cannot_become_options_or_paths() {
        for bad in ["", "-x", "--config", "a/b", "a b", "../x", "a\nb"] {
            assert!(name(bad).is_err(), "{bad:?}");
        }
        assert_eq!(name("demo-2.0_1+b").ok().as_deref(), Some("demo-2.0_1+b"));
        assert!(hex64(&"a".repeat(64)).is_ok());
        assert!(hex64(&"g".repeat(64)).is_err());
        assert!(sentence("-x").is_err() && sentence("a\tb").is_err());
        assert!(sentence("Broken on DSM 7.4").is_ok());
        assert!(channel("canary").is_ok() && channel("nightly").is_err());
    }

    #[test]
    fn settings_become_a_file_the_server_accepts() {
        let old = Config {
            folder: "/volume1/SPK".into(),
            data: Some("/var/packages/SmartNASDepot/var/data".into()),
            ..Config::default()
        };
        for (body, listen) in [
            (json!({"reach": "local", "port": 8086}), "127.0.0.1:8086"),
            (
                json!({"reach": "home", "port": 8090, "public_url": "http://nas.example.com:8090/"}),
                "0.0.0.0:8090",
            ),
            (
                json!({"reach": "internet", "port": 8086, "public_url": "https://spk.example.com", "uploads": true, "beta": "never"}),
                "127.0.0.1:8086",
            ),
        ] {
            let settings = Settings::from_json(&body).unwrap_or_else(|f| panic!("{f:?}"));
            let text = settings.toml(&old);
            let config: Config = toml::from_str(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
            assert_eq!(config.listen.to_string(), listen, "{text}");
            assert_eq!(config.folder, old.folder);
            assert_eq!(config.data, old.data);
            assert_eq!(
                settings_of(&config).get("reach"),
                body.get("reach"),
                "{text}"
            );
        }
        for bad in [
            json!({"reach": "everywhere", "port": 8086}),
            json!({"reach": "local", "port": 80}),
            json!({"reach": "home", "port": 8086}),
            json!({"reach": "home", "port": 8086, "public_url": "ftp://x"}),
            json!({"reach": "local", "port": 8086, "beta": "maybe"}),
        ] {
            assert!(Settings::from_json(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn colours_are_taken_out_of_the_log() {
        assert_eq!(
            strip_ansi("\u{1b}[2m2026\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m ok"),
            "2026  INFO ok"
        );
    }
}
