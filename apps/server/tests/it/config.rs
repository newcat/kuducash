//! The server's settings (ADR 0007, NFR-SECURITY UX notes).

use std::collections::HashMap;
use std::net::SocketAddr;

use kuducash_server::config::Config;

fn load(file: &str, env: &[(&str, &str)]) -> Result<Config, String> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("kuducash.toml");
    std::fs::write(&path, file).unwrap();
    let env: HashMap<String, String> = env
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    Config::load(Some(&path), &|k| env.get(k).cloned()).map_err(|e| e.to_string())
}

#[test]
fn defaults() {
    let c = load("", &[]).unwrap();
    assert_eq!(c.listen, "127.0.0.1:7342".parse::<SocketAddr>().unwrap());
    assert_eq!(c.idle_timeout_minutes, 15);
    assert_eq!(c.session_max_hours, 1);
    assert!(c.show_book_list);
    assert!(!c.allow_insecure_http);
    assert!(c.trusted_proxies.is_empty());
    assert_eq!(c.public_origin, None);
    assert_eq!(c.ui_folder, None);
}

#[test]
fn file_values_are_read() {
    let c = load(
        "listen = \"0.0.0.0:8000\"\nbooks_folder = \"/srv/books\"\ntrusted_proxies = [\"10.0.0.5\"]\npublic_origin = \"https://books.example\"\nshow_book_list = false\n",
        &[],
    )
    .unwrap();
    assert_eq!(c.listen, "0.0.0.0:8000".parse::<SocketAddr>().unwrap());
    assert_eq!(c.books_folder, std::path::PathBuf::from("/srv/books"));
    assert_eq!(
        c.trusted_proxies,
        vec!["10.0.0.5".parse::<std::net::IpAddr>().unwrap()]
    );
    assert_eq!(c.public_origin.as_deref(), Some("https://books.example"));
    assert!(!c.show_book_list);
}

#[test]
fn env_overrides_file() {
    let c = load(
        "idle_timeout_minutes = 30",
        &[
            ("KUDUCASH_IDLE_TIMEOUT_MINUTES", "60"),
            ("KUDUCASH_TRUSTED_PROXIES", "10.0.0.5, ::1"),
            ("KUDUCASH_ALLOW_INSECURE_HTTP", "true"),
        ],
    )
    .unwrap();
    assert_eq!(c.idle_timeout_minutes, 60);
    assert_eq!(c.trusted_proxies.len(), 2);
    assert!(c.allow_insecure_http);
}

#[test]
fn out_of_range_names_the_key() {
    assert!(
        load("idle_timeout_minutes = 4", &[])
            .unwrap_err()
            .contains("idle_timeout_minutes")
    );
    assert!(
        load("idle_timeout_minutes = 241", &[])
            .unwrap_err()
            .contains("idle_timeout_minutes")
    );
    assert!(
        load("session_max_hours = 73", &[])
            .unwrap_err()
            .contains("session_max_hours")
    );
    assert!(
        load("session_max_hours = 0", &[])
            .unwrap_err()
            .contains("session_max_hours")
    );
    assert!(
        load("", &[("KUDUCASH_SHOW_BOOK_LIST", "maybe")])
            .unwrap_err()
            .contains("show_book_list")
    );
    assert!(
        load("unknown_key = 1", &[])
            .unwrap_err()
            .contains("unknown_key")
    );
}

#[test]
fn command_line_arguments_are_parsed() {
    use kuducash_server::config::CliArgs;
    let args = |a: &[&str]| CliArgs::parse(a.iter().map(|s| (*s).to_owned()));
    let c = args(&["--books-folder", "/srv/books", "--config=kuducash.toml"]).unwrap();
    assert_eq!(c.books_folder, Some("/srv/books".into()));
    assert_eq!(c.config, Some("kuducash.toml".into()));
    assert_eq!(
        args(&["--books-folder=/a=b"]).unwrap().books_folder,
        Some("/a=b".into())
    );
    assert_eq!(args(&[]).unwrap(), CliArgs::default());
    assert!(args(&["--books-folder"]).is_err());
    assert!(args(&["--books-folder="]).is_err());
    assert!(args(&["--bogus", "x"]).is_err());
}

#[test]
fn the_example_config_of_the_release_package_is_valid() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("kuducash.example.toml");
    let c = Config::load(Some(&path), &|_| None).unwrap();
    assert_eq!(c.listen, "127.0.0.1:7342".parse::<SocketAddr>().unwrap());
    assert_eq!(c.ui_folder, Some(std::path::PathBuf::from("ui")));
    assert!(!c.allow_insecure_http);
}
