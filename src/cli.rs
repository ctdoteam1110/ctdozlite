use rusqlite::{params, Connection, OpenFlags};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const SUPPORTED_SCHEMA_VERSION: i64 = 9;
pub const DEFAULT_LIMIT: usize = 50;
pub const MAX_LIMIT: usize = 1_000;
pub const DEFAULT_EXPORT_LIMIT: usize = 1_000;
pub const MAX_EXPORT_LIMIT: usize = 100_000;
pub const MAX_SEND_TEXT_CHARS: usize = 10_000;

const COMMANDS: &[&str] = &[
    "status",
    "threads",
    "messages",
    "search",
    "export",
    "doctor",
    "sync-status",
    "completions",
    "send",
    "help",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitCode {
    Success,
    Usage,
    NotFound,
    Database,
    Denied,
    Duplicate,
    Io,
}

impl ExitCode {
    pub fn code(self) -> i32 {
        match self {
            Self::Success => 0,
            Self::Usage => 2,
            Self::NotFound => 3,
            Self::Database => 4,
            Self::Denied => 5,
            Self::Duplicate => 6,
            Self::Io => 7,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Usage => "usage",
            Self::NotFound => "not_found",
            Self::Database => "database",
            Self::Denied => "denied",
            Self::Duplicate => "duplicate",
            Self::Io => "io",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    Usage(String),
    NotFound(String),
    Database(String),
    Denied(String),
    Duplicate(String),
    Io(String),
}

impl CliError {
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Self::Usage(_) => ExitCode::Usage,
            Self::NotFound(_) => ExitCode::NotFound,
            Self::Database(_) => ExitCode::Database,
            Self::Denied(_) => ExitCode::Denied,
            Self::Duplicate(_) => ExitCode::Duplicate,
            Self::Io(_) => ExitCode::Io,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Usage(message)
            | Self::NotFound(message)
            | Self::Database(message)
            | Self::Denied(message)
            | Self::Duplicate(message)
            | Self::Io(message) => message,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message())
    }
}

impl std::error::Error for CliError {}

impl From<rusqlite::Error> for CliError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(format!("Lỗi cơ sở dữ liệu: {error}"))
    }
}

impl From<std::io::Error> for CliError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(format!("Lỗi đọc/ghi tệp: {error}"))
    }
}

