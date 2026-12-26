//! The deck maker on the phone: simple and advanced editing of the phone's own notes.

mod common;

use common::*;
use serde_json::{json, Value};

const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

fn deck(app: &ankibase_engine::App, name: &str) -> Value {
    ok(app, "GET", &format!("/api/maker/decks/{}", name.replace(' ', "%20").replace(':', "%3A")), Value::Null)
}

fn card_ids(app: &ankibase_engine::App, deck: &str) -> Vec<i64> {
    app.with_engine(|engine| {
        let col = engine.col().unwrap();
        let mut ids: Vec<i64> =
            col.search_cards(format!("\"deck:{deck}\"").as_str(), anki::search::SortMode::NoOrder).unwrap().iter().map(|c| c.0).collect();
        ids.sort();
        ids
    })
    .unwrap_or_else(|_| panic!("no engine"))
}

#[test]
fn simple_editor_makes_and_edits_notes() {
    let tmp = temp_dir("maker-simple");
    let phone = app(&tmp, None);

    // Note types and their fields, for the advanced editor.
    let models = ok(&phone, "GET", "/api/maker/models", Value::Null);
    assert_eq!(models["Basic"], json!(["Front", "Back"]));
    assert_eq!(models["Basic (and reversed card)"], json!(["Front", "Back"]));
    assert_eq!(models["Cloze"], json!(["Text", "Back Extra"]));

    // A new deck from two rows, one with a picture.
    let saved = ok(&phone, "POST", "/api/maker/decks/Spaans%3A%3AWoorden/simple", json!({
        "rows": [
            {"term": "gato", "definition": "kat"},
            {"term": "perro", "definition": "hond", "definition_image": PNG},
        ],
    }));
    let ids: Vec<i64> = serde_json::from_value(saved["note_ids"].clone()).unwrap();
    assert_eq!(ids.len(), 2);
    let made = deck(&phone, "Spaans::Woorden");
    assert_eq!(made["deck"], "Spaans::Woorden");
    assert_eq!(made["notes"][0]["note_id"], ids[0]);
    assert_eq!(made["notes"][0]["model"], "AnkiBase (-/-)");
    assert_eq!(made["notes"][0]["fields"], json!({"Front": "gato", "Back": "kat"}));
    assert_eq!(made["notes"][0]["simple"], true);
    let back = made["notes"][1]["fields"]["Back"].as_str().unwrap().to_string();
    let file = back.strip_prefix("hond<img src=\"").and_then(|r| r.strip_suffix("\">")).expect("an image in Back").to_string();
    assert!(file.starts_with("ankibase_") && file.ends_with(".png"), "{file}");
    assert_eq!(send(&phone, "GET", &format!("/api/media-file/{file}"), &[], Vec::new()).status, 200);
    let cards = card_ids(&phone, "Spaans");
    assert_eq!(cards.len(), 2);

    // Editing keeps the notes (and so their cards and scheduling); rows can be added and deleted.
    let again = ok(&phone, "POST", "/api/maker/decks/Spaans%3A%3AWoorden/simple", json!({
        "rows": [
            {"note_id": ids[0], "term": "el gato", "definition": "de kat"},
            {"term": "pájaro", "definition": "vogel"},
        ],
        "deleted": [ids[1], 4242],
    }));
    let new_ids: Vec<i64> = serde_json::from_value(again["note_ids"].clone()).unwrap();
    assert_eq!(new_ids[0], ids[0]);
    let edited = deck(&phone, "Spaans::Woorden");
    assert_eq!(edited["notes"].as_array().unwrap().len(), 2);
    assert_eq!(edited["notes"][0]["fields"]["Front"], "el gato");
    assert_eq!(edited["notes"][1]["fields"]["Front"], "pájaro");
    let cards_after = card_ids(&phone, "Spaans");
    assert_eq!(cards_after.len(), 2);
    assert!(cards_after.contains(&cards[0]), "the edited note kept its card");
    assert!(!cards_after.contains(&cards[1]), "the deleted note's card is gone");

    // "Both ways" uses the reversed note type: two cards per note.
    ok(&phone, "POST", "/api/maker/decks/Frans/simple", json!({"rows": [{"term": "chat", "definition": "kat"}], "reverse": true}));
    assert_eq!(deck(&phone, "Frans")["notes"][0]["model"], "AnkiBase (-/-) omgekeerd");
    assert_eq!(card_ids(&phone, "Frans").len(), 2);

    // An empty term is refused by Anki.
    let (status, error) = call(&phone, "POST", "/api/maker/decks/Frans/simple", json!({"rows": [{"term": "", "definition": "x"}]}));
    assert_eq!(status, 502, "{error}");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn advanced_editor_adds_and_updates_notes_of_any_type() {
    let tmp = temp_dir("maker-advanced");
    let phone = app(&tmp, None);

    let note = ok(&phone, "POST", "/api/maker/notes", json!({
        "deck": "Biologie", "model": "Cloze", "fields": {"Text": "De {{c1::cel}} is klein", "Nope": "x"}, "tags": ["les1"],
    }));
    let id = note["note_id"].as_i64().unwrap();
    let found = deck(&phone, "Biologie");
    assert_eq!(found["notes"][0]["model"], "Cloze");
    assert_eq!(found["notes"][0]["simple"], false, "cloze notes are for the advanced editor");
    assert_eq!(found["notes"][0]["tags"], json!(["les1"]));
    let cards = card_ids(&phone, "Biologie");

    // The same first field again in the same note type is a duplicate; an unknown note type is refused.
    let (status, _) = call(&phone, "POST", "/api/maker/notes", json!({"deck": "Biologie", "model": "Cloze", "fields": {"Text": "De {{c1::cel}} is klein"}}));
    assert_eq!(status, 502);
    let (status, _) = call(&phone, "POST", "/api/maker/notes", json!({"deck": "Biologie", "model": "Bestaat niet", "fields": {}}));
    assert_eq!(status, 502);
    let (status, _) = call(&phone, "POST", "/api/maker/notes", json!({"deck": "Biologie", "model": "Cloze", "fields": {"Text": "zonder gat"}}));
    assert_eq!(status, 502);

    // Updating changes the note in place.
    let updated = ok(&phone, "PUT", &format!("/api/maker/notes/{id}"), json!({
        "fields": {"Text": "De {{c1::cel}} is {{c2::heel}} klein", "Back Extra": "uitleg"}, "tags": ["les2", "toets"],
    }));
    assert_eq!(updated["note_id"], id);
    let found = deck(&phone, "Biologie");
    assert_eq!(found["notes"].as_array().unwrap().len(), 1);
    assert_eq!(found["notes"][0]["note_id"], id);
    assert_eq!(found["notes"][0]["fields"]["Back Extra"], "uitleg");
    assert_eq!(found["notes"][0]["tags"], json!(["les2", "toets"]));
    let after = card_ids(&phone, "Biologie");
    assert!(cards.iter().all(|c| after.contains(c)), "the new cloze added a card, the old ones stayed");
    assert_eq!(after.len(), 2);
    assert_eq!(call(&phone, "PUT", "/api/maker/notes/1", json!({"fields": {}, "tags": []})).0, 404);
    assert_eq!(call(&phone, "PUT", "/api/maker/notes/abc", json!({"fields": {}, "tags": []})).0, 400);

    // An unknown deck is simply empty.
    assert_eq!(deck(&phone, "Leeg")["notes"], json!([]));
    let _ = std::fs::remove_dir_all(&tmp);
}

/// The note type's name, templates (question, answer) and CSS.
fn notetype_of(app: &ankibase_engine::App, name: &str) -> (Vec<(String, String)>, String) {
    app.with_engine(|engine| {
        let nt = engine.col().unwrap().get_notetype_by_name(name).unwrap().unwrap_or_else(|| panic!("no note type {name}"));
        (nt.templates.iter().map(|t| (t.config.q_format.clone(), t.config.a_format.clone())).collect(), nt.config.css.clone())
    })
    .unwrap_or_else(|_| panic!("no engine"))
}

const CSS: &str = ".card {\n  font-family: system-ui, -apple-system, \"Segoe UI\", sans-serif;\n  font-size: 30px;\n  text-align: center;\n  line-height: 1.4;\n}\n.term {\n  font-size: 1.3em;\n}\n";

#[test]
fn simple_editor_uses_ankibase_note_types_with_a_pronunciation_language() {
    let tmp = temp_dir("maker-languages");
    let phone = app(&tmp, None);
    let url = "/api/maker/decks/Chinees/simple";

    // A new note gets the note type of the languages, with text-to-speech where there is a language.
    ok(&phone, "POST", url, json!({"rows": [{"term": "你好", "definition": "hallo"}], "languages": {"term": "zh_CN", "definition": null}}));
    let made = deck(&phone, "Chinees");
    assert_eq!(made["notes"][0]["model"], "AnkiBase (zh_CN/-)");
    assert_eq!(made["notes"][0]["simple"], true);
    assert_eq!(made["languages"], json!({"term": "zh_CN", "definition": null}));
    let (templates, css) = notetype_of(&phone, "AnkiBase (zh_CN/-)");
    assert_eq!(templates.len(), 1);
    assert_eq!(templates[0].0, "<div class=\"term\">{{Front}}</div>{{tts zh_CN:Front}}");
    assert_eq!(templates[0].1, "{{FrontSide}}\n\n<hr id=answer>\n\n<div class=\"definition\">{{Back}}</div>");
    assert_eq!(css, CSS);

    // Both ways, both languages; no languages at all.
    ok(&phone, "POST", "/api/maker/decks/Both/simple", json!({
        "rows": [{"term": "a", "definition": "b"}], "reverse": true, "languages": {"term": "zh_CN", "definition": "nl_NL"},
    }));
    assert_eq!(deck(&phone, "Both")["notes"][0]["model"], "AnkiBase (zh_CN/nl_NL) omgekeerd");
    assert_eq!(card_ids(&phone, "Both").len(), 2);
    let (templates, _) = notetype_of(&phone, "AnkiBase (zh_CN/nl_NL) omgekeerd");
    assert_eq!(templates[0].0, "<div class=\"term\">{{Front}}</div>{{tts zh_CN:Front}}");
    assert_eq!(templates[0].1, "{{FrontSide}}\n\n<hr id=answer>\n\n<div class=\"definition\">{{Back}}</div>{{tts nl_NL:Back}}");
    assert_eq!(templates[1].0, "<div class=\"definition\">{{Back}}</div>{{tts nl_NL:Back}}");
    assert_eq!(templates[1].1, "{{FrontSide}}\n\n<hr id=answer>\n\n<div class=\"term\">{{Front}}</div>{{tts zh_CN:Front}}");
    ok(&phone, "POST", "/api/maker/decks/Plain/simple", json!({"rows": [{"term": "a", "definition": "b"}]}));
    let plain = deck(&phone, "Plain");
    assert_eq!(plain["notes"][0]["model"], "AnkiBase (-/-)");
    assert_eq!(plain["languages"], json!({"term": null, "definition": null}));
    assert_eq!(deck(&phone, "Leeg")["languages"], json!({"term": null, "definition": null}));

    // An existing note type of that name is used as it is.
    ok(&phone, "POST", "/api/maker/decks/Plain/simple", json!({"rows": [{"term": "c", "definition": "d"}]}));
    assert_eq!(notetype_of(&phone, "AnkiBase (-/-)").0.len(), 1);

    // Bad codes are refused, and nothing is made.
    for languages in [json!({"term": "zh-CN"}), json!({"definition": "NL"}), json!({"term": "nl_nl"}), json!({"term": ""})] {
        let (status, _) = call(&phone, "POST", "/api/maker/decks/Bad/simple", json!({"rows": [{"term": "a", "definition": "b"}], "languages": languages}));
        assert_eq!(status, 400);
    }
    assert_eq!(deck(&phone, "Bad")["notes"], json!([]));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn saving_moves_basic_notes_to_the_ankibase_type_and_keeps_their_cards() {
    let tmp = temp_dir("maker-switch");
    let phone = app(&tmp, None);
    add_cards(&phone, "Oud", &["chat"]);
    ok(&phone, "POST", "/api/maker/notes", json!({"deck": "Oud", "model": "Basic (and reversed card)", "fields": {"Front": "chien", "Back": "hond"}}));
    ok(&phone, "POST", "/api/maker/notes", json!({"deck": "Oud", "model": "Cloze", "fields": {"Text": "{{c1::x}}"}}));
    let before = deck(&phone, "Oud");
    let ids: Vec<i64> = before["notes"].as_array().unwrap().iter().map(|n| n["note_id"].as_i64().unwrap()).collect();
    let cards = card_ids(&phone, "Oud");
    assert_eq!(cards.len(), 4);

    let languages = json!({"term": "fr", "definition": "nl_NL"});
    ok(&phone, "POST", "/api/maker/decks/Oud/simple", json!({
        "rows": [
            {"note_id": ids[0], "term": "le chat", "definition": "de kat"},
            {"note_id": ids[1], "term": "le chien", "definition": "de hond"},
        ],
        "languages": languages,
    }));
    let after = deck(&phone, "Oud");
    assert_eq!(after["notes"][0]["model"], "AnkiBase (fr/nl_NL)");
    assert_eq!(after["notes"][0]["fields"], json!({"Front": "le chat", "Back": "de kat"}));
    assert_eq!(after["notes"][1]["model"], "AnkiBase (fr/nl_NL) omgekeerd", "a reversed note stays reversed");
    assert_eq!(after["notes"][2]["model"], "Cloze", "other note types stay");
    assert_eq!(card_ids(&phone, "Oud"), cards, "no card was removed or replaced");
    assert_eq!(after["languages"], json!({"term": "fr", "definition": "nl_NL"}));

    // Saving again with other languages moves them again.
    ok(&phone, "POST", "/api/maker/decks/Oud/simple", json!({
        "rows": [{"note_id": ids[0], "term": "le chat", "definition": "de kat"}, {"note_id": ids[1], "term": "le chien", "definition": "de hond"}],
        "languages": {"term": "fr", "definition": null},
    }));
    let again = deck(&phone, "Oud");
    assert_eq!(again["notes"][0]["model"], "AnkiBase (fr/-)");
    assert_eq!(again["notes"][1]["model"], "AnkiBase (fr/-) omgekeerd");
    assert_eq!(card_ids(&phone, "Oud"), cards);
    let _ = std::fs::remove_dir_all(&tmp);
}
