//! Stopping on a signal closes every open book (DOM-BOOK rule 23). No test here measures
//! time (NFR-PERFORMANCE 4.1): the grace period is either never reached or zero.

use crate::common;

use std::path::Path;
use std::sync::{Arc, Barrier};

use common::{TestApp, config, encrypted_book, recovery};
use kuducash_server::serve_until;
use kuducash_server::shutdown::Stopped;
use tokio::sync::oneshot;

/// The book's `clean_close` flag, read with its recovery key.
fn clean_close(path: &Path, recovery_key: &str) -> i64 {
    let key = kuducash_app::recovery_key::parse(recovery_key).unwrap();
    let hex: String = key.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{hex}'\";"))
        .unwrap();
    conn.query_row("SELECT clean_close FROM book_meta WHERE id = 1", [], |r| {
        r.get(0)
    })
    .unwrap()
}

#[cfg(unix)]
#[test]
fn dom_book_ac18_sigterm_closes_the_open_book_and_exits() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::process::{Command, Stdio};

    let dir = tempfile::tempdir().unwrap();
    let key = encrypted_book(dir.path(), "home.kuducash", "Home");
    let mut child = Command::new(env!("CARGO_BIN_EXE_kuducash-server"))
        .arg("--books-folder")
        .arg(dir.path())
        .env("KUDUCASH_LISTEN", "127.0.0.1:0")
        .env_remove("KUDUCASH_CONFIG")
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    // The start line says where the server listens.
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let addr = loop {
        let line = lines.next().expect("the server started").unwrap();
        let entry: serde_json::Value = serde_json::from_str(&line).unwrap();
        if entry["fields"]["message"] == "kuducash-server started" {
            break entry["fields"]["listen"].as_str().unwrap().to_owned();
        }
    };
    // Keep reading the log, so the server never blocks on a full pipe.
    let log = std::thread::spawn(move || lines.map_while(Result::ok).collect::<Vec<_>>());

    let body = recovery("home.kuducash", &key).to_string();
    let mut stream = std::net::TcpStream::connect(&addr).unwrap();
    write!(
        stream,
        "POST /api/v1/unlock HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nContent-Type: application/json\r\nX-KuduCash-Request: 1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.contains("\"unlocked\""), "{response}");
    let wal = dir.path().join("home.kuducash-wal");
    assert!(wal.exists(), "the book is open");
    assert_eq!(
        clean_close_while_open(&dir.path().join("home.kuducash")),
        None
    );

    rustix::process::kill_process(
        rustix::process::Pid::from_child(&child),
        rustix::process::Signal::TERM,
    )
    .unwrap();
    let status = child.wait().unwrap();
    let log = log.join().unwrap();
    assert!(status.success(), "{status}: {log:?}");
    assert!(
        !wal.exists(),
        "the write-ahead log was checkpointed and removed"
    );
    assert_eq!(clean_close(&dir.path().join("home.kuducash"), &key), 1);
}

/// While the server holds the book, its exclusive lock keeps everyone else out.
fn clean_close_while_open(path: &Path) -> Option<i64> {
    let conn = rusqlite::Connection::open(path).ok()?;
    conn.query_row("SELECT clean_close FROM book_meta WHERE id = 1", [], |r| {
        r.get(0)
    })
    .ok()
}

#[tokio::test]
async fn a_stop_signal_closes_every_open_book() {
    let dir = tempfile::tempdir().unwrap();
    let key = encrypted_book(dir.path(), "home.kuducash", "Home");
    let app = TestApp::new(config(dir.path()));
    app.unlock("home.kuducash", &key).await;
    assert!(app.state.library.is_open(&dir.path().join("home.kuducash")));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let serving = tokio::spawn(serve_until(
        listener,
        app.state.clone(),
        async move {
            let _ = stopped.await;
        },
        kuducash_server::shutdown::GRACE,
    ));
    stop.send(()).unwrap();
    assert_eq!(serving.await.unwrap().unwrap(), Stopped::Clean);
    assert!(!app.state.library.is_open(&dir.path().join("home.kuducash")));
    assert!(!dir.path().join("home.kuducash-wal").exists());
    assert_eq!(clean_close(&dir.path().join("home.kuducash"), &key), 1);
}

#[tokio::test]
async fn a_command_running_past_the_grace_period_keeps_its_book_open() {
    let dir = tempfile::tempdir().unwrap();
    let key = encrypted_book(dir.path(), "home.kuducash", "Home");
    let app = TestApp::new(config(dir.path()));
    let cookie = app.unlock("home.kuducash", &key).await;
    assert!(!cookie.is_empty());

    // A command that runs until the test lets it finish.
    let handle = app
        .state
        .library
        .open(
            &dir.path().join("home.kuducash"),
            Some(kuducash_app::secret::BookKey::Raw(
                kuducash_app::recovery_key::parse(&key).unwrap(),
            )),
        )
        .unwrap();
    let kuducash_app::open::OpenOutcome::Opened(handle) = handle else {
        panic!("expected the open book");
    };
    let (started, finish) = (Arc::new(Barrier::new(2)), Arc::new(Barrier::new(2)));
    let command = {
        let (state, started, finish) = (app.state.clone(), started.clone(), finish.clone());
        std::thread::spawn(move || {
            state.library.with_session(&handle, |_| {
                started.wait();
                finish.wait();
            })
        })
    };
    started.wait();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stopped = serve_until(
        listener,
        app.state.clone(),
        async {},
        std::time::Duration::ZERO,
    )
    .await
    .unwrap();
    assert_eq!(stopped, Stopped::Unclean);
    assert!(dir.path().join("home.kuducash-wal").exists(), "not closed");
    finish.wait();
    command.join().unwrap().unwrap();
}