impl From<serde_json::Error> for CliError {
    fn from(error: serde_json::Error) -> Self {
        Self::Io(format!("Lỗi JSON: {error}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GlobalOptions {
    pub db_path: Option<PathBuf>,
    pub json: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Markdown,
    Json,
    Text,
}

impl ExportFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Json => "json",
            Self::Text => "txt",
        }
    }

    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value.to_ascii_lowercase().as_str() {
            "md" | "markdown" => Ok(Self::Markdown),
            "json" => Ok(Self::Json),
            "txt" | "text" => Ok(Self::Text),
            _ => Err(CliError::Usage(format!(
                "Định dạng xuất không hợp lệ: {value} (chọn md, json hoặc txt)"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Zsh,
    Bash,
    Fish,
}

impl Shell {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Zsh => "zsh",
            Self::Bash => "bash",
            Self::Fish => "fish",
        }
    }

    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value.to_ascii_lowercase().as_str() {
            "zsh" => Ok(Self::Zsh),
            "bash" => Ok(Self::Bash),
            "fish" => Ok(Self::Fish),
            _ => Err(CliError::Usage(format!(
                "Shell không hợp lệ: {value} (chọn zsh, bash hoặc fish)"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendArgs {
    pub thread_id: String,
    pub text: String,
    pub confirm: bool,
    pub idempotency_key: Option<String>,
    pub ledger_path: Option<PathBuf>,
    pub allowlist_path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Status,
    Threads {
        limit: usize,
        since_ms: Option<i64>,
    },
    Messages {
        thread_id: String,
        limit: usize,
        since_ms: Option<i64>,
    },
    Search {
        query: String,
        thread_id: Option<String>,
        limit: usize,
        since_ms: Option<i64>,
    },
    Export {
        thread_id: Option<String>,
        format: ExportFormat,
        limit: usize,
        since_ms: Option<i64>,
    },
    Doctor,
    SyncStatus {
        thread_id: Option<String>,
        limit: usize,
    },
    Completions {
        shell: Shell,
    },
    Send(SendArgs),
    Help {
        topic: Option<String>,
    },
}

impl Command {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Threads { .. } => "threads",
            Self::Messages { .. } => "messages",
            Self::Search { .. } => "search",
            Self::Export { .. } => "export",
            Self::Doctor => "doctor",
            Self::SyncStatus { .. } => "sync-status",
            Self::Completions { .. } => "completions",
            Self::Send(_) => "send",
            Self::Help { .. } => "help",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedArgs {
    pub global: GlobalOptions,
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliContext {
    pub db_path: PathBuf,
    pub ledger_path: Option<PathBuf>,
    pub allowlist_path: Option<PathBuf>,
}

impl CliContext {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
            ledger_path: None,
            allowlist_path: None,
        }
    }

    pub fn with_ledger_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.ledger_path = Some(path.into());
        self
    }

    pub fn with_allowlist_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.allowlist_path = Some(path.into());
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendAction {
    DryRun,
    ReadyToSend,
    AlreadyRecorded,
}

impl SendAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DryRun => "dry_run",
            Self::ReadyToSend => "ready_to_send",
            Self::AlreadyRecorded => "already_recorded",
        }
    }
}

/// A validated send request. This module never sends the message itself;
/// the coordinator performs the API call only for `ReadyToSend`, then calls
/// `mark_send_result` with the same ledger path and idempotency key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendPlan {
    pub thread_id: String,
    pub text: String,
    pub action: SendAction,
    pub dry_run: bool,
    pub confirmed: bool,
    pub idempotency_key: Option<String>,
    pub ledger_path: Option<PathBuf>,
    pub allowlisted: Option<bool>,
    pub duplicate: bool,
    pub recorded: bool,
}

impl SendPlan {
    pub fn to_json(&self) -> Value {
        json!({
            "action": self.action.as_str(),
            "allowlisted": self.allowlisted,
            "confirmed": self.confirmed,
            "dry_run": self.dry_run,
            "duplicate": self.duplicate,
            "idempotency_key": self.idempotency_key,
            "ledger_path": self.ledger_path.as_ref().map(|path| path.display().to_string()),
            "recorded": self.recorded,
            "sent_by_cli": false,
            "text": self.text,
            "thread_id": self.thread_id,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOutcome {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: ExitCode,
    pub send_plan: Option<SendPlan>,
}

impl CliOutcome {
    fn ok(stdout: String) -> Self {
        Self {
            stdout,
            stderr: String::new(),
            exit_code: ExitCode::Success,
            send_plan: None,
        }
    }
}

pub fn is_cli_invocation(args: &[String]) -> bool {
    let mut index = 0;
    if args.get(index).map(String::as_str) == Some("cli") {
        index += 1;
    }
    while let Some(arg) = args.get(index) {
        match arg.as_str() {
            "--json" => index += 1,
            "--db" => index += 2,
            value if value.starts_with("--db=") => index += 1,
            value => return COMMANDS.contains(&value) || value == "--help" || value == "-h",
        }
    }
    false
}

#[derive(Default)]
struct RawFlags {
    seen: Vec<String>,
    json: bool,
    db_path: Option<PathBuf>,
    limit: Option<usize>,
    since_ms: Option<i64>,
    thread_id: Option<String>,
    format: Option<String>,
    shell: Option<String>,
    confirm: bool,
    dry_run: bool,
    idempotency_key: Option<String>,
    ledger_path: Option<PathBuf>,
    allowlist_path: Option<PathBuf>,
    text: Option<String>,
    positionals: Vec<String>,
}

fn take_value(
    tokens: &[String],
    index: &mut usize,
    inline: Option<String>,
    flag: &str,
) -> Result<String, CliError> {
    if let Some(value) = inline {
        if value.is_empty() {
            return Err(CliError::Usage(format!("Thiếu giá trị cho {flag}")));
        }
        return Ok(value);
    }
    *index += 1;
    match tokens.get(*index) {
        Some(value) if !value.is_empty() => Ok(value.clone()),
        _ => Err(CliError::Usage(format!("Thiếu giá trị cho {flag}"))),
    }
}

fn parse_limit(value: &str) -> Result<usize, CliError> {
    let limit = value
        .parse::<usize>()
        .map_err(|_| CliError::Usage(format!("--limit không hợp lệ: {value}")))?;
    if limit == 0 {
        return Err(CliError::Usage("--limit phải lớn hơn 0".to_string()));
    }
    Ok(limit)
}

fn checked_limit(limit: Option<usize>, default: usize, max: usize) -> Result<usize, CliError> {
    let limit = limit.unwrap_or(default);
    if limit > max {
        return Err(CliError::Usage(format!(
            "--limit tối đa là {max} cho lệnh này"
        )));
    }
    Ok(limit)
}

fn parse_raw_flags(tokens: &[String]) -> Result<RawFlags, CliError> {
    let mut flags = RawFlags::default();
    let mut index = 0;
    let mut positional_only = false;
    while index < tokens.len() {
        let token = tokens[index].clone();
        if positional_only {
            flags.positionals.push(token);
            index += 1;
            continue;
        }
        if token == "--" {
            positional_only = true;
            index += 1;
            continue;
        }
        if !token.starts_with("--") {
            flags.positionals.push(token);
            index += 1;
            continue;
        }
        let (name, inline) = match token.split_once('=') {
            Some((name, value)) => (name.to_string(), Some(value.to_string())),
            None => (token.clone(), None),
        };
        flags.seen.push(name.clone());
        match name.as_str() {
            "--json" => {
                if inline.is_some() {
                    return Err(CliError::Usage("--json không nhận giá trị".to_string()));
                }
                flags.json = true;
            }
            "--confirm" => {
                if inline.is_some() {
                    return Err(CliError::Usage("--confirm không nhận giá trị".to_string()));
                }
                flags.confirm = true;
            }
            "--dry-run" => {
                if inline.is_some() {
                    return Err(CliError::Usage("--dry-run không nhận giá trị".to_string()));
                }
                flags.dry_run = true;
            }
            "--db" => {
                flags.db_path = Some(PathBuf::from(take_value(
                    tokens, &mut index, inline, "--db",
                )?));
            }
            "--limit" => {
                let value = take_value(tokens, &mut index, inline, "--limit")?;
                flags.limit = Some(parse_limit(&value)?);
            }
            "--since" => {
                let value = take_value(tokens, &mut index, inline, "--since")?;
                flags.since_ms = Some(parse_since_ms(&value)?);
            }
            "--thread" => {
                flags.thread_id = Some(take_value(tokens, &mut index, inline, "--thread")?);
            }
            "--format" => {
                flags.format = Some(take_value(tokens, &mut index, inline, "--format")?);
            }
            "--shell" => {
                flags.shell = Some(take_value(tokens, &mut index, inline, "--shell")?);
            }
            "--idempotency-key" => {
                flags.idempotency_key =
                    Some(take_value(tokens, &mut index, inline, "--idempotency-key")?);
            }
            "--ledger" => {
                flags.ledger_path = Some(PathBuf::from(take_value(
                    tokens, &mut index, inline, "--ledger",
                )?));
            }
            "--allowlist" => {
                flags.allowlist_path = Some(PathBuf::from(take_value(
                    tokens,
                    &mut index,
                    inline,
                    "--allowlist",
                )?));
            }
            "--text" => {
                flags.text = Some(take_value(tokens, &mut index, inline, "--text")?);
            }
            _ => {
                return Err(CliError::Usage(format!(
                    "Tùy chọn không được hỗ trợ: {name}. Chạy lệnh help để xem cách dùng."
                )));
            }
        }
        index += 1;
    }
    Ok(flags)
}

fn ensure_allowed_flags(flags: &RawFlags, command: &str, allowed: &[&str]) -> Result<(), CliError> {
    for flag in &flags.seen {
        if !allowed.contains(&flag.as_str()) {
            return Err(CliError::Usage(format!(
                "Tùy chọn {flag} không dùng được với lệnh {command}"
            )));
        }
    }
    Ok(())
}

fn single_positional(flags: &RawFlags, label: &str) -> Result<Option<String>, CliError> {
    match flags.positionals.len() {
        0 => Ok(None),
        1 => Ok(Some(flags.positionals[0].clone())),
        _ => Err(CliError::Usage(format!("Chỉ nhận một {label}"))),
    }
}

fn no_positionals(flags: &RawFlags, command: &str) -> Result<(), CliError> {
    if flags.positionals.is_empty() {
        Ok(())
    } else {
        Err(CliError::Usage(format!(
            "Lệnh {command} không nhận đối số vị trí: {}",
            flags.positionals.join(" ")
        )))
    }
}

fn resolve_thread(flags: &RawFlags, positional_label: &str) -> Result<Option<String>, CliError> {
    let positional = single_positional(flags, positional_label)?;
    match (&flags.thread_id, &positional) {
        (Some(flag), Some(value)) if flag != value => Err(CliError::Usage(
            "Mã hội thoại ở --thread và đối số vị trí không khớp".to_string(),
        )),
        (Some(flag), _) => Ok(Some(flag.clone())),
        (None, Some(value)) => Ok(Some(value.clone())),
        (None, None) => Ok(None),
    }
}

pub fn parse_args<I, S>(args: I) -> Result<ParsedArgs, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut tokens: Vec<String> = args
        .into_iter()
        .map(|arg| arg.as_ref().to_string())
        .collect();
    if tokens.first().map(String::as_str) == Some("cli") {
        tokens.remove(0);
    }
    if tokens.is_empty() {
        return Err(CliError::Usage(
            "Thiếu lệnh CLI. Chạy lệnh help để xem cách dùng.".to_string(),
        ));
    }
    let mut command_index = 0;
    while command_index < tokens.len() {
        match tokens[command_index].as_str() {
            "--json" => command_index += 1,
            "--db" => command_index += 2,
            value if value.starts_with("--db=") => command_index += 1,
            _ => break,
        }
    }
    if command_index >= tokens.len() {
        return Err(CliError::Usage(
            "Thiếu lệnh CLI. Chạy lệnh help để xem cách dùng.".to_string(),
        ));
    }
    let command_name = tokens[command_index].clone();
    if command_name == "--help" || command_name == "-h" {
        return Ok(ParsedArgs {
            global: GlobalOptions::default(),
            command: Command::Help { topic: None },
        });
    }
    if !COMMANDS.contains(&command_name.as_str()) {
        return Err(CliError::Usage(format!(
            "Lệnh không được hỗ trợ: {command_name}. Chạy lệnh help để xem cách dùng."
        )));
    }
    let mut rest: Vec<String> = tokens[..command_index].to_vec();
    rest.extend_from_slice(&tokens[command_index + 1..]);
    let mut help_requested = false;
    for token in &rest {
        if token == "--" {
            break;
        }
        if token == "--help" || token == "-h" {
            help_requested = true;
            break;
        }
    }
    if help_requested {
        return Ok(ParsedArgs {
            global: GlobalOptions::default(),
            command: Command::Help {
                topic: Some(command_name),
            },
        });
    }
    let flags = parse_raw_flags(&rest)?;
    let global = GlobalOptions {
        db_path: flags.db_path.clone(),
        json: flags.json,
    };
    let command = match command_name.as_str() {
        "help" => {
            ensure_allowed_flags(&flags, "help", &["--json", "--db"])?;
            let topic = single_positional(&flags, "chủ đề trợ giúp")?;
            if let Some(topic) = &topic {
                if !COMMANDS.contains(&topic.as_str()) {
                    return Err(CliError::Usage(format!(
                        "Chủ đề trợ giúp không hợp lệ: {topic}"
                    )));
                }
            }
            Command::Help { topic }
        }
        "status" => {
            ensure_allowed_flags(&flags, "status", &["--json", "--db"])?;
            no_positionals(&flags, "status")?;
            Command::Status
        }
        "doctor" => {
            ensure_allowed_flags(&flags, "doctor", &["--json", "--db"])?;
            no_positionals(&flags, "doctor")?;
            Command::Doctor
        }
        "threads" => {
            ensure_allowed_flags(&flags, "threads", &["--json", "--db", "--limit", "--since"])?;
            no_positionals(&flags, "threads")?;
            Command::Threads {
                limit: checked_limit(flags.limit, DEFAULT_LIMIT, MAX_LIMIT)?,
                since_ms: flags.since_ms,
            }
        }
        "messages" => {
            ensure_allowed_flags(
                &flags,
                "messages",
                &["--json", "--db", "--limit", "--since", "--thread"],
            )?;
            let thread_id = resolve_thread(&flags, "mã hội thoại")?.ok_or_else(|| {
                CliError::Usage("Lệnh messages cần --thread <mã hội thoại>".to_string())
            })?;
            Command::Messages {
                thread_id,
                limit: checked_limit(flags.limit, DEFAULT_LIMIT, MAX_LIMIT)?,
                since_ms: flags.since_ms,
            }
        }
        "search" => {
            ensure_allowed_flags(
                &flags,
                "search",
                &["--json", "--db", "--limit", "--since", "--thread"],
            )?;
            let query = flags.positionals.join(" ");
            if query.trim().is_empty() {
                return Err(CliError::Usage(
                    "Lệnh search cần từ khóa tìm kiếm".to_string(),
                ));
            }
            Command::Search {
                query,
                thread_id: flags.thread_id.clone(),
                limit: checked_limit(flags.limit, DEFAULT_LIMIT, MAX_LIMIT)?,
                since_ms: flags.since_ms,
            }
        }
        "export" => {
            ensure_allowed_flags(
                &flags,
                "export",
                &[
                    "--json", "--db", "--limit", "--since", "--thread", "--format",
                ],
            )?;
            let thread_id = resolve_thread(&flags, "mã hội thoại")?;
            let format = match &flags.format {
                Some(value) => {
                    let format = ExportFormat::parse(value)?;
                    if flags.json && format != ExportFormat::Json {
                        return Err(CliError::Usage(
                            "--json chỉ đi cùng --format json khi xuất dữ liệu".to_string(),
                        ));
                    }
                    format
                }
                None if flags.json => ExportFormat::Json,
                None => ExportFormat::Markdown,
            };
            Command::Export {
                thread_id,
                format,
                limit: checked_limit(flags.limit, DEFAULT_EXPORT_LIMIT, MAX_EXPORT_LIMIT)?,
                since_ms: flags.since_ms,
            }
        }
        "sync-status" => {
            ensure_allowed_flags(
                &flags,
                "sync-status",
                &["--json", "--db", "--limit", "--thread"],
            )?;
            let thread_id = resolve_thread(&flags, "mã hội thoại")?;
            Command::SyncStatus {
                thread_id,
                limit: checked_limit(flags.limit, DEFAULT_LIMIT, MAX_LIMIT)?,
            }
        }
        "completions" => {
            ensure_allowed_flags(&flags, "completions", &["--json", "--db", "--shell"])?;
            let positional = single_positional(&flags, "shell")?;
            let shell_value = match (&flags.shell, &positional) {
                (Some(flag), Some(value)) if flag != value => {
                    return Err(CliError::Usage(
                        "Shell ở --shell và đối số vị trí không khớp".to_string(),
                    ));
                }
                (Some(flag), _) => flag.clone(),
                (None, Some(value)) => value.clone(),
                (None, None) => {
                    return Err(CliError::Usage(
                        "Lệnh completions cần zsh, bash hoặc fish".to_string(),
                    ));
                }
            };
            Command::Completions {
                shell: Shell::parse(&shell_value)?,
            }
        }
        "send" => {
            ensure_allowed_flags(
                &flags,
                "send",
                &[
                    "--json",
                    "--db",
                    "--thread",
                    "--confirm",
                    "--dry-run",
                    "--idempotency-key",
                    "--ledger",
                    "--allowlist",
                    "--text",
                ],
            )?;
            if flags.confirm && flags.dry_run {
                return Err(CliError::Usage(
                    "Không dùng đồng thời --confirm và --dry-run".to_string(),
                ));
            }
            let thread_id = flags.thread_id.clone().ok_or_else(|| {
                CliError::Usage("Lệnh send cần --thread <mã hội thoại>".to_string())
            })?;
            let text = match &flags.text {
                Some(text) => {
                    if !flags.positionals.is_empty() {
                        return Err(CliError::Usage(
                            "Chỉ truyền nội dung bằng --text hoặc đối số vị trí".to_string(),
                        ));
                    }
                    text.clone()
                }
                None => flags.positionals.join(" "),
            };
            let send = SendArgs {
                thread_id,
                text,
                confirm: flags.confirm,
                idempotency_key: flags.idempotency_key.clone(),
                ledger_path: flags.ledger_path.clone(),
                allowlist_path: flags.allowlist_path.clone(),
            };
            validate_send_args(&send)?;
            Command::Send(send)
        }
        _ => {
            return Err(CliError::Usage(format!(
                "Lệnh không được hỗ trợ: {command_name}"
            )));
        }
    };
    Ok(ParsedArgs { global, command })
}

fn validate_send_args(args: &SendArgs) -> Result<(), CliError> {
    if args.thread_id.trim().is_empty()
        || args
            .thread_id
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err(CliError::Usage("Mã hội thoại không hợp lệ".to_string()));
    }
    if args.text.trim().is_empty() {
        return Err(CliError::Usage("Nội dung tin nhắn đang trống".to_string()));
    }
    if args.text.chars().count() > MAX_SEND_TEXT_CHARS {
        return Err(CliError::Usage(format!(
            "Nội dung tin nhắn vượt quá {MAX_SEND_TEXT_CHARS} ký tự"
        )));
    }
    if let Some(key) = &args.idempotency_key {
        validate_idempotency_key(key)?;
    }
    Ok(())
}

fn validate_idempotency_key(key: &str) -> Result<(), CliError> {
    let valid = (8..=128).contains(&key.len())
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b':' | b'-'));
    if valid {
        Ok(())
    } else {
        Err(CliError::Usage(
            "--idempotency-key cần 8 đến 128 ký tự chữ, số, dấu chấm, gạch dưới, hai chấm hoặc gạch ngang"
                .to_string(),
        ))
    }
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let adjusted_year = if month <= 2 { year - 1 } else { year };
    let era = if adjusted_year >= 0 {
        adjusted_year
    } else {
        adjusted_year - 399
    } / 400;
    let year_of_era = adjusted_year - era * 400;
    let month_prime = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    (if month <= 2 { year + 1 } else { year }, month, day)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Parse `--since` as epoch seconds, epoch milliseconds, `YYYY-MM-DD`, or
/// `YYYY-MM-DDTHH:MM:SSZ`. Integers below 100000000000 are read as seconds
/// because stored message timestamps are epoch milliseconds.
pub fn parse_since_ms(value: &str) -> Result<i64, CliError> {
    let value = value.trim();
    if let Ok(number) = value.parse::<i64>() {
        if number < 0 {
            return Err(CliError::Usage("--since không được âm".to_string()));
        }
        if number < 100_000_000_000 {
            return number
                .checked_mul(1_000)
                .ok_or_else(|| CliError::Usage("--since vượt quá giới hạn".to_string()));
        }
        return Ok(number);
    }
    let normalized = value.replace('T', " ");
    let mut parts = normalized.split_whitespace();
    let date_part = parts.next().unwrap_or_default();
    let time_part = parts.next();
    if parts.next().is_some() {
        return Err(CliError::Usage(format!("--since không hợp lệ: {value}")));
    }
    let date_fields: Vec<&str> = date_part.split('-').collect();
    if date_fields.len() != 3 {
        return Err(CliError::Usage(format!(
            "--since cần epoch, YYYY-MM-DD hoặc YYYY-MM-DDTHH:MM:SSZ: {value}"
        )));
    }
    let year = date_fields[0]
        .parse::<i64>()
        .map_err(|_| CliError::Usage(format!("--since không hợp lệ: {value}")))?;
    let month = date_fields[1]
        .parse::<i64>()
        .map_err(|_| CliError::Usage(format!("--since không hợp lệ: {value}")))?;
    let day = date_fields[2]
        .parse::<i64>()
        .map_err(|_| CliError::Usage(format!("--since không hợp lệ: {value}")))?;
    if !(1970..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year, month)
    {
        return Err(CliError::Usage(format!("--since không hợp lệ: {value}")));
    }
    let mut seconds_of_day = 0_i64;
    if let Some(time) = time_part {
        let time = time.strip_suffix('Z').unwrap_or(time);
        if time.contains('+') || time.contains('-') {
            return Err(CliError::Usage(
                "--since chỉ nhận giờ UTC kết thúc bằng Z".to_string(),
            ));
        }
        let fields: Vec<&str> = time.split(':').collect();
        if fields.len() != 2 && fields.len() != 3 {
            return Err(CliError::Usage(format!("--since không hợp lệ: {value}")));
        }
        let hour = fields[0]
            .parse::<i64>()
            .map_err(|_| CliError::Usage(format!("--since không hợp lệ: {value}")))?;
        let minute = fields[1]
            .parse::<i64>()
            .map_err(|_| CliError::Usage(format!("--since không hợp lệ: {value}")))?;
        let second = if fields.len() == 3 {
            fields[2]
                .parse::<i64>()
                .map_err(|_| CliError::Usage(format!("--since không hợp lệ: {value}")))?
        } else {
            0
        };
        if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) || !(0..=59).contains(&second) {
            return Err(CliError::Usage(format!("--since không hợp lệ: {value}")));
        }
        seconds_of_day = hour * 3_600 + minute * 60 + second;
    }
    let days = days_from_civil(year, month, day);
    days.checked_mul(86_400)
        .and_then(|base| base.checked_add(seconds_of_day))
        .and_then(|seconds| seconds.checked_mul(1_000))
        .ok_or_else(|| CliError::Usage("--since vượt quá giới hạn".to_string()))
}

pub fn format_ts_ms(ts_ms: i64) -> String {
    if ts_ms <= 0 {
        return "-".to_string();
    }
    let total_seconds = ts_ms / 1_000;
    let days = total_seconds.div_euclid(86_400);
    let seconds_of_day = total_seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        seconds_of_day / 3_600,
        (seconds_of_day % 3_600) / 60,
        seconds_of_day % 60
    )
}

fn ts_iso(ts_ms: i64) -> Value {
    if ts_ms > 0 {
        json!(format_ts_ms(ts_ms).replace(" UTC", "Z").replace(' ', "T"))
    } else {
        Value::Null
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadSummary {
    pub thread_id: String,
    pub name: String,
    pub is_group: bool,
    pub last_ts_ms: i64,
    pub last_activity_ms: i64,
    pub message_count: i64,
    pub last_read_msg_id: String,
    pub contact_name: bool,
}

impl ThreadSummary {
    pub fn to_json(&self) -> Value {
        json!({
            "contact_name": self.contact_name,
            "is_group": self.is_group,
            "last_activity_iso": ts_iso(self.last_activity_ms),
            "last_activity_ms": self.last_activity_ms,
            "last_read_msg_id": self.last_read_msg_id,
            "last_ts_ms": self.last_ts_ms,
            "message_count": self.message_count,
            "name": self.name,
            "thread_id": self.thread_id,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRecord {
    pub msg_id: String,
    pub thread_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub text: String,
    pub msg_type: String,
    pub ts_ms: i64,
    pub is_outgoing: bool,
    pub cli_msg_id: String,
}

impl MessageRecord {
    pub fn sender_display(&self) -> &str {
        if !self.sender_name.trim().is_empty() {
            &self.sender_name
        } else if self.is_outgoing {
            "Tôi"
        } else if !self.sender_id.trim().is_empty() {
            &self.sender_id
        } else {
            "Không rõ"
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "cli_msg_id": self.cli_msg_id,
            "is_outgoing": self.is_outgoing,
            "msg_id": self.msg_id,
            "msg_type": self.msg_type,
            "sender_id": self.sender_id,
            "sender_name": self.sender_name,
            "text": self.text,
            "thread_id": self.thread_id,
            "ts_iso": ts_iso(self.ts_ms),
            "ts_ms": self.ts_ms,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusReport {
    pub db_path: PathBuf,
    pub schema_version: i64,
    pub supported_schema_version: i64,
    pub thread_count: i64,
    pub group_count: i64,
    pub message_count: i64,
    pub outgoing_count: i64,
    pub incoming_count: i64,
    pub first_ts_ms: i64,
    pub last_ts_ms: i64,
    pub fts_available: bool,
    pub backfill_available: bool,
}

impl StatusReport {
    pub fn to_json(&self) -> Value {
        json!({
            "backfill_available": self.backfill_available,
            "db_path": self.db_path.display().to_string(),
            "first_ts_iso": ts_iso(self.first_ts_ms),
            "first_ts_ms": self.first_ts_ms,
            "fts_available": self.fts_available,
            "group_count": self.group_count,
            "incoming_count": self.incoming_count,
            "last_ts_iso": ts_iso(self.last_ts_ms),
            "last_ts_ms": self.last_ts_ms,
            "message_count": self.message_count,
            "outgoing_count": self.outgoing_count,
            "schema_version": self.schema_version,
            "supported_schema_version": self.supported_schema_version,
            "thread_count": self.thread_count,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
}

impl CheckStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorCheck {
    pub name: String,
    pub status: CheckStatus,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorReport {
    pub db_path: PathBuf,
    pub ok: bool,
    pub checks: Vec<DoctorCheck>,
}

impl DoctorReport {
    pub fn to_json(&self) -> Value {
        json!({
            "checks": self.checks.iter().map(|check| json!({
                "message": check.message,
                "name": check.name,
                "status": check.status.as_str(),
            })).collect::<Vec<_>>(),
            "db_path": self.db_path.display().to_string(),
            "ok": self.ok,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncRow {
    pub thread_id: String,
    pub source: String,
    pub has_cursor: bool,
    pub is_old: bool,
    pub pages_done: i64,
    pub messages_inserted: i64,
    pub status: String,
    pub last_error: String,
    pub updated_at_sec: i64,
}

impl SyncRow {
    pub fn to_json(&self) -> Value {
        json!({
            "has_cursor": self.has_cursor,
            "is_old": self.is_old,
            "last_error": self.last_error,
            "messages_inserted": self.messages_inserted,
            "pages_done": self.pages_done,
            "source": self.source,
            "status": self.status,
            "thread_id": self.thread_id,
            "updated_at_sec": self.updated_at_sec,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncStatusReport {
    pub available: bool,
    pub latest_message_ts_ms: i64,
    pub counts_by_status: BTreeMap<String, i64>,
    pub total_pages_done: i64,
    pub total_messages_inserted: i64,
    pub rows: Vec<SyncRow>,
}

impl SyncStatusReport {
    pub fn to_json(&self) -> Value {
        let mut counts = Map::new();
        for (status, count) in &self.counts_by_status {
            counts.insert(status.clone(), json!(count));
        }
        json!({
            "available": self.available,
            "counts_by_status": Value::Object(counts),
            "latest_message_ts_iso": ts_iso(self.latest_message_ts_ms),
            "latest_message_ts_ms": self.latest_message_ts_ms,
            "rows": self.rows.iter().map(SyncRow::to_json).collect::<Vec<_>>(),
            "total_messages_inserted": self.total_messages_inserted,
            "total_pages_done": self.total_pages_done,
        })
    }
}

pub fn open_readonly(db_path: &Path) -> Result<Connection, CliError> {
    if !db_path.is_file() {
        return Err(CliError::NotFound(format!(
            "Không tìm thấy cơ sở dữ liệu: {}",
            db_path.display()
        )));
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(db_path, flags)?;
    conn.busy_timeout(Duration::from_millis(5_000))?;
    conn.execute_batch("PRAGMA query_only = ON;")?;
    Ok(conn)
}

fn table_exists(conn: &Connection, table: &str) -> Result<bool, CliError> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type IN ('table', 'view') AND name = ?1)",
        params![table],
        |row| row.get(0),
    )?;
    Ok(exists)
}

fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, CliError> {
    let mut stmt = conn.prepare("SELECT name FROM pragma_table_info(?1)")?;
    let rows = stmt.query_map(params![table], |row| row.get::<_, String>(0))?;
    let mut columns = Vec::new();
    for row in rows {
        columns.push(row?);
    }
    Ok(columns)
}

fn require_core_tables(conn: &Connection) -> Result<(), CliError> {
    let mut missing = Vec::new();
    for table in ["messages", "threads"] {
        if !table_exists(conn, table)? {
            missing.push(table);
        }
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(CliError::Database(format!(
            "Cơ sở dữ liệu thiếu bảng bắt buộc: {}",
            missing.join(", ")
        )))
    }
}

fn optional_text_expr(columns: &[String], qualified: &str, column: &str) -> String {
    if columns.iter().any(|name| name == column) {
        format!("COALESCE({qualified}, '')")
    } else {
        "''".to_string()
    }
}

fn optional_int_expr(columns: &[String], qualified: &str, column: &str) -> String {
    if columns.iter().any(|name| name == column) {
        format!("COALESCE({qualified}, 0)")
    } else {
        "0".to_string()
    }
}

fn schema_version(conn: &Connection) -> Result<i64, CliError> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    Ok(version)
}

fn scalar_i64(conn: &Connection, sql: &str) -> Result<i64, CliError> {
    let value: i64 = conn.query_row(sql, [], |row| row.get(0))?;
    Ok(value)
}

pub fn status_report(conn: &Connection, db_path: &Path) -> Result<StatusReport, CliError> {
    require_core_tables(conn)?;
    Ok(StatusReport {
        db_path: db_path.to_path_buf(),
        schema_version: schema_version(conn)?,
        supported_schema_version: SUPPORTED_SCHEMA_VERSION,
        thread_count: scalar_i64(conn, "SELECT COUNT(*) FROM threads")?,
        group_count: scalar_i64(
            conn,
            "SELECT COUNT(*) FROM threads WHERE COALESCE(is_group, 0) != 0",
        )?,
        message_count: scalar_i64(conn, "SELECT COUNT(*) FROM messages")?,
        outgoing_count: scalar_i64(
            conn,
            "SELECT COUNT(*) FROM messages WHERE COALESCE(is_outgoing, 0) != 0",
        )?,
        incoming_count: scalar_i64(
            conn,
            "SELECT COUNT(*) FROM messages WHERE COALESCE(is_outgoing, 0) = 0",
        )?,
        first_ts_ms: scalar_i64(
            conn,
            "SELECT COALESCE(MIN(ts), 0) FROM messages WHERE COALESCE(ts, 0) > 0",
        )?,
        last_ts_ms: scalar_i64(conn, "SELECT COALESCE(MAX(ts), 0) FROM messages")?,
        fts_available: table_exists(conn, "messages_fts")?,
        backfill_available: table_exists(conn, "history_backfill_state")?,
    })
}

pub fn list_threads(
    conn: &Connection,
    limit: usize,
    since_ms: Option<i64>,
) -> Result<Vec<ThreadSummary>, CliError> {
    require_core_tables(conn)?;
    let columns = table_columns(conn, "threads")?;
    let last_read = optional_text_expr(&columns, "t.last_read_msg_id", "last_read_msg_id");
    let contact_name = optional_int_expr(&columns, "t.contact_name", "contact_name");
    let sql = format!(
        "SELECT t.thread_id, COALESCE(t.name, ''), COALESCE(t.is_group, 0), \
         COALESCE(t.last_ts, 0), {last_read}, COUNT(m.msg_id), \
         COALESCE(MAX(m.ts), 0), {contact_name} \
         FROM threads t LEFT JOIN messages m ON m.thread_id = t.thread_id \
         GROUP BY t.thread_id \
         HAVING (?1 IS NULL OR MAX(COALESCE(t.last_ts, 0), COALESCE(MAX(m.ts), 0)) >= ?1) \
         ORDER BY MAX(COALESCE(t.last_ts, 0), COALESCE(MAX(m.ts), 0)) DESC, t.thread_id ASC \
         LIMIT ?2"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![since_ms, limit as i64], |row| {
        let last_ts_ms: i64 = row.get(3)?;
        let max_message_ts: i64 = row.get(6)?;
        Ok(ThreadSummary {
            thread_id: row.get(0)?,
            name: row.get(1)?,
            is_group: row.get::<_, i64>(2)? != 0,
            last_ts_ms,
            last_activity_ms: last_ts_ms.max(max_message_ts),
            message_count: row.get(5)?,
            last_read_msg_id: row.get(4)?,
            contact_name: row.get::<_, i64>(7)? != 0,
        })
    })?;
    let mut threads = Vec::new();
    for row in rows {
        threads.push(row?);
    }
    Ok(threads)
}

fn message_select(conn: &Connection) -> Result<String, CliError> {
    let columns = table_columns(conn, "messages")?;
    let cli_msg_id = optional_text_expr(&columns, "cli_msg_id", "cli_msg_id");
    Ok(format!(
        "msg_id AS msg_id, thread_id AS thread_id, \
         COALESCE(sender_id, '') AS sender_id, \
         COALESCE(sender_name, '') AS sender_name, \
         COALESCE(text, '') AS text, COALESCE(msg_type, '') AS msg_type, \
         COALESCE(ts, 0) AS ts, COALESCE(is_outgoing, 0) AS is_outgoing, \
         {cli_msg_id} AS cli_msg_id"
    ))
}

fn collect_messages(
    conn: &Connection,
    sql: &str,
    values: &[rusqlite::types::Value],
) -> Result<Vec<MessageRecord>, CliError> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(values.iter()), |row| {
        Ok(MessageRecord {
            msg_id: row.get(0)?,
            thread_id: row.get(1)?,
            sender_id: row.get(2)?,
            sender_name: row.get(3)?,
            text: row.get(4)?,
            msg_type: row.get(5)?,
            ts_ms: row.get(6)?,
            is_outgoing: row.get::<_, i64>(7)? != 0,
            cli_msg_id: row.get(8)?,
        })
    })?;
    let mut messages = Vec::new();
    for row in rows {
        messages.push(row?);
    }
    Ok(messages)
}

fn thread_known(conn: &Connection, thread_id: &str) -> Result<bool, CliError> {
    let known: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM threads WHERE thread_id = ?1) \
         OR EXISTS(SELECT 1 FROM messages WHERE thread_id = ?1)",
        params![thread_id],
        |row| row.get(0),
    )?;
    Ok(known)
}

fn require_thread(conn: &Connection, thread_id: &str) -> Result<(), CliError> {
    if thread_known(conn, thread_id)? {
        Ok(())
    } else {
        Err(CliError::NotFound(format!(
            "Không tìm thấy hội thoại: {thread_id}"
        )))
    }
}

/// Return the most recent `limit` messages of a thread in chronological order.
pub fn list_messages(
    conn: &Connection,
    thread_id: &str,
    limit: usize,
    since_ms: Option<i64>,
) -> Result<Vec<MessageRecord>, CliError> {
    require_core_tables(conn)?;
    require_thread(conn, thread_id)?;
    let columns = message_select(conn)?;
    let sql = format!(
        "SELECT {columns} FROM ( \
           SELECT {columns} FROM messages \
           WHERE thread_id = ?1 AND (?2 IS NULL OR COALESCE(ts, 0) >= ?2) \
           ORDER BY COALESCE(ts, 0) DESC, msg_id DESC LIMIT ?3 \
         ) ORDER BY COALESCE(ts, 0) ASC, msg_id ASC"
    );
    let values = vec![
        rusqlite::types::Value::Text(thread_id.to_string()),
        since_ms.map_or(
            rusqlite::types::Value::Null,
            rusqlite::types::Value::Integer,
        ),
        rusqlite::types::Value::Integer(limit as i64),
    ];
    collect_messages(conn, &sql, &values)
}

fn escape_like(query: &str) -> String {
    let mut escaped = String::with_capacity(query.len() + 2);
    escaped.push('%');
    for ch in query.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped.push('%');
    escaped
}

/// Substring search over message text and sender name, newest first.
/// This deliberately uses LIKE instead of the folded FTS index so the CLI
/// result is predictable on databases where `messages_fts` is absent.
pub fn search_messages(
    conn: &Connection,
    query: &str,
    thread_id: Option<&str>,
    limit: usize,
    since_ms: Option<i64>,
) -> Result<Vec<MessageRecord>, CliError> {
    require_core_tables(conn)?;
    if query.trim().is_empty() {
        return Err(CliError::Usage("Từ khóa tìm kiếm đang trống".to_string()));
    }
    let columns = message_select(conn)?;
    let sql = format!(
        "SELECT {columns} FROM messages \
         WHERE (COALESCE(text, '') LIKE ?1 ESCAPE '\\' \
            OR COALESCE(sender_name, '') LIKE ?1 ESCAPE '\\') \
           AND (?2 IS NULL OR thread_id = ?2) \
           AND (?3 IS NULL OR COALESCE(ts, 0) >= ?3) \
         ORDER BY COALESCE(ts, 0) DESC, msg_id DESC LIMIT ?4"
    );
    let values = vec![
        rusqlite::types::Value::Text(escape_like(query)),
        thread_id.map_or(rusqlite::types::Value::Null, |value| {
            rusqlite::types::Value::Text(value.to_string())
        }),
        since_ms.map_or(
            rusqlite::types::Value::Null,
            rusqlite::types::Value::Integer,
        ),
        rusqlite::types::Value::Integer(limit as i64),
    ];
    collect_messages(conn, &sql, &values)
}

fn export_rows(
    conn: &Connection,
    thread_id: Option<&str>,
    limit: usize,
    since_ms: Option<i64>,
) -> Result<Vec<MessageRecord>, CliError> {
    require_core_tables(conn)?;
    if let Some(thread_id) = thread_id {
        require_thread(conn, thread_id)?;
    }
    let columns = message_select(conn)?;
    let sql = format!(
        "SELECT {columns} FROM ( \
           SELECT {columns} FROM messages \
           WHERE (?1 IS NULL OR thread_id = ?1) \
             AND (?2 IS NULL OR COALESCE(ts, 0) >= ?2) \
           ORDER BY COALESCE(ts, 0) DESC, msg_id DESC LIMIT ?3 \
         ) ORDER BY COALESCE(ts, 0) ASC, thread_id ASC, msg_id ASC"
    );
    let values = vec![
        thread_id.map_or(rusqlite::types::Value::Null, |value| {
            rusqlite::types::Value::Text(value.to_string())
        }),
        since_ms.map_or(
            rusqlite::types::Value::Null,
            rusqlite::types::Value::Integer,
        ),
        rusqlite::types::Value::Integer(limit as i64),
    ];
    collect_messages(conn, &sql, &values)
}

fn render_messages_text(messages: &[MessageRecord]) -> String {
    let mut out = String::new();
    for message in messages {
        out.push_str(&format!(
            "[{}] {}: {}\n",
            format_ts_ms(message.ts_ms),
            message.sender_display(),
            message.text.replace('\n', "\n  ")
        ));
    }
    out
}

fn render_export_markdown(thread_id: Option<&str>, messages: &[MessageRecord]) -> String {
    let mut out = String::new();
    match thread_id {
        Some(thread_id) => out.push_str(&format!("# Xuất hội thoại {thread_id}\n\n")),
        None => out.push_str("# Xuất tin nhắn\n\n"),
    }
    out.push_str(&format!("Tổng số tin nhắn: {}\n\n", messages.len()));
    for message in messages {
        out.push_str(&format!(
            "## {} · {}\n\n",
            message.sender_display(),
            format_ts_ms(message.ts_ms)
        ));
        if thread_id.is_none() {
            out.push_str(&format!("Hội thoại: `{}`\n\n", message.thread_id));
        }
        out.push_str(&message.text);
        out.push_str("\n\n");
    }
    out
}

fn render_export_text(thread_id: Option<&str>, messages: &[MessageRecord]) -> String {
    let mut out = String::new();
    match thread_id {
        Some(thread_id) => out.push_str(&format!("Xuất hội thoại {thread_id}\n")),
        None => out.push_str("Xuất tin nhắn\n"),
    }
    out.push_str(&format!("Tổng số tin nhắn: {}\n\n", messages.len()));
    out.push_str(&render_messages_text(messages));
    out
}

/// Export the most recent `limit` matching messages as a stdout string.
/// Output is chronological. `raw_json` is never exported.
pub fn export_messages(
    conn: &Connection,
    thread_id: Option<&str>,
    format: ExportFormat,
    limit: usize,
    since_ms: Option<i64>,
) -> Result<String, CliError> {
    let messages = export_rows(conn, thread_id, limit, since_ms)?;
    match format {
        ExportFormat::Markdown => Ok(render_export_markdown(thread_id, &messages)),
        ExportFormat::Text => Ok(render_export_text(thread_id, &messages)),
        ExportFormat::Json => {
            let value = json!({
                "command": "export",
                "count": messages.len(),
                "format": "json",
                "items": messages.iter().map(MessageRecord::to_json).collect::<Vec<_>>(),
                "thread_id": thread_id,
            });
            Ok(format!("{}\n", serde_json::to_string_pretty(&value)?))
        }
    }
}

fn push_check(
    checks: &mut Vec<DoctorCheck>,
    name: &str,
    status: CheckStatus,
    message: impl Into<String>,
) {
    checks.push(DoctorCheck {
        name: name.to_string(),
        status,
        message: message.into(),
    });
}

pub fn doctor_report(conn: &Connection, db_path: &Path) -> Result<DoctorReport, CliError> {
    let mut checks = Vec::new();
    let size = fs::metadata(db_path).map_or(0, |meta| meta.len());
    push_check(
        &mut checks,
        "database_file",
        CheckStatus::Pass,
        format!("Tệp cơ sở dữ liệu tồn tại, {size} byte"),
    );
    let version = schema_version(conn)?;
    if version > SUPPORTED_SCHEMA_VERSION {
        push_check(
            &mut checks,
            "schema_version",
            CheckStatus::Fail,
            format!(
                "Phiên bản dữ liệu {version} mới hơn phiên bản CLI hỗ trợ {SUPPORTED_SCHEMA_VERSION}"
            ),
        );
    } else if version == SUPPORTED_SCHEMA_VERSION {
        push_check(
            &mut checks,
            "schema_version",
            CheckStatus::Pass,
            format!("Phiên bản dữ liệu {version}"),
        );
    } else {
        push_check(
            &mut checks,
            "schema_version",
            CheckStatus::Warn,
            format!(
                "Phiên bản dữ liệu {version}, CLI hỗ trợ tới {SUPPORTED_SCHEMA_VERSION} và đọc được cột tùy chọn còn thiếu"
            ),
        );
    }
    let quick_check: String = conn
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .unwrap_or_else(|error| format!("không kiểm tra được: {error}"));
    if quick_check == "ok" {
        push_check(
            &mut checks,
            "quick_check",
            CheckStatus::Pass,
            "PRAGMA quick_check đạt",
        );
    } else {
        push_check(
            &mut checks,
            "quick_check",
            CheckStatus::Fail,
            format!("PRAGMA quick_check: {quick_check}"),
        );
    }
    let mut core_ok = true;
    for table in ["messages", "threads"] {
        if table_exists(conn, table)? {
            push_check(
                &mut checks,
                &format!("table_{table}"),
                CheckStatus::Pass,
                format!("Có bảng {table}"),
            );
        } else {
            core_ok = false;
            push_check(
                &mut checks,
                &format!("table_{table}"),
                CheckStatus::Fail,
                format!("Thiếu bảng bắt buộc {table}"),
            );
        }
    }
    for table in ["messages_fts", "history_backfill_state", "storage_meta"] {
        if table_exists(conn, table)? {
            push_check(
                &mut checks,
                &format!("table_{table}"),
                CheckStatus::Pass,
                format!("Có bảng {table}"),
            );
        } else {
            push_check(
                &mut checks,
                &format!("table_{table}"),
                CheckStatus::Warn,
                format!("Chưa có bảng tùy chọn {table}"),
            );
        }
    }
    if core_ok {
        let message_columns = table_columns(conn, "messages")?;
        if message_columns.iter().any(|name| name == "cli_msg_id") {
            push_check(
                &mut checks,
                "messages_cli_msg_id",
                CheckStatus::Pass,
                "Có cột messages.cli_msg_id",
            );
        } else {
            push_check(
                &mut checks,
                "messages_cli_msg_id",
                CheckStatus::Warn,
                "Chưa có cột messages.cli_msg_id, CLI trả chuỗi trống cho trường này",
            );
        }
        let orphans = scalar_i64(
            conn,
            "SELECT COUNT(*) FROM messages m LEFT JOIN threads t ON t.thread_id = m.thread_id \
             WHERE t.thread_id IS NULL",
        )?;
        if orphans == 0 {
            push_check(
                &mut checks,
                "orphan_messages",
                CheckStatus::Pass,
                "Không có tin nhắn thiếu hội thoại",
            );
        } else {
            push_check(
                &mut checks,
                "orphan_messages",
                CheckStatus::Warn,
                format!("Có {orphans} tin nhắn không có dòng hội thoại tương ứng"),
            );
        }
        let empty_text = scalar_i64(
            conn,
            "SELECT COUNT(*) FROM messages WHERE COALESCE(TRIM(text), '') = ''",
        )?;
        push_check(
            &mut checks,
            "empty_text_messages",
            CheckStatus::Pass,
            format!("Có {empty_text} tin nhắn không có nội dung chữ"),
        );
    }
    let ok = checks.iter().all(|check| check.status != CheckStatus::Fail);
    Ok(DoctorReport {
        db_path: db_path.to_path_buf(),
        ok,
        checks,
    })
}

fn doctor_for_path(db_path: &Path) -> DoctorReport {
    if !db_path.is_file() {
        return DoctorReport {
            db_path: db_path.to_path_buf(),
            ok: false,
            checks: vec![DoctorCheck {
                name: "database_file".to_string(),
                status: CheckStatus::Fail,
                message: format!("Không tìm thấy cơ sở dữ liệu: {}", db_path.display()),
            }],
        };
    }
    match open_readonly(db_path).and_then(|conn| doctor_report(&conn, db_path)) {
        Ok(report) => report,
        Err(error) => DoctorReport {
            db_path: db_path.to_path_buf(),
            ok: false,
            checks: vec![DoctorCheck {
                name: "database_open".to_string(),
                status: CheckStatus::Fail,
                message: error.to_string(),
            }],
        },
    }
}

pub fn sync_status_report(
    conn: &Connection,
    thread_id: Option<&str>,
    limit: usize,
) -> Result<SyncStatusReport, CliError> {
    let latest_message_ts_ms = if table_exists(conn, "messages")? {
        scalar_i64(conn, "SELECT COALESCE(MAX(ts), 0) FROM messages")?
    } else {
        0
    };
    if !table_exists(conn, "history_backfill_state")? {
        return Ok(SyncStatusReport {
            available: false,
            latest_message_ts_ms,
            counts_by_status: BTreeMap::new(),
            total_pages_done: 0,
            total_messages_inserted: 0,
            rows: Vec::new(),
        });
    }
    let columns = table_columns(conn, "history_backfill_state")?;
    let cursor = optional_text_expr(&columns, "cursor", "cursor");
    let is_old = optional_int_expr(&columns, "is_old", "is_old");
    let pages_done = optional_int_expr(&columns, "pages_done", "pages_done");
    let inserted = optional_int_expr(&columns, "messages_inserted", "messages_inserted");
    let last_error = optional_text_expr(&columns, "last_error", "last_error");
    let updated_at = optional_int_expr(&columns, "updated_at", "updated_at");
    let status_expr = optional_text_expr(&columns, "status", "status");
    let source_expr = optional_text_expr(&columns, "source", "source");

    let mut counts_by_status = BTreeMap::new();
    {
        let sql = format!(
            "SELECT {status_expr}, COUNT(*) FROM history_backfill_state \
             WHERE (?1 IS NULL OR thread_id = ?1) GROUP BY {status_expr}"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params![thread_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (status, count) = row?;
            counts_by_status.insert(status, count);
        }
    }
    let (total_pages_done, total_messages_inserted) = {
        let sql = format!(
            "SELECT COALESCE(SUM({pages_done}), 0), COALESCE(SUM({inserted}), 0) \
             FROM history_backfill_state WHERE (?1 IS NULL OR thread_id = ?1)"
        );
        conn.query_row(&sql, params![thread_id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })?
    };
    let sql = format!(
        "SELECT thread_id, {source_expr}, {cursor}, {is_old}, {pages_done}, {inserted}, \
         {status_expr}, {last_error}, {updated_at} \
         FROM history_backfill_state \
         WHERE (?1 IS NULL OR thread_id = ?1) \
         ORDER BY {updated_at} DESC, thread_id ASC, {source_expr} ASC LIMIT ?2"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![thread_id, limit as i64], |row| {
        let cursor_value: String = row.get(2)?;
        Ok(SyncRow {
            thread_id: row.get(0)?,
            source: row.get(1)?,
            has_cursor: !cursor_value.is_empty(),
            is_old: row.get::<_, i64>(3)? != 0,
            pages_done: row.get(4)?,
            messages_inserted: row.get(5)?,
            status: row.get(6)?,
            last_error: row.get(7)?,
            updated_at_sec: row.get(8)?,
        })
    })?;
    let mut sync_rows = Vec::new();
    for row in rows {
        sync_rows.push(row?);
    }
    Ok(SyncStatusReport {
        available: true,
        latest_message_ts_ms,
        counts_by_status,
        total_pages_done,
        total_messages_inserted,
        rows: sync_rows,
    })
}

pub fn read_allowlist(path: &Path) -> Result<Vec<String>, CliError> {
    let content = fs::read_to_string(path).map_err(|error| {
        CliError::Denied(format!(
            "Không đọc được tệp danh sách cho phép {}: {error}",
            path.display()
        ))
    })?;
    let trimmed = content.trim();
    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        let value: Value = serde_json::from_str(trimmed).map_err(|error| {
            CliError::Denied(format!(
                "Tệp danh sách cho phép không phải JSON hợp lệ {}: {error}",
                path.display()
            ))
        })?;
        let items = match &value {
            Value::Array(items) => Some(items.clone()),
            Value::Object(object) => object
                .get("threads")
                .or_else(|| object.get("allowlist"))
                .and_then(Value::as_array)
                .cloned(),
            _ => None,
        };
        let items = items.ok_or_else(|| {
            CliError::Denied(
                "Danh sách cho phép JSON cần là mảng mã hội thoại hoặc đối tượng có khóa threads"
                    .to_string(),
            )
        })?;
        let mut allowed = Vec::new();
        for item in items {
            match item.as_str() {
                Some(value) if !value.trim().is_empty() => {
                    allowed.push(value.trim().to_string());
                }
                _ => {
                    return Err(CliError::Denied(
                        "Danh sách cho phép JSON chỉ nhận mã hội thoại dạng chuỗi".to_string(),
                    ));
                }
            }
        }
        return Ok(allowed);
    }
    let mut allowed = Vec::new();
    for line in content.lines() {
        let without_comment = line.split('#').next().unwrap_or_default();
        for value in without_comment.split(',') {
            let value = value.trim();
            if !value.is_empty() {
                allowed.push(value.to_string());
            }
        }
    }
    Ok(allowed)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as i64)
}

fn payload_hash(thread_id: &str, text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in thread_id
        .bytes()
        .chain(std::iter::once(0))
        .chain(text.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn ensure_parent_dir(path: &Path) -> Result<(), CliError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

struct LedgerLock {
    path: PathBuf,
}

impl Drop for LedgerLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn acquire_ledger_lock(ledger_path: &Path) -> Result<LedgerLock, CliError> {
    ensure_parent_dir(ledger_path)?;
    let lock_path = PathBuf::from(format!("{}.lock", ledger_path.display()));
    for _ in 0..100 {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
        {
            Ok(mut file) => {
                let _ = writeln!(file, "{}", std::process::id());
                return Ok(LedgerLock { path: lock_path });
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err(CliError::Io(format!(
        "Sổ ghi idempotency đang bị khóa: {}",
        lock_path.display()
    )))
}

fn read_ledger_entries(ledger_path: &Path) -> Result<Map<String, Value>, CliError> {
    if !ledger_path.is_file() {
        return Ok(Map::new());
    }
    let content = fs::read_to_string(ledger_path)?;
    if content.trim().is_empty() {
        return Ok(Map::new());
    }
    let value: Value = serde_json::from_str(&content).map_err(|error| {
        CliError::Io(format!(
            "Sổ ghi idempotency không phải JSON hợp lệ {}: {error}",
            ledger_path.display()
        ))
    })?;
    let object = value.as_object().ok_or_else(|| {
        CliError::Io(format!(
            "Sổ ghi idempotency phải là đối tượng JSON: {}",
            ledger_path.display()
        ))
    })?;
    match object.get("entries") {
        Some(Value::Object(entries)) => Ok(entries.clone()),
        Some(_) => Err(CliError::Io(
            "Khóa entries trong sổ ghi idempotency phải là đối tượng JSON".to_string(),
        )),
        None => Ok(Map::new()),
    }
}

fn write_ledger_entries(ledger_path: &Path, entries: &Map<String, Value>) -> Result<(), CliError> {
    ensure_parent_dir(ledger_path)?;
    let value = json!({
        "entries": Value::Object(entries.clone()),
        "version": 1,
    });
    let content = format!("{}\n", serde_json::to_string_pretty(&value)?);
    let file_name = ledger_path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "cli-send-ledger.json".to_string());
    let temp_path = ledger_path.with_file_name(format!(
        ".{file_name}.tmp-{}-{}",
        std::process::id(),
        now_ms()
    ));
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
    }
    match fs::rename(&temp_path, ledger_path) {
        Ok(()) => Ok(()),
        Err(first_error) => {
            if ledger_path.is_file() {
                fs::remove_file(ledger_path)?;
                fs::rename(&temp_path, ledger_path).map_err(|error| {
                    let _ = fs::remove_file(&temp_path);
                    CliError::Io(format!(
                        "Không ghi được sổ idempotency {}: {error} (lỗi đầu tiên: {first_error})",
                        ledger_path.display()
                    ))
                })
            } else {
                let _ = fs::remove_file(&temp_path);
                Err(first_error.into())
            }
        }
    }
}

fn ledger_entry_matches(entry: &Value, thread_id: &str, text: &str) -> bool {
    entry.get("thread_id").and_then(Value::as_str) == Some(thread_id)
        && entry.get("payload_hash").and_then(Value::as_str)
            == Some(payload_hash(thread_id, text).as_str())
        && entry.get("text_chars").and_then(Value::as_u64) == Some(text.chars().count() as u64)
}

/// Validate a send request and, only with `--confirm`, record its
/// idempotency key in the JSON ledger. The returned plan is the handoff to
/// the coordinator; this function performs no network or API send.
pub fn plan_send(args: &SendArgs, context: &CliContext) -> Result<SendPlan, CliError> {
    validate_send_args(args)?;
    let ledger_path = args
        .ledger_path
        .clone()
        .or_else(|| context.ledger_path.clone());
    let allowlist_path = args
        .allowlist_path
        .clone()
        .or_else(|| context.allowlist_path.clone());

    let allowlisted = match &allowlist_path {
        Some(path) => {
            if !path.is_file() {
                return Err(CliError::Denied(format!(
                    "Không tìm thấy tệp danh sách cho phép: {}",
                    path.display()
                )));
            }
            let allowed = read_allowlist(path)?;
            if allowed.iter().any(|thread_id| thread_id == &args.thread_id) {
                Some(true)
            } else {
                return Err(CliError::Denied(format!(
                    "Hội thoại {} không nằm trong danh sách cho phép",
                    args.thread_id
                )));
            }
        }
        None if args.confirm => {
            return Err(CliError::Denied(
                "Gửi thật cần --allowlist <tệp> hoặc allowlist trong CliContext".to_string(),
            ));
        }
        None => None,
    };

    if !args.confirm {
        let mut action = SendAction::DryRun;
        let mut duplicate = false;
        let mut recorded = false;
        if let (Some(key), Some(path)) = (&args.idempotency_key, &ledger_path) {
            let entries = read_ledger_entries(path)?;
            if let Some(entry) = entries.get(key) {
                if ledger_entry_matches(entry, &args.thread_id, &args.text) {
                    action = SendAction::AlreadyRecorded;
                    duplicate = true;
                    recorded = true;
                } else {
                    return Err(CliError::Duplicate(format!(
                        "Khóa idempotency {key} đã dùng cho nội dung hoặc hội thoại khác"
                    )));
                }
            }
        }
        return Ok(SendPlan {
            thread_id: args.thread_id.clone(),
            text: args.text.clone(),
            action,
            dry_run: true,
            confirmed: false,
            idempotency_key: args.idempotency_key.clone(),
            ledger_path,
            allowlisted,
            duplicate,
            recorded,
        });
    }

    let key = args
        .idempotency_key
        .clone()
        .ok_or_else(|| CliError::Usage("Gửi thật cần --idempotency-key <khóa>".to_string()))?;
    let ledger_path = ledger_path.ok_or_else(|| {
        CliError::Usage("Gửi thật cần --ledger <tệp JSON> hoặc ledger trong CliContext".to_string())
    })?;
    let _lock = acquire_ledger_lock(&ledger_path)?;
    let mut entries = read_ledger_entries(&ledger_path)?;
    if let Some(entry) = entries.get(&key) {
        if ledger_entry_matches(entry, &args.thread_id, &args.text) {
            return Ok(SendPlan {
                thread_id: args.thread_id.clone(),
                text: args.text.clone(),
                action: SendAction::AlreadyRecorded,
                dry_run: false,
                confirmed: true,
                idempotency_key: Some(key),
                ledger_path: Some(ledger_path),
                allowlisted,
                duplicate: true,
                recorded: true,
            });
        }
        return Err(CliError::Duplicate(format!(
            "Khóa idempotency {key} đã dùng cho nội dung hoặc hội thoại khác"
        )));
    }
    let now = now_ms();
    entries.insert(
        key.clone(),
        json!({
            "created_at_ms": now,
            "detail": "",
            "payload_hash": payload_hash(&args.thread_id, &args.text),
            "status": "planned",
            "text_chars": args.text.chars().count(),
            "thread_id": args.thread_id,
            "updated_at_ms": now,
        }),
    );
    write_ledger_entries(&ledger_path, &entries)?;
    Ok(SendPlan {
        thread_id: args.thread_id.clone(),
        text: args.text.clone(),
        action: SendAction::ReadyToSend,
        dry_run: false,
        confirmed: true,
        idempotency_key: Some(key),
        ledger_path: Some(ledger_path),
        allowlisted,
        duplicate: false,
        recorded: true,
    })
}

/// Record the coordinator API result for a previously planned send.
/// A failed entry still blocks reuse of the same key; retry with a new key.
pub fn mark_send_result(
    ledger_path: &Path,
    idempotency_key: &str,
    succeeded: bool,
    detail: &str,
) -> Result<(), CliError> {
    validate_idempotency_key(idempotency_key)?;
    let _lock = acquire_ledger_lock(ledger_path)?;
    let mut entries = read_ledger_entries(ledger_path)?;
    let entry = entries.get_mut(idempotency_key).ok_or_else(|| {
        CliError::NotFound(format!(
            "Không tìm thấy khóa idempotency trong sổ ghi: {idempotency_key}"
        ))
    })?;
    let object = entry.as_object_mut().ok_or_else(|| {
        CliError::Io("Mục trong sổ ghi idempotency không phải đối tượng JSON".to_string())
    })?;
    let status = if succeeded { "sent" } else { "failed" };
    object.insert("status".to_string(), json!(status));
    object.insert("updated_at_ms".to_string(), json!(now_ms()));
    object.insert(
        "detail".to_string(),
        json!(detail.chars().take(500).collect::<String>()),
    );
    write_ledger_entries(ledger_path, &entries)
}

pub fn usage_text() -> &'static str {
    r#"Cách dùng: ctdozlite [cli] <lệnh> [tùy chọn]

Lệnh:
  status                         Tổng quan cơ sở dữ liệu
  threads                        Danh sách hội thoại
  messages --thread <mã>         Tin nhắn của một hội thoại
  search <từ khóa>               Tìm tin nhắn theo nội dung hoặc người gửi
  export                         Xuất tin nhắn ra stdout
  doctor                         Kiểm tra cơ sở dữ liệu
  sync-status                    Trạng thái nạp lịch sử
  completions <zsh|bash|fish>    Script hoàn thành lệnh
  send --thread <mã> <nội dung>  Lập kế hoạch gửi, mặc định dry-run
  help [lệnh]                    Trợ giúp

Tùy chọn chung:
  --db <tệp>                     Cơ sở dữ liệu SQLite, mở chỉ đọc
  --json                         Xuất JSON ổn định
  --limit <số>                   Giới hạn số dòng
  --since <epoch|ngày>           Chỉ lấy từ thời điểm này, giờ UTC
  --thread <mã>                  Lọc theo hội thoại

Xuất dữ liệu:
  export --format md|json|txt [--thread <mã>] [--limit <số>] [--since <mốc>]

Gửi tin nhắn:
  send --thread <mã> [--allowlist <tệp>] [--ledger <tệp JSON>]
       [--idempotency-key <khóa>] [--dry-run] <nội dung>
  send --thread <mã> --allowlist <tệp> --ledger <tệp JSON>
       --idempotency-key <khóa> --confirm <nội dung>
  Module CLI không tự gửi; bản --confirm chỉ ghi khóa idempotency và trả
  SendPlan để tầng điều phối gọi API.
"#
}

pub fn help_text(topic: Option<&str>) -> String {
    match topic {
        None | Some("help") => usage_text().to_string(),
        Some("status") => "status [--db <tệp>] [--json]\n".to_string(),
        Some("threads") => {
            "threads [--db <tệp>] [--json] [--limit <số>] [--since <epoch|ngày>]\n".to_string()
        }
        Some("messages") => {
            "messages --thread <mã> [--db <tệp>] [--json] [--limit <số>] [--since <epoch|ngày>]\n"
                .to_string()
        }
        Some("search") => {
            "search <từ khóa> [--thread <mã>] [--db <tệp>] [--json] [--limit <số>] [--since <epoch|ngày>]\n"
                .to_string()
        }
        Some("export") => {
            "export [--thread <mã>] [--format md|json|txt] [--db <tệp>] [--limit <số>] [--since <epoch|ngày>]\n"
                .to_string()
        }
        Some("doctor") => "doctor [--db <tệp>] [--json]\n".to_string(),
        Some("sync-status") => {
            "sync-status [--thread <mã>] [--db <tệp>] [--json] [--limit <số>]\n".to_string()
        }
        Some("completions") => "completions <zsh|bash|fish> [--json]\n".to_string(),
        Some("send") => concat!(
            "send --thread <mã> [--allowlist <tệp>] [--ledger <tệp JSON>] ",
            "[--idempotency-key <khóa>] [--dry-run|--confirm] [--json] <nội dung>\n",
            "Mặc định dry-run và không gửi. --confirm bắt buộc có allowlist, ledger và khóa idempotency; ",
            "module CLI chỉ trả SendPlan cho tầng điều phối.\n"
        )
        .to_string(),
        Some(other) => format!("Không có trợ giúp cho lệnh {other}\n{}", usage_text()),
    }
}

pub fn completions(shell: Shell) -> &'static str {
    match shell {
        Shell::Zsh => {
            r#"#compdef ctdozlite
_ctdozlite() {
  local -a commands
  commands=(
    'status:Tổng quan cơ sở dữ liệu'
    'threads:Danh sách hội thoại'
    'messages:Tin nhắn của một hội thoại'
    'search:Tìm tin nhắn'
    'export:Xuất tin nhắn'
    'doctor:Kiểm tra cơ sở dữ liệu'
    'sync-status:Trạng thái nạp lịch sử'
    'completions:Script hoàn thành lệnh'
    'send:Lập kế hoạch gửi tin nhắn'
    'help:Trợ giúp'
  )
  _arguments \
    '--db[Tệp cơ sở dữ liệu]:tệp:_files' \
    '--json[Xuất JSON]' \
    '--limit[Giới hạn số dòng]:số:' \
    '--since[Mốc thời gian]:mốc:' \
    '--thread[Mã hội thoại]:mã:' \
    '--format[Định dạng xuất]:định dạng:(md json txt)' \
    '--allowlist[Tệp danh sách cho phép]:tệp:_files' \
    '--ledger[Tệp sổ idempotency]:tệp:_files' \
    '--idempotency-key[Khóa idempotency]:khóa:' \
    '--dry-run[Chỉ kiểm tra, không gửi]' \
    '--confirm[Xác nhận lập kế hoạch gửi]' \
    '1:lệnh:->commands' \
    '*::đối số:->args'
  case $state in
    commands) _describe 'lệnh' commands ;;
    args)
      case $words[2] in
        completions) _values 'shell' zsh bash fish ;;
        help) _describe 'lệnh' commands ;;
      esac
      ;;
  esac
}
_ctdozlite "$@"
"#
        }
        Shell::Bash => {
            r#"_ctdozlite() {
  local cur prev commands flags
  cur="${COMP_WORDS[COMP_CWORD]}"
  prev="${COMP_WORDS[COMP_CWORD-1]}"
  commands="status threads messages search export doctor sync-status completions send help"
  flags="--db --json --limit --since --thread --format --allowlist --ledger --idempotency-key --dry-run --confirm --help"
  case "$prev" in
    --format)
      COMPREPLY=( $(compgen -W "md json txt" -- "$cur") )
      return
      ;;
    --db|--allowlist|--ledger)
      COMPREPLY=( $(compgen -f -- "$cur") )
      return
      ;;
    completions)
      COMPREPLY=( $(compgen -W "zsh bash fish" -- "$cur") )
      return
      ;;
    help)
      COMPREPLY=( $(compgen -W "$commands" -- "$cur") )
      return
      ;;
  esac
  if [[ "$cur" == -* ]]; then
    COMPREPLY=( $(compgen -W "$flags" -- "$cur") )
  elif [[ $COMP_CWORD -eq 1 ]]; then
    COMPREPLY=( $(compgen -W "$commands" -- "$cur") )
  fi
}
complete -F _ctdozlite ctdozlite
"#
        }
        Shell::Fish => {
            r#"complete -c ctdozlite -f
complete -c ctdozlite -n '__fish_use_subcommand' -a status -d 'Tổng quan cơ sở dữ liệu'
complete -c ctdozlite -n '__fish_use_subcommand' -a threads -d 'Danh sách hội thoại'
complete -c ctdozlite -n '__fish_use_subcommand' -a messages -d 'Tin nhắn của một hội thoại'
complete -c ctdozlite -n '__fish_use_subcommand' -a search -d 'Tìm tin nhắn'
complete -c ctdozlite -n '__fish_use_subcommand' -a export -d 'Xuất tin nhắn'
complete -c ctdozlite -n '__fish_use_subcommand' -a doctor -d 'Kiểm tra cơ sở dữ liệu'
complete -c ctdozlite -n '__fish_use_subcommand' -a sync-status -d 'Trạng thái nạp lịch sử'
complete -c ctdozlite -n '__fish_use_subcommand' -a completions -d 'Script hoàn thành lệnh'
complete -c ctdozlite -n '__fish_use_subcommand' -a send -d 'Lập kế hoạch gửi tin nhắn'
complete -c ctdozlite -n '__fish_use_subcommand' -a help -d 'Trợ giúp'
complete -c ctdozlite -l db -r -d 'Tệp cơ sở dữ liệu'
complete -c ctdozlite -l json -d 'Xuất JSON'
complete -c ctdozlite -l limit -r -d 'Giới hạn số dòng'
complete -c ctdozlite -l since -r -d 'Mốc thời gian'
complete -c ctdozlite -l thread -r -d 'Mã hội thoại'
complete -c ctdozlite -l format -r -a 'md json txt' -d 'Định dạng xuất'
complete -c ctdozlite -l allowlist -r -d 'Tệp danh sách cho phép'
complete -c ctdozlite -l ledger -r -d 'Tệp sổ idempotency'
complete -c ctdozlite -l idempotency-key -r -d 'Khóa --idempotency-key'
complete -c ctdozlite -l dry-run -d 'Chỉ kiểm tra, không gửi'
complete -c ctdozlite -l confirm -d 'Xác nhận lập kế hoạch gửi'
complete -c ctdozlite -n '__fish_seen_subcommand_from completions' -a 'zsh bash fish'
"#
        }
    }
}

fn json_stdout(value: Value) -> Result<String, CliError> {
    Ok(format!("{}\n", serde_json::to_string_pretty(&value)?))
}

fn render_status_text(report: &StatusReport) -> String {
    format!(
        "Cơ sở dữ liệu: {}\nPhiên bản dữ liệu: {} (CLI hỗ trợ tới {})\nHội thoại: {} (nhóm: {})\nTin nhắn: {} (gửi đi: {}, nhận về: {})\nTin nhắn đầu: {}\nTin nhắn cuối: {}\nChỉ mục FTS: {}\nBảng nạp lịch sử: {}\n",
        report.db_path.display(),
        report.schema_version,
        report.supported_schema_version,
        report.thread_count,
        report.group_count,
        report.message_count,
        report.outgoing_count,
        report.incoming_count,
        format_ts_ms(report.first_ts_ms),
        format_ts_ms(report.last_ts_ms),
        if report.fts_available { "có" } else { "chưa có" },
        if report.backfill_available {
            "có"
        } else {
            "chưa có"
        },
    )
}

fn render_threads_text(threads: &[ThreadSummary]) -> String {
    let mut out = String::from("mã hội thoại\tloại\tsố tin\tHoạt động cuối\ttên\n");
    for thread in threads {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            thread.thread_id,
            if thread.is_group {
                "nhóm"
            } else {
                "cá nhân"
            },
            thread.message_count,
            format_ts_ms(thread.last_activity_ms),
            thread.name.replace(['\t', '\n'], " ")
        ));
    }
    out
}

fn render_doctor_text(report: &DoctorReport) -> String {
    let mut out = format!(
        "Kiểm tra cơ sở dữ liệu: {}\nKết quả: {}\n",
        report.db_path.display(),
        if report.ok { "đạt" } else { "có lỗi" }
    );
    for check in &report.checks {
        out.push_str(&format!(
            "[{}] {}: {}\n",
            check.status.as_str(),
            check.name,
            check.message
        ));
    }
    out
}

fn render_sync_text(report: &SyncStatusReport) -> String {
    let mut out = String::new();
    if !report.available {
        out.push_str("Chưa có bảng history_backfill_state.\n");
    }
    out.push_str(&format!(
        "Tin nhắn mới nhất: {}\nTổng trang đã nạp: {}\nTổng tin đã nạp: {}\n",
        format_ts_ms(report.latest_message_ts_ms),
        report.total_pages_done,
        report.total_messages_inserted
    ));
    for (status, count) in &report.counts_by_status {
        out.push_str(&format!("Trạng thái {status}: {count}\n"));
    }
    for row in &report.rows {
        out.push_str(&format!(
            "{}\t{}\t{}\ttrang {}\ttin {}\tcập nhật {}\n",
            row.thread_id,
            row.source,
            row.status,
            row.pages_done,
            row.messages_inserted,
            row.updated_at_sec
        ));
        if !row.last_error.is_empty() {
            out.push_str(&format!("  Lỗi cuối: {}\n", row.last_error));
        }
    }
    out
}

fn render_send_text(plan: &SendPlan) -> String {
    let action = match plan.action {
        SendAction::DryRun => "dry-run, chưa gửi",
        SendAction::ReadyToSend => "sẵn sàng để tầng điều phối gửi, module CLI chưa gửi",
        SendAction::AlreadyRecorded => "khóa đã được ghi trước đó, không gửi lại",
    };
    format!(
        "Hội thoại: {}\nTrạng thái: {}\nKhóa idempotency: {}\nĐã ghi sổ: {}\nNội dung: {}\n",
        plan.thread_id,
        action,
        plan.idempotency_key.as_deref().unwrap_or("-"),
        if plan.recorded { "có" } else { "chưa" },
        plan.text
    )
}

fn resolved_db_path(parsed: &ParsedArgs, context: &CliContext) -> PathBuf {
    parsed
        .global
        .db_path
        .clone()
        .unwrap_or_else(|| context.db_path.clone())
}

/// Execute a parsed command. Read commands open the database read-only.
/// A confirmed send only records the idempotency key and returns a plan.
pub fn execute(parsed: &ParsedArgs, context: &CliContext) -> Result<CliOutcome, CliError> {
    match &parsed.command {
        Command::Help { topic } => {
            let text = help_text(topic.as_deref());
            if parsed.global.json {
                Ok(CliOutcome::ok(json_stdout(json!({
                    "command": "help",
                    "topic": topic,
                    "usage": text,
                }))?))
            } else {
                Ok(CliOutcome::ok(text))
            }
        }
        Command::Completions { shell } => {
            if parsed.global.json {
                Ok(CliOutcome::ok(json_stdout(json!({
                    "command": "completions",
                    "script": completions(*shell),
                    "shell": shell.as_str(),
                }))?))
            } else {
                Ok(CliOutcome::ok(completions(*shell).to_string()))
            }
        }
        Command::Send(args) => {
            let plan = plan_send(args, context)?;
            let stdout = if parsed.global.json {
                json_stdout(json!({
                    "command": "send",
                    "plan": plan.to_json(),
                }))?
            } else {
                render_send_text(&plan)
            };
            let exit_code = match plan.action {
                SendAction::AlreadyRecorded => ExitCode::Duplicate,
                SendAction::DryRun | SendAction::ReadyToSend => ExitCode::Success,
            };
            Ok(CliOutcome {
                stdout,
                stderr: String::new(),
                exit_code,
                send_plan: Some(plan),
            })
        }
        Command::Doctor => {
            let db_path = resolved_db_path(parsed, context);
            let report = doctor_for_path(&db_path);
            let stdout = if parsed.global.json {
                json_stdout(json!({
                    "command": "doctor",
                    "doctor": report.to_json(),
                }))?
            } else {
                render_doctor_text(&report)
            };
            Ok(CliOutcome {
                stdout,
                stderr: String::new(),
                exit_code: if report.ok {
                    ExitCode::Success
                } else {
                    ExitCode::Database
                },
                send_plan: None,
            })
        }
        Command::Status => {
            let db_path = resolved_db_path(parsed, context);
            let conn = open_readonly(&db_path)?;
            let report = status_report(&conn, &db_path)?;
            if parsed.global.json {
                Ok(CliOutcome::ok(json_stdout(json!({
                    "command": "status",
                    "status": report.to_json(),
                }))?))
            } else {
                Ok(CliOutcome::ok(render_status_text(&report)))
            }
        }
        Command::Threads { limit, since_ms } => {
            let db_path = resolved_db_path(parsed, context);
            let conn = open_readonly(&db_path)?;
            let threads = list_threads(&conn, *limit, *since_ms)?;
            if parsed.global.json {
                Ok(CliOutcome::ok(json_stdout(json!({
                    "command": "threads",
                    "count": threads.len(),
                    "items": threads.iter().map(ThreadSummary::to_json).collect::<Vec<_>>(),
                }))?))
            } else {
                Ok(CliOutcome::ok(render_threads_text(&threads)))
            }
        }
        Command::Messages {
            thread_id,
            limit,
            since_ms,
        } => {
            let db_path = resolved_db_path(parsed, context);
            let conn = open_readonly(&db_path)?;
            let messages = list_messages(&conn, thread_id, *limit, *since_ms)?;
            if parsed.global.json {
                Ok(CliOutcome::ok(json_stdout(json!({
                    "command": "messages",
                    "count": messages.len(),
                    "items": messages.iter().map(MessageRecord::to_json).collect::<Vec<_>>(),
                    "thread_id": thread_id,
                }))?))
            } else {
                Ok(CliOutcome::ok(render_messages_text(&messages)))
            }
        }
        Command::Search {
            query,
            thread_id,
            limit,
            since_ms,
        } => {
            let db_path = resolved_db_path(parsed, context);
            let conn = open_readonly(&db_path)?;
            let messages = search_messages(&conn, query, thread_id.as_deref(), *limit, *since_ms)?;
            if parsed.global.json {
                Ok(CliOutcome::ok(json_stdout(json!({
                    "command": "search",
                    "count": messages.len(),
                    "items": messages.iter().map(MessageRecord::to_json).collect::<Vec<_>>(),
                    "query": query,
                    "thread_id": thread_id,
                }))?))
            } else {
                Ok(CliOutcome::ok(render_messages_text(&messages)))
            }
        }
        Command::Export {
            thread_id,
            format,
            limit,
            since_ms,
        } => {
            let db_path = resolved_db_path(parsed, context);
            let conn = open_readonly(&db_path)?;
            let stdout = export_messages(&conn, thread_id.as_deref(), *format, *limit, *since_ms)?;
            Ok(CliOutcome::ok(stdout))
        }
        Command::SyncStatus { thread_id, limit } => {
            let db_path = resolved_db_path(parsed, context);
            let conn = open_readonly(&db_path)?;
            let report = sync_status_report(&conn, thread_id.as_deref(), *limit)?;
            if parsed.global.json {
                Ok(CliOutcome::ok(json_stdout(json!({
                    "command": "sync-status",
                    "sync": report.to_json(),
                    "thread_id": thread_id,
                }))?))
            } else {
                Ok(CliOutcome::ok(render_sync_text(&report)))
            }
        }
    }
}

/// Parse and execute in one call, converting errors into an outcome.
/// The coordinator must still inspect `send_plan` before printing or exiting.
pub fn run<I, S>(args: I, context: &CliContext) -> CliOutcome
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    match parse_args(args).and_then(|parsed| execute(&parsed, context)) {
        Ok(outcome) => outcome,
        Err(error) => CliOutcome {
            stdout: String::new(),
            stderr: format!("Lỗi: {error}\n"),
            exit_code: error.exit_code(),
            send_plan: None,
        },
    }
}
