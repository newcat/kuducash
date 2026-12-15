//! The server's settings: a TOML file plus `KUDUCASH_<KEY>` environment variables, which
//! override the file (ADR 0007, NFR-SECURITY UX notes).

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The server's settings, validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Where to listen; loopback by default (ADR 0007).
    pub listen: SocketAddr,
    /// The folder whose `.kuducash` files are served (DOM-BOOK rule 22).
    pub books_folder: PathBuf,
    /// The built UI; without it, only the API is served.
    pub ui_folder: Option<PathBuf>,
    /// Minutes without activity before a session locks (NFR-SECURITY 3.2).
    pub idle_timeout_minutes: u32,
    /// Hours after which a session ends whatever the activity (NFR-SECURITY 3.2).
    pub session_max_hours: u32,
    /// Proxies whose `X-Forwarded-For` and `X-Forwarded-Proto` are trusted (5.3).
    pub trusted_proxies: Vec<IpAddr>,
    /// The origin browsers use behind a proxy, for the CSRF check (5.5).
    pub public_origin: Option<String>,
    /// Allows unlocking over plain HTTP from other machines (5.4).
    pub allow_insecure_http: bool,
    /// Lists the book files to clients that haven't unlocked (5.7).
    pub show_book_list: bool,
    /// Where uploaded files wait for their import: the system's temporary folder, never
    /// the books folder (ADR 0012 decision 4). Not a setting.
    pub upload_folder: PathBuf,
    /// The largest upload (ADR 0012 decision 4: 512 MiB). Not a setting; tests lower it.
    pub max_upload_bytes: u64,
    /// The largest bank statement upload (FEAT-IMPORT-BANK 3.4: 64 MiB). Not a setting;
    /// tests lower it.
    pub max_statement_upload_bytes: u64,
}

/// The largest upload (ADR 0012 decision 4).
pub const MAX_UPLOAD_BYTES: u64 = 512 * 1024 * 1024;

/// The largest bank statement upload (FEAT-IMPORT-BANK 3.4).
pub const MAX_STATEMENT_UPLOAD_BYTES: u64 = 64 * 1024 * 1024;

/// A setting that can't be used; the message names its key.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("can't read the config file {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("the config file is invalid: {0}")]
    File(String),
    #[error("{key}: {reason}")]
    Invalid { key: &'static str, reason: String },
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    listen: Option<SocketAddr>,
    books_folder: Option<PathBuf>,
    ui_folder: Option<PathBuf>,
    idle_timeout_minutes: Option<u32>,
    session_max_hours: Option<u32>,
    trusted_proxies: Option<Vec<IpAddr>>,
    public_origin: Option<String>,
    allow_insecure_http: Option<bool>,
    show_book_list: Option<bool>,
}

fn invalid(key: &'static str, reason: impl Into<String>) -> ConfigError {
    ConfigError::Invalid {
        key,
        reason: reason.into(),
    }
}

/// The environment value of `key`, parsed; `None` when unset.
fn env_value<T: std::str::FromStr>(
    env: &dyn Fn(&str) -> Option<String>,
    key: &'static str,
) -> Result<Option<T>, ConfigError> {
    let var = format!("KUDUCASH_{}", key.to_ascii_uppercase());
    match env(&var) {
        None => Ok(None),
        Some(text) => text
            .trim()
            .parse()
            .map(Some)
            .map_err(|_| invalid(key, format!("{var} has an invalid value"))),
    }
}

fn in_range(key: &'static str, value: u32, min: u32, max: u32) -> Result<u32, ConfigError> {
    if (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(invalid(key, format!("must be between {min} and {max}")))
    }
}

/// What the command line asks for; it wins over the environment and the config file.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CliArgs {
    /// `--config <file>`.
    pub config: Option<PathBuf>,
    /// `--books-folder <dir>`: the folder whose books are served.
    pub books_folder: Option<PathBuf>,
}

impl CliArgs {
    /// Parses the arguments after the program name; both `--flag value` and `--flag=value`.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<CliArgs, ConfigError> {
        let mut out = CliArgs::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let (flag, inline) = match arg.split_once('=') {
                Some((f, v)) => (f.to_owned(), Some(v.to_owned())),
                None => (arg, None),
            };
            let slot = match flag.as_str() {
                "--config" => &mut out.config,
                "--books-folder" => &mut out.books_folder,
                other => {
                    return Err(invalid(
                        "arguments",
                        format!("unknown argument {other} (use --config or --books-folder)"),
                    ));
                }
            };
            let value = inline.or_else(|| args.next()).filter(|v| !v.is_empty());
            match value {
                Some(v) => *slot = Some(PathBuf::from(v)),
                None => return Err(invalid("arguments", format!("{flag} needs a value"))),
            }
        }
        Ok(out)
    }
}

impl Config {
    /// Reads `file` (if any), then applies the environment.
    pub fn load(
        file: Option<&Path>,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Config, ConfigError> {
        let f: FileConfig = match file {
            None => FileConfig::default(),
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
                    path: path.to_owned(),
                    source,
                })?;
                toml::from_str(&text).map_err(|e| ConfigError::File(e.message().to_owned()))?
            }
        };
        let trusted_proxies = match env("KUDUCASH_TRUSTED_PROXIES") {
            None => f.trusted_proxies.unwrap_or_default(),
            Some(list) => list
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| {
                    s.parse()
                        .map_err(|_| invalid("trusted_proxies", "not an IP address"))
                })
                .collect::<Result<_, _>>()?,
        };
        let public_origin = env("KUDUCASH_PUBLIC_ORIGIN").or(f.public_origin);
        if let Some(o) = &public_origin
            && !(o.starts_with("https://") || o.starts_with("http://"))
        {
            return Err(invalid(
                "public_origin",
                "must start with https:// or http://",
            ));
        }
        Ok(Config {
            listen: env_value(env, "listen")?
                .or(f.listen)
                .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 7342))),
            books_folder: env("KUDUCASH_BOOKS_FOLDER")
                .map(PathBuf::from)
                .or(f.books_folder)
                .unwrap_or_else(|| PathBuf::from("books")),
            ui_folder: env("KUDUCASH_UI_FOLDER").map(PathBuf::from).or(f.ui_folder),
            idle_timeout_minutes: in_range(
                "idle_timeout_minutes",
                env_value(env, "idle_timeout_minutes")?
                    .or(f.idle_timeout_minutes)
                    .unwrap_or(15),
                5,
                240,
            )?,
            session_max_hours: in_range(
                "session_max_hours",
                env_value(env, "session_max_hours")?
                    .or(f.session_max_hours)
                    .unwrap_or(1),
                1,
                72,
            )?,
            trusted_proxies,
            public_origin,
            allow_insecure_http: env_value(env, "allow_insecure_http")?
                .or(f.allow_insecure_http)
                .unwrap_or(false),
            show_book_list: env_value(env, "show_book_list")?
                .or(f.show_book_list)
                .unwrap_or(true),
            upload_folder: std::env::temp_dir(),
            max_upload_bytes: MAX_UPLOAD_BYTES,
            max_statement_upload_bytes: MAX_STATEMENT_UPLOAD_BYTES,
        })
    }
}
