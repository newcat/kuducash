//! The server answers on a real socket.

use std::sync::Arc;

use kuducash_app::SystemClock;
use kuducash_server::{AppState, config::Config, serve};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test]
async fn serves_on_a_real_socket() {
    let books = tempfile::tempdir().unwrap();
    let mut c = Config::load(None, &|_| None).unwrap();
    c.books_folder = books.path().to_owned();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(serve(listener, AppState::new(c, Arc::new(SystemClock))));

    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let body = "{}";
    let request = format!(
        "POST /api/v1/server_info HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nContent-Type: application/json\r\nX-KuduCash-Request: 1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.contains("show_book_list"), "{response}");
}
