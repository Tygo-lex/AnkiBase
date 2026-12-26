//! Quizlet modes on Anki decks, on the phone: the anchor, the cards read live from the
//! collection, and the progress kept on the phone, with and without a server.

mod common;

use common::*;
use serde_json::{json, Value};

#[test]
fn anki_deck_as_a_quizlet_set() {
    let tmp = temp_dir("anchors");
    let phone = app(&tmp, None);
    add_cards(&phone, "Frans::Woorden", &["chat", "chien", "oiseau"]);
    let decks = ok(&phone, "GET", "/api/decks", Value::Null);
    let deck_id = decks["decks"]["Frans::Woorden"].as_i64().unwrap();

    // On, as on the server; the setting is the phone's own.
    assert_eq!(ok(&phone, "GET", "/api/settings/quizlet-on-anki", Value::Null)["enabled"], true);
    ok(&phone, "PUT", "/api/settings/quizlet-on-anki", json!({"enabled": false}));
    assert_eq!(ok(&phone, "GET", "/api/settings/quizlet-on-anki", Value::Null)["enabled"], false);
    ok(&phone, "PUT", "/api/settings/quizlet-on-anki", json!({"enabled": true}));
    assert_eq!(call(&phone, "PUT", "/api/settings/quizlet-on-anki", json!({})).0, 422);

    // The anchor is the deck id with a minus sign; unknown decks are refused.
    let anchor = ok(&phone, "POST", &format!("/api/anki-study/{deck_id}"), Value::Null)["quizlet_deck_id"].as_i64().unwrap();
    assert_eq!(anchor, -deck_id);
    assert_eq!(call(&phone, "POST", "/api/anki-study/12345", Value::Null).0, 404);

    // The cards come live from the deck: first two fields as text, the picture as a media link.
    let set = ok(&phone, "GET", &format!("/api/quizlet/decks/{anchor}"), Value::Null);
    assert_eq!((set["id"].clone(), set["title"].clone(), set["card_count"].clone()), (json!(anchor), json!("Frans::Woorden"), json!(3)));
    assert_eq!(set["url"], format!("anki:{deck_id}"));
    let first = &set["cards"][0];
    assert_eq!((first["front"].clone(), first["back"].clone()), (json!("chat"), json!("back of chat")));
    assert_eq!(first["image"], "/api/media-file/pic.png?t=local");
    assert_eq!(first["position"], 0);
    let card = first["id"].as_i64().unwrap();
    assert_eq!(send(&phone, "GET", "/api/media-file/pic.png", &[], Vec::new()).status, 200);
    ok(&phone, "POST", "/api/notes/basic?deck=Frans%3A%3AWoorden", json!({"front": "souris", "back": "muis"}));
    assert_eq!(ok(&phone, "GET", &format!("/api/quizlet/decks/{anchor}"), Value::Null)["card_count"], 4);

    // Stars, answers, saved games and sessions are kept for the anchor.
    let base = format!("/api/quizlet/decks/{anchor}");
    assert_eq!(ok(&phone, "POST", &format!("{base}/favorites/{card}"), Value::Null)["favorited"], true);
    assert_eq!(ok(&phone, "GET", &format!("{base}/favorites"), Value::Null)["card_ids"], json!([card]));
    ok(&phone, "POST", &format!("{base}/review"), json!({"card_id": card, "ease": 1}));
    ok(&phone, "POST", &format!("{base}/review"), json!({"card_id": card, "ease": 2}));
    assert_eq!(ok(&phone, "GET", &format!("{base}/stats"), Value::Null)["studied_today"], 2);
    assert_eq!(call(&phone, "POST", &format!("{base}/review"), json!({"card_id": card})).0, 422);
    assert!(ok(&phone, "GET", &format!("{base}/state/match"), Value::Null)["state"].is_null());
    ok(&phone, "PUT", &format!("{base}/state/match"), json!({"state": {"round": 2}}));
    assert_eq!(ok(&phone, "GET", &format!("{base}/state/match"), Value::Null)["state"], json!({"round": 2}));
    assert_eq!(call(&phone, "GET", &format!("{base}/state/learn"), Value::Null).0, 400);
    ok(&phone, "PUT", &format!("/api/sessions/quizlet-learn/{anchor}"), json!({
        "title": "Frans::Woorden", "progress_done": 1, "progress_total": 4,
        "state": {"terms": {card.to_string(): {"level": 2}}},
    }));
    assert_eq!(ok(&phone, "GET", &format!("/api/sessions/quizlet-learn/{anchor}"), Value::Null)["session"]["progress_done"], 1);

    // For stories: Learn's levels stand in for card states, stars and misses come along.
    let words = ok(&phone, "GET", &format!("{base}/words?side=term"), Value::Null);
    assert_eq!(words["words"], json!(["chat", "chien", "oiseau", "souris"]));
    assert_eq!(words["categories"]["chat"], "young");
    assert_eq!(words["category_counts"], json!({"new": 3, "young": 1}));
    assert_eq!((words["starred"].clone(), words["missed"].clone()), (json!(["chat"]), json!({"chat": 1})));
    assert_eq!(words["word_data"]["chat"]["fields"]["Definition"], "back of chat");
    let by_definition = ok(&phone, "GET", &format!("{base}/words?side=definition"), Value::Null);
    assert_eq!(by_definition["words"][0], "back of chat");
    assert_eq!(by_definition["field_used"], "Definition");

    // Editing a plain card writes the note; one with a picture is left to the deck maker.
    let souris = ok(&phone, "GET", &base, Value::Null)["cards"][3]["id"].as_i64().unwrap();
    ok(&phone, "PATCH", &format!("{base}/cards/{souris}"), json!({"front": "la souris", "back": "de muis", "image": null}));
    let edited = ok(&phone, "GET", &base, Value::Null);
    assert_eq!(edited["cards"][3]["front"], "la souris");
    let (status, _) = call(&phone, "PATCH", &format!("{base}/cards/{card}"), json!({"front": "x", "back": "y"}));
    assert_eq!(status, 409);
    assert_eq!(call(&phone, "PATCH", &format!("{base}/cards/1"), json!({"front": "x", "back": "y"})).0, 404);

    // Practising is no Anki review: nothing answered, the deck is as new as before.
    let decks = ok(&phone, "GET", "/api/decks", Value::Null);
    assert_eq!(decks["stats"][deck_id.to_string()]["new_count"], 4);
    assert_eq!(ok(&phone, "GET", "/api/stats/reviews?source=anki", Value::Null)["today"], 0);

    // It all survives a restart of the app, and goes with the set.
    drop(phone);
    let phone = app(&tmp, None);
    assert_eq!(ok(&phone, "GET", &format!("{base}/favorites"), Value::Null)["card_ids"], json!([card]));
    assert_eq!(ok(&phone, "GET", &format!("{base}/stats"), Value::Null)["studied_today"], 2);
    assert_eq!(ok(&phone, "GET", &format!("{base}/state/match"), Value::Null)["state"], json!({"round": 2}));
    ok(&phone, "DELETE", &base, Value::Null);
    assert_eq!(ok(&phone, "GET", &format!("{base}/favorites"), Value::Null)["card_ids"], json!([]));
    assert!(ok(&phone, "GET", &format!("/api/sessions/quizlet-learn/{anchor}"), Value::Null)["session"].is_null());
    assert_eq!(call(&phone, "PATCH", &base, json!({"title": "x"})).0, 400);
    // A deck that's gone isn't there to practise.
    ok(&phone, "POST", "/api/decks/delete", json!({"deck_name": "Frans"}));
    assert_eq!(call(&phone, "GET", &base, Value::Null).0, 404);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn anchors_stay_on_the_phone_while_real_quizlet_sets_go_to_the_server() {
    let tmp = temp_dir("anchors-server");
    let server = FakeServer::start();
    let phone = app(&tmp, Some(&server.url));
    ok(&phone, "POST", "/api/auth/login", json!({"username": "alex", "password": "pw"}));
    add_cards(&phone, "Latijn", &["aqua", "ignis"]);
    let deck_id = ok(&phone, "GET", "/api/decks", Value::Null)["decks"]["Latijn"].as_i64().unwrap();
    let anchor = ok(&phone, "POST", &format!("/api/anki-study/{deck_id}"), Value::Null)["quizlet_deck_id"].as_i64().unwrap();
    let base = format!("/api/quizlet/decks/{anchor}");
    let card = ok(&phone, "GET", &base, Value::Null)["cards"][0]["id"].as_i64().unwrap();
    ok(&phone, "POST", &format!("{base}/favorites/{card}"), Value::Null);
    ok(&phone, "PUT", &format!("{base}/state/blast"), json!({"state": {"score": 3}}));
    ok(&phone, "POST", &format!("{base}/review"), json!({"card_id": card, "ease": 2}));
    ok(&phone, "PUT", &format!("/api/sessions/quizlet-flashcards/{anchor}"), json!({"title": "Latijn"}));
    ok(&phone, "GET", "/api/settings/quizlet-on-anki", Value::Null);
    ok(&phone, "PUT", "/api/settings/quizlet-on-anki", json!({"enabled": true}));
    let anchor_seen = server.seen().iter().any(|s| s.target.contains("quizlet/decks/-") || s.target.contains("anki-study") || s.target.contains("quizlet-on-anki") || s.target.contains(&anchor.to_string()));
    assert!(!anchor_seen, "{:?}", server.seen());

    // A real Quizlet set (a positive id) is the server's, as before.
    assert_eq!(ok(&phone, "GET", "/api/quizlet/decks/7/favorites", Value::Null)["card_ids"], json!([]));
    assert!(server.seen().iter().any(|s| s.target == "/api/quizlet/decks/7/favorites"));

    // The server is gone: the anchor still works.
    server.set_down(true);
    assert_eq!(ok(&phone, "GET", &format!("{base}/favorites"), Value::Null)["card_ids"], json!([card]));
    assert_eq!(ok(&phone, "GET", &format!("{base}/state/blast"), Value::Null)["state"], json!({"score": 3}));
    assert_eq!(phone_pending(&phone), 0, "nothing of an anchor waits for the server");
    let _ = std::fs::remove_dir_all(&tmp);
}

fn phone_pending(app: &ankibase_engine::App) -> i64 {
    ok(app, "GET", "/api/app", Value::Null)["pending"].as_i64().unwrap()
}

#[test]
fn choosing_the_fields_of_an_anki_deck() {
    let tmp = temp_dir("anchor-fields");
    let phone = app(&tmp, None);
    add_notes_of_type(&phone, "Chinees::HSK1", "Chinees", &["Voorkant", "Pinyin", "Betekenis"], "{{Voorkant}}", "{{Betekenis}}", &[
        &["<b>你好</b>", "nǐ&nbsp;hǎo[sound:a.mp3]", "hallo<br>dag"],
        &["谢谢", "", "dank je <img src=\"x.png\">"],
        &["", "", "geen voorkant"],
    ]);
    add_notes_of_type(&phone, "Chinees", "Zinnen", &["Zin", "Betekenis", "Extra"], "{{Zin}}", "{{Betekenis}}", &[&["我爱你", "ik hou van jou", ""]]);
    let deck_id = ok(&phone, "GET", "/api/decks", Value::Null)["decks"]["Chinees"].as_i64().unwrap();
    let fields_url = format!("/api/anki-study/{deck_id}/fields");
    let anchor = ok(&phone, "POST", &format!("/api/anki-study/{deck_id}"), Value::Null)["quizlet_deck_id"].as_i64().unwrap();
    let base = format!("/api/quizlet/decks/{anchor}");

    // Most-used note type first, no duplicates; the default is its first two fields.
    let default = ok(&phone, "GET", &fields_url, Value::Null);
    assert_eq!(default["fields"], json!(["Voorkant", "Pinyin", "Betekenis", "Zin", "Extra"]));
    assert_eq!((default["front"].clone(), default["back"].clone()), (json!(["Voorkant"]), json!(["Pinyin"])));
    assert_eq!(call(&phone, "GET", "/api/anki-study/12345/fields", Value::Null).0, 404);
    let cards = ok(&phone, "GET", &base, Value::Null);
    assert_eq!(cards["card_count"], 2, "the default is still the first two fields of every note");
    let note = cards["cards"][0]["id"].as_i64().unwrap();

    // Refused: an empty side, an unknown field, no lists.
    for body in [json!({"front": [], "back": ["Pinyin"]}), json!({"front": ["Voorkant"], "back": ["Nope"]}), json!({"front": "Voorkant"})] {
        assert_eq!(call(&phone, "PUT", &fields_url, body).0, 400);
    }
    assert_eq!(ok(&phone, "GET", &fields_url, Value::Null), default);

    // Term = Voorkant + Pinyin, definition = Betekenis (and Extra, which only some notes have).
    let chosen = ok(&phone, "PUT", &fields_url, json!({"front": ["Voorkant", "Pinyin", "Zin"], "back": ["Betekenis", "Extra"]}));
    assert_eq!((chosen["front"].clone(), chosen["back"].clone()), (json!(["Voorkant", "Pinyin", "Zin"]), json!(["Betekenis", "Extra"])));
    assert_eq!(chosen["fields"], default["fields"]);
    assert_eq!(ok(&phone, "GET", &fields_url, Value::Null), chosen);
    let cards = ok(&phone, "GET", &base, Value::Null);
    let list = cards["cards"].as_array().unwrap();
    assert_eq!(list.len(), 3, "the note without a term is skipped");
    assert_eq!((list[0]["front"].clone(), list[0]["back"].clone()), (json!("你好 · nǐ hǎo"), json!("hallo dag")));
    assert_eq!(list[0]["id"], note, "card ids stay note ids");
    assert_eq!((list[1]["front"].clone(), list[1]["back"].clone()), (json!("谢谢"), json!("dank je")));
    assert_eq!(list[1]["image"], "/api/media-file/x.png?t=local");
    assert_eq!((list[2]["front"].clone(), list[2]["back"].clone()), (json!("我爱你"), json!("ik hou van jou")));
    assert_eq!(cards["card_count"], 3);

    // Progress is per note, so it survives a change of fields; editing waits for the default.
    let progress = format!("{base}/favorites/{note}");
    ok(&phone, "POST", &progress, Value::Null);
    ok(&phone, "POST", &format!("{base}/review"), json!({"card_id": note, "ease": 1}));
    assert_eq!(call(&phone, "PATCH", &format!("{base}/cards/{note}"), json!({"front": "x", "back": "y"})).0, 409);
    ok(&phone, "PUT", &fields_url, json!({"front": ["Voorkant"], "back": ["Betekenis"]}));
    assert_eq!(ok(&phone, "GET", &format!("{base}/favorites"), Value::Null)["card_ids"], json!([note]));
    assert_eq!(ok(&phone, "GET", &format!("{base}/stats"), Value::Null)["studied_today"], 1);

    // The choice is the phone's: it survives a restart, and deleting the set's progress.
    ok(&phone, "PUT", &fields_url, json!({"front": ["Betekenis"], "back": ["Voorkant"]}));
    drop(phone);
    let phone = app(&tmp, None);
    assert_eq!(ok(&phone, "GET", &fields_url, Value::Null)["front"], json!(["Betekenis"]));
    assert_eq!(ok(&phone, "GET", &base, Value::Null)["cards"][0]["front"], "hallo dag");
    ok(&phone, "DELETE", &base, Value::Null);
    assert_eq!(ok(&phone, "GET", &base, Value::Null)["cards"][0]["front"], "hallo dag");
    assert_eq!(ok(&phone, "GET", &format!("{base}/favorites"), Value::Null)["card_ids"], json!([]));
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Make the cards of these notes (by front) review cards, or suspended.
fn age_cards(app: &ankibase_engine::App, deck: &str, fronts: &[&str], suspend: bool) {
    app.with_engine(|engine| {
        let col = engine.col().unwrap();
        for front in fronts {
            let ids = col.search_cards(format!("\"deck:{deck}\" \"Front:{front}\"").as_str(), anki::search::SortMode::NoOrder).unwrap();
            if suspend {
                col.bury_or_suspend_cards(&ids, anki_proto::scheduler::bury_or_suspend_cards_request::Mode::Suspend).unwrap();
            } else {
                col.set_due_date(&ids, "3", None).unwrap();
            }
        }
    })
    .unwrap_or_else(|_| panic!("no engine"));
}

#[test]
fn only_learned_cards_and_the_speech_language_of_each_side() {
    let tmp = temp_dir("anchor-learned");
    let phone = app(&tmp, None);
    let notes: Vec<Vec<String>> = (1..=6).map(|i| vec![format!("w{i}"), format!("t{i}")]).collect();
    let rows: Vec<Vec<&str>> = notes.iter().map(|n| n.iter().map(String::as_str).collect()).collect();
    let rows: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
    add_notes_of_type(&phone, "Taal", "Spraak", &["Front", "Back"],
        "{{tts zh_CN voices=Apple_Tingting speed=0.8:Front}}{{Front}}", "{{FrontSide}}{{tts nl_NL:text:Back}}", &rows);
    let deck_id = ok(&phone, "GET", "/api/decks", Value::Null)["decks"]["Taal"].as_i64().unwrap();
    let fields_url = format!("/api/anki-study/{deck_id}/fields");
    let anchor = ok(&phone, "POST", &format!("/api/anki-study/{deck_id}"), Value::Null)["quizlet_deck_id"].as_i64().unwrap();
    let base = format!("/api/quizlet/decks/{anchor}");
    let count = || ok(&phone, "GET", &base, Value::Null)["card_count"].clone();

    // Nothing learned yet: all notes, the filter is on but not applied. Languages come from the templates.
    let fresh = ok(&phone, "GET", &fields_url, Value::Null);
    assert_eq!((fresh["learned_only"].clone(), fresh["learned"].clone(), fresh["total"].clone(), fresh["filtered"].clone()),
               (json!(true), json!(0), json!(6), json!(false)));
    assert_eq!((fresh["front_lang"].clone(), fresh["back_lang"].clone()), (json!("zh_CN"), json!("nl_NL")));
    assert_eq!(count(), 6);

    // Three learned, one suspended: fewer than four learned, so every note.
    age_cards(&phone, "Taal", &["w1", "w2", "w3"], false);
    age_cards(&phone, "Taal", &["w4"], true);
    let few = ok(&phone, "GET", &fields_url, Value::Null);
    assert_eq!((few["learned"].clone(), few["total"].clone(), few["filtered"].clone()), (json!(3), json!(6), json!(false)));
    assert_eq!(count(), 6);

    // A fourth learned note switches the filter on, for the cards and every route that reads them.
    age_cards(&phone, "Taal", &["w5"], false);
    let many = ok(&phone, "GET", &fields_url, Value::Null);
    assert_eq!((many["learned"].clone(), many["filtered"].clone()), (json!(4), json!(true)));
    let set = ok(&phone, "GET", &base, Value::Null);
    let fronts: Vec<&str> = set["cards"].as_array().unwrap().iter().map(|c| c["front"].as_str().unwrap()).collect();
    assert_eq!(fronts, ["w1", "w2", "w3", "w5"], "the suspended and the new note are left out");
    let words = ok(&phone, "GET", &format!("{base}/words?side=term"), Value::Null);
    assert_eq!(words["words"], json!(["w1", "w2", "w3", "w5"]));

    // Progress stays when the setting changes; fields stay when only learned_only is sent.
    let card = set["cards"][0]["id"].as_i64().unwrap();
    ok(&phone, "POST", &format!("{base}/favorites/{card}"), Value::Null);
    let off = ok(&phone, "PUT", &fields_url, json!({"learned_only": false}));
    assert_eq!((off["learned_only"].clone(), off["filtered"].clone(), off["learned"].clone(), off["total"].clone()),
               (json!(false), json!(false), json!(4), json!(6)));
    assert_eq!((off["front"].clone(), off["back"].clone()), (json!(["Front"]), json!(["Back"])));
    assert_eq!(ok(&phone, "GET", &fields_url, Value::Null), off);
    assert_eq!(count(), 6);
    assert_eq!(ok(&phone, "GET", &format!("{base}/favorites"), Value::Null)["card_ids"], json!([card]));
    assert_eq!(call(&phone, "PUT", &fields_url, json!({"learned_only": "yes"})).0, 400);

    // Choosing fields keeps the setting; the languages follow the chosen fields.
    ok(&phone, "PUT", &fields_url, json!({"learned_only": true}));
    let swapped = ok(&phone, "PUT", &fields_url, json!({"front": ["Back"], "back": ["Front"]}));
    assert_eq!((swapped["learned_only"].clone(), swapped["filtered"].clone()), (json!(true), json!(true)));
    assert_eq!((swapped["front_lang"].clone(), swapped["back_lang"].clone()), (json!("nl_NL"), json!("zh_CN")));
    assert_eq!(count(), 4);
    assert_eq!(call(&phone, "PUT", &fields_url, json!({"front": ["Nope"], "back": ["Front"]})).0, 400);

    // It survives a restart; a file saved before the setting existed means on.
    drop(phone);
    let phone = app(&tmp, None);
    assert_eq!(ok(&phone, "GET", &fields_url, Value::Null)["learned_only"], true);
    let _ = std::fs::remove_dir_all(&tmp);
}
