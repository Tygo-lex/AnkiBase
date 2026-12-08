//! What only an AnkiBase server can do: passed on to it, or a clear 503 without one.

mod common;

use common::*;
use serde_json::{json, Value};

const SERVER_ONLY: &[(&str, &str)] = &[
    ("GET", "/api/ai/links"),
    ("PUT", "/api/ai/links/claude"),
    ("POST", "/api/ai/chat"),
    ("GET", "/api/studygo/search?q=nederlands"),
    ("GET", "/api/studygo/books/1"),
    ("GET", "/api/studygo/chapters/1"),
    ("POST", "/api/studygo/scrape"),
    ("GET", "/api/quizlet/search?q=frans"),
    ("POST", "/api/quizlet/migrate-to-anki"),
];

#[test]
fn server_only_routes_are_passed_on() {
    let tmp = temp_dir("server-routes");
    let server = FakeServer::start();
    let phone = app(&tmp, Some(&server.url));
    ok(&phone, "POST", "/api/auth/login", json!({"username": "alex", "password": "pw"}));

    assert_eq!(ok(&phone, "GET", "/api/ai/links", Value::Null), json!({"claude": true, "codex": false}));
    assert_eq!(ok(&phone, "GET", "/api/studygo/search?q=nederlands", Value::Null)["results"][0]["title"], "Nederlands");
    assert_eq!(ok(&phone, "GET", "/api/quizlet/search?q=frans", Value::Null)["results"][0]["id"], "5");
    assert_eq!(ok(&phone, "POST", "/api/quizlet/migrate-to-anki", Value::Null), json!({"migrated": [], "failed": []}));

    // The chat is a form that answers with a stream, and arrives event by event.
    let form = b"--b\r\nContent-Disposition: form-data; name=\"message\"\r\n\r\nmaak een deck\r\n--b--\r\n".to_vec();
    let chat = send(&phone, "POST", "/api/ai/chat", &[("content-type", "multipart/form-data; boundary=b")], form);
    assert_eq!((chat.status, chat.header("content-type")), (200, Some("text/event-stream")));
    assert_eq!(
        String::from_utf8_lossy(&chat.body),
        "data: {\"type\":\"text\",\"text\":\"Hal\"}\n\ndata: {\"type\":\"done\",\"conversation_id\":\"c1\"}\n\n"
    );
    // A chat can't be queued for later: offline it is a clear 503.
    server.set_down(true);
    let (status, error) = call(&phone, "POST", "/api/ai/chat", Value::Null);
    assert_eq!(status, 503);
    assert!(error["detail"].as_str().unwrap().contains("offline"));
    assert_eq!(phone_pending(&phone), 0);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn without_a_server_they_say_so() {
    let tmp = temp_dir("server-routes-alone");
    let phone = app(&tmp, None);
    for (method, target) in SERVER_ONLY {
        let (status, error) = call(&phone, method, target, Value::Null);
        assert_eq!(status, 503, "{method} {target}");
        assert!(error["detail"].as_str().unwrap().contains("AnkiBase server"), "{method} {target}: {error}");
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

fn phone_pending(app: &ankibase_engine::App) -> i64 {
    ok(app, "GET", "/api/app", Value::Null)["pending"].as_i64().unwrap()
}
