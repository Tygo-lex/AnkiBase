//! The profile's language: Dutch is a language, messages follow it, Anki's texts too.

mod common;

use ankibase_engine::messages::{self, Key};
use common::*;
use serde_json::{json, Value};

#[test]
fn dutch_is_a_language() {
    let tmp = temp_dir("language");
    let phone = app(&tmp, None);
    assert_eq!(ok(&phone, "POST", "/api/auth/change-language", json!({"language": "nl"}))["language"], "nl");
    assert_eq!(ok(&phone, "GET", "/api/auth/me", Value::Null)["language"], "nl");
    let (status, error) = call(&phone, "POST", "/api/auth/change-language", json!({"language": "xx"}));
    assert_eq!(status, 400);
    assert!(error["detail"].as_str().unwrap().contains("nl"), "{error}");

    // Still answers, in the language's messages (and Anki's own texts reopen in it).
    let (status, _) = call(&phone, "POST", "/api/story/generate", json!({}));
    assert_eq!(status, 503);
    add_cards(&phone, "Frans", &["chat"]);
    assert_eq!(ok(&phone, "POST", "/api/review/current", json!({"deck": "Frans"}))["counts"]["new"], 1);
    let (status, error) = call(&phone, "POST", "/api/review/current", json!({"deck": "Bestaat niet"}));
    assert_eq!(status, 404);
    assert!(error["detail"].as_str().unwrap().contains("Bestaat niet"));

    // It's remembered.
    assert_eq!(phone.with_engine(|engine| engine.language().to_string()).ok(), Some("nl".into()));
    drop(phone);
    let phone = ankibase_engine::App::start(ankibase_engine::Config {
        dir: tmp.clone(), web: None, pages: None, default_server: None,
        version: "0".into(), build: "0".into(), update_feed: None, bundle_id: None, media_token: None,
    });
    assert_eq!(ok(&phone, "GET", "/api/auth/me", Value::Null)["language"], "nl");
    assert_eq!(phone.language(), "nl");
    assert_eq!(phone.with_engine(|engine| engine.language().to_string()).ok(), Some("nl".into()));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_server_accounts_language_is_followed() {
    let tmp = temp_dir("language-server");
    let server = FakeServer::start();
    let phone = app(&tmp, Some(&server.url));
    ok(&phone, "POST", "/api/auth/login", json!({"username": "alex", "password": "pw"}));
    assert_eq!(phone.language(), "en");
    // The account says Dutch (the stand-in server's user does): the phone follows.
    ok(&phone, "GET", "/api/auth/check", Value::Null);
    assert_eq!(phone.language(), "nl");
    assert_eq!(phone.with_engine(|engine| engine.language().to_string()).ok(), Some("nl".into()));
    // Changing it on the server counts too, and so does it after a restart.
    ok(&phone, "POST", "/api/auth/change-language", json!({"language": "de"}));
    assert_eq!(phone.language(), "de");
    drop(phone);
    let phone = ankibase_engine::App::start(ankibase_engine::Config {
        dir: tmp.clone(), web: None, pages: None, default_server: Some(server.url.clone()),
        version: "0".into(), build: "0".into(), update_feed: None, bundle_id: None, media_token: None,
    });
    assert_eq!(phone.language(), "de");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn messages_fill_in_their_arguments() {
    assert_eq!(messages::text("en", Key::DeckRenamed, &["Frans"]), "Renamed deck to: Frans");
    assert_eq!(messages::text("en", Key::Imported, &["a.apkg", "3", "1"]), "Imported a.apkg: 3 new notes, 1 updated");
    // Unknown languages are English; Dutch has an entry for every key (still to be translated).
    assert_eq!(messages::text("xx", Key::NotFound, &[]), "Not found");
    assert_eq!(messages::text("nl-NL", Key::DeckRenamed, &["Frans"]).contains("Frans"), true);
    assert_eq!(messages::supported("nl_BE"), "nl");
    assert_eq!(messages::supported("tlh"), "en");
}
