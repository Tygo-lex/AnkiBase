//! Quizlet modes (Flashcards, Learn, Test, Blocks, Blast, Match) on Anki decks, on the phone.
//!
//! The web UI opens an Anki deck as a Quizlet set through an "anchor". On the server an
//! anchor is a hidden Quizlet set; here it is the Anki deck's id with a minus sign, so it
//! can't clash with the server's own Quizlet sets (positive ids), which keep going to the
//! server. The cards are read from the collection each time (a note's first two fields,
//! as the server's `anki_cards.py` does); progress, stars and the modes' saved games are kept
//! on the phone, next to the collection, with or without a server. Practising here is
//! never an Anki review: the collection's scheduling isn't touched.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use anki::prelude::*;
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::app::App;
use crate::engine::{Engine, Failure, Outcome};
use crate::http::{Reply, Request};
use crate::messages::{self, Key};
use crate::notes::{plain_text, search_text};

/// The saved games of the modes that keep one.
const STATE_MODES: &[&str] = &["match", "blast", "blocks"];
const MAX_STATE_BYTES: usize = 1_000_000;
/// What `urllib.parse.quote(safe="")` leaves as it is.
const URL_PART: &AsciiSet = &NON_ALPHANUMERIC.remove(b'_').remove(b'.').remove(b'-').remove(b'~');

/// The anchor id of an Anki deck.
pub fn anchor_id(deck_id: i64) -> i64 {
    -deck_id
}

/// The Anki deck id behind an anchor id as the web UI sends it, if it is one.
fn anki_deck_of(anchor: &str) -> Option<i64> {
    anchor.parse::<i64>().ok().filter(|id| *id < 0).map(|id| -id)
}

fn day() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}

// Cards ------------------------------------------------------------------------------

/// One card of an anchor: a note's first two fields. Its id is the note's id.
pub struct Card {
    pub id: i64,
    pub front: String,
    pub back: String,
    pub image: Option<String>,
}

/// The first `<img>` of `html`'s file name.
fn first_image(html: &str) -> Option<String> {
    static IMG: OnceLock<Regex> = OnceLock::new();
    let img = IMG.get_or_init(|| Regex::new(r#"(?i)<img[^>]+src=["']([^"']+)["']"#).unwrap());
    img.captures(html).map(|found| found[1].to_string())
}

/// A field as one line of text (line breaks become spaces, entities decode).
fn one_line(html: &str) -> String {
    static BREAK: OnceLock<Regex> = OnceLock::new();
    let breaks = BREAK.get_or_init(|| Regex::new(r"(?i)<br\s*/?>").unwrap());
    plain_text(&breaks.replace_all(html, " ")).replace("&nbsp;", " ").trim().to_string()
}

impl Engine {
    /// The title of an Anki deck and its cards: its notes (subdecks included) with something
    /// on both sides, oldest first.
    pub fn anchor_cards(&mut self, deck_id: i64) -> Outcome<(String, Vec<Card>)> {
        let missing = self.msg(Key::DeckMissing, &[]);
        let col = self.col()?;
        let title = col.get_deck(DeckId(deck_id))?.ok_or_else(|| Failure::new(404, missing))?.human_name();
        let mut note_ids = col.search_notes_unordered(search_text("deck:", &title).as_str())?;
        note_ids.sort();
        let mut cards = Vec::new();
        for nid in note_ids {
            let Some(note) = col.storage.get_note(nid)? else { continue };
            let side = |index: usize| note.fields().get(index).cloned().unwrap_or_default();
            let (front, back) = (side(0), side(1));
            if one_line(&front).is_empty() || one_line(&back).is_empty() {
                continue;
            }
            let image = first_image(&front).or_else(|| first_image(&back));
            cards.push(Card { id: nid.0, front: one_line(&front), back: one_line(&back), image });
        }
        Ok((title, cards))
    }

    /// The anchor as the web UI reads a Quizlet set, with media links like the server's.
    pub fn anchor_deck(&mut self, deck_id: i64) -> Outcome<Value> {
        let (title, cards) = self.anchor_cards(deck_id)?;
        let token = utf8_percent_encode(&self.media_token, URL_PART).to_string();
        let cards: Vec<Value> = cards
            .iter()
            .enumerate()
            .map(|(position, card)| {
                let image = card
                    .image
                    .as_ref()
                    .map(|name| format!("/api/media-file/{}?t={token}", utf8_percent_encode(name, URL_PART)));
                json!({"id": card.id, "front": card.front, "back": card.back, "image": image, "position": position})
            })
            .collect();
        let created = chrono::DateTime::from_timestamp_millis(deck_id).map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string());
        Ok(json!({"id": anchor_id(deck_id), "title": title, "url": format!("anki:{deck_id}"),
                  "card_count": cards.len(), "created_at": created, "cards": cards}))
    }

    /// Edit a card in place: only plain text, which a deck maker row doesn't lose anything by.
    pub fn anchor_update_card(&mut self, note_id: i64, front: &str, back: &str) -> Outcome<Value> {
        let (missing, few, in_maker) =
            (self.msg(Key::CardNotFound, &[]), self.msg(Key::FewerThanTwoFields, &[]), self.msg(Key::EditInMaker, &[]));
        static MARKUP: OnceLock<Regex> = OnceLock::new();
        let markup = MARKUP.get_or_init(|| Regex::new(r"<[^>]+>|\[sound:").unwrap());
        let col = self.col()?;
        let mut note = col.storage.get_note(NoteId(note_id))?.ok_or_else(|| Failure::new(404, missing))?;
        if note.fields().len() < 2 {
            return Err(Failure::new(400, few));
        }
        if note.fields()[..2].iter().any(|field| markup.is_match(field)) {
            return Err(Failure::new(409, in_maker));
        }
        note.set_field(0, front)?;
        note.set_field(1, back)?;
        col.update_note(&mut note)?;
        Ok(json!({"success": true}))
    }
}

// Progress ---------------------------------------------------------------------------

/// What the phone keeps of one anchor.
#[derive(Default, Serialize, Deserialize)]
struct Progress {
    favorites: Vec<i64>,
    /// Card id → how often it was answered wrong.
    missed: BTreeMap<String, u64>,
    studied_day: String,
    studied_today: u64,
    /// Mode → saved game.
    states: BTreeMap<String, Value>,
}

/// The phone's progress of every anchor: one file per anchor, so a saved game is small to write.
pub struct LocalAnchors {
    dir: PathBuf,
    lock: Mutex<()>,
}

impl LocalAnchors {
    pub fn new(dir: PathBuf) -> LocalAnchors {
        LocalAnchors { dir, lock: Mutex::new(()) }
    }

    fn path(&self, anchor: i64) -> PathBuf {
        self.dir.join(format!("{anchor}.json"))
    }

    fn load(&self, anchor: i64) -> Progress {
        std::fs::read(self.path(anchor)).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
    }

    fn save(&self, anchor: i64, progress: &Progress) {
        let _ = std::fs::create_dir_all(&self.dir);
        let path = self.path(anchor);
        let temporary = path.with_extension("tmp");
        if std::fs::write(&temporary, serde_json::to_vec(progress).unwrap()).is_ok() {
            let _ = std::fs::rename(temporary, path);
        }
    }

    /// Change one anchor's progress and keep it.
    fn change<T>(&self, anchor: i64, change: impl FnOnce(&mut Progress) -> T) -> T {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut progress = self.load(anchor);
        let result = change(&mut progress);
        self.save(anchor, &progress);
        result
    }

    fn read<T>(&self, anchor: i64, read: impl FnOnce(&Progress) -> T) -> T {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        read(&self.load(anchor))
    }

    /// Forget everything about an anchor.
    fn clear(&self, anchor: i64) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let _ = std::fs::remove_file(self.path(anchor));
    }

    fn toggle_favorite(&self, anchor: i64, card: i64) -> bool {
        self.change(anchor, |p| {
            let favorited = !p.favorites.contains(&card);
            if favorited {
                p.favorites.push(card);
            } else {
                p.favorites.retain(|id| *id != card);
            }
            favorited
        })
    }

    /// A practice answer: counts for today, and for the card's misses when it was wrong (ease 1).
    fn record_review(&self, anchor: i64, card: i64, ease: i64) {
        self.change(anchor, |p| {
            if p.studied_day != day() {
                p.studied_day = day();
                p.studied_today = 0;
            }
            p.studied_today += 1;
            if ease == 1 {
                *p.missed.entry(card.to_string()).or_default() += 1;
            }
        });
    }

    fn studied_today(&self, anchor: i64) -> u64 {
        self.read(anchor, |p| if p.studied_day == day() { p.studied_today } else { 0 })
    }
}

// Routes -----------------------------------------------------------------------------

/// Answer the requests that belong to anchors; None for everything else.
pub fn route(app: &App, request: &Request) -> Option<Reply> {
    let segments = request.segments("/api/")?;
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    let language = app.language();
    let body = || serde_json::from_slice::<Value>(&request.body).unwrap_or(Value::Null);
    Some(match (request.method.as_str(), segments.as_slice()) {
        ("POST", ["anki-study", id]) => open(app, id, &language),
        ("GET", ["settings", "quizlet-on-anki"]) => Reply::ok(json!({"enabled": app.quizlet_on_anki()})),
        ("PUT", ["settings", "quizlet-on-anki"]) => match body()["enabled"].as_bool() {
            Some(enabled) => {
                app.set_quizlet_on_anki(enabled);
                Reply::ok(json!({"enabled": enabled}))
            }
            None => Reply::error(422, "enabled (true or false) required"),
        },
        ("GET" | "PUT" | "DELETE", ["sessions", kind, reference])
            if kind.starts_with("quizlet-") && anki_deck_of(reference).is_some() =>
        {
            return app.local_sessions().handle(request, &language);
        }
        (method, ["quizlet", "decks", id, rest @ ..]) => {
            let deck_id = anki_deck_of(id)?;
            deck_route(app, method, deck_id, rest, request, &body(), &language)
        }
        _ => return None,
    })
}

/// `POST /api/anki-study/{anki_deck_id}`: the anchor of an Anki deck.
fn open(app: &App, id: &str, language: &str) -> Reply {
    let Ok(deck_id) = id.parse::<i64>() else { return Reply::error(404, messages::text(language, Key::DeckMissing, &[])) };
    match app.with_engine(|engine| engine.anchor_cards(deck_id).map(|_| ())) {
        Ok(Ok(())) => Reply::ok(json!({"quizlet_deck_id": anchor_id(deck_id)})),
        Ok(Err(failure)) => crate::api::failure(failure),
        Err(reply) => reply,
    }
}

fn from_engine(result: Result<Outcome<Value>, Reply>) -> Reply {
    match result {
        Ok(Ok(value)) => Reply::ok(value),
        Ok(Err(failure)) => crate::api::failure(failure),
        Err(reply) => reply,
    }
}

/// `/api/quizlet/decks/{-deck id}/…`: what the Quizlet modes ask of a set.
fn deck_route(app: &App, method: &str, deck_id: i64, rest: &[&str], request: &Request, body: &Value, language: &str) -> Reply {
    let anchor = anchor_id(deck_id);
    let anchors = app.local_anchors();
    let text = |key| messages::text(language, key, &[]);
    match (method, rest) {
        ("GET", []) => from_engine(app.with_engine(|engine| engine.anchor_deck(deck_id))),
        ("DELETE", []) => {
            anchors.clear(anchor);
            app.local_sessions().forget(&anchor.to_string());
            Reply::ok(json!({"success": true}))
        }
        ("PATCH", []) => Reply::error(400, text(Key::RenameInAnki)),
        ("POST", ["cards"]) => Reply::error(400, text(Key::AddNotesInAnki)),
        ("GET", ["stats"]) => Reply::ok(json!({"studied_today": anchors.studied_today(anchor)})),
        ("GET", ["favorites"]) => Reply::ok(json!({"card_ids": anchors.read(anchor, |p| p.favorites.clone())})),
        ("POST", ["favorites", card]) => match card.parse::<i64>() {
            Ok(card) => Reply::ok(json!({"favorited": anchors.toggle_favorite(anchor, card)})),
            Err(_) => Reply::error(422, text(Key::CardNotFound)),
        },
        ("PATCH", ["cards", card]) => {
            let (Ok(card), Some(front), Some(back)) = (card.parse::<i64>(), body["front"].as_str(), body["back"].as_str())
            else {
                return Reply::error(422, text(Key::CardNotFound));
            };
            from_engine(app.with_engine(|engine| engine.anchor_update_card(card, front, back)))
        }
        ("POST", ["review"]) => match (body["card_id"].as_i64(), body["ease"].as_i64()) {
            (Some(card), Some(ease)) => {
                anchors.record_review(anchor, card, ease);
                Reply::ok(json!({"success": true}))
            }
            _ => Reply::error(422, text(Key::CardIdEaseRequired)),
        },
        (method, ["state", mode]) => state_route(app, method, anchor, mode, body, language),
        ("GET", ["words"]) => {
            let side = if request.query("side").as_deref() == Some("definition") { "definition" } else { "term" };
            from_engine(app.with_engine(|engine| engine.anchor_cards(deck_id)).map(|cards| cards.map(|(title, cards)| {
                words(&title, &cards, side, &anchors.read(anchor, |p| (p.favorites.clone(), p.missed.clone())),
                      &app.local_sessions().state("quizlet-learn", &anchor.to_string()))
            })))
        }
        _ => Reply::error(404, text(Key::NotFound)),
    }
}

/// A mode's saved game.
fn state_route(app: &App, method: &str, anchor: i64, mode: &str, body: &Value, language: &str) -> Reply {
    let anchors = app.local_anchors();
    if !STATE_MODES.contains(&mode) {
        return Reply::error(400, messages::text(language, Key::UnknownStudyMode, &[]));
    }
    match method {
        "GET" => Reply::ok(json!({"state": anchors.read(anchor, |p| p.states.get(mode).cloned())})),
        "PUT" => {
            let state = body["state"].clone();
            if !state.is_object() {
                return Reply::error(422, "state (an object) required");
            }
            if state.to_string().len() > MAX_STATE_BYTES {
                return Reply::error(413, messages::text(language, Key::StateTooLarge, &[]));
            }
            anchors.change(anchor, |p| p.states.insert(mode.to_string(), state));
            Reply::ok(json!({"success": true}))
        }
        "DELETE" => {
            anchors.change(anchor, |p| p.states.remove(mode));
            Reply::ok(json!({"success": true}))
        }
        _ => Reply::error(404, messages::text(language, Key::NotFound, &[])),
    }
}

/// The deck as story vocabulary, the way the server does it for a Quizlet set: Learn
/// progress stands in for Anki's card states (not studied → new, still learning → learning,
/// familiar → young, mastered → mature).
fn words(title: &str, cards: &[Card], side: &str, progress: &(Vec<i64>, BTreeMap<String, u64>), learn: &Option<Value>) -> Value {
    let (favorites, missed_by_card) = progress;
    let level_of = |card: i64| {
        learn
            .as_ref()
            .and_then(|session| session["state"]["terms"][card.to_string()]["level"].as_i64())
            .unwrap_or(0)
    };
    let one_line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let (mut list, mut word_data, mut categories) = (Vec::new(), Map::new(), Map::new());
    let (mut counts, mut starred, mut missed) = (BTreeMap::<&str, u64>::new(), Vec::new(), Map::new());
    for card in cards {
        let (term, definition) = (one_line(&card.front), one_line(&card.back));
        let word = if side == "definition" { definition.clone() } else { term.clone() };
        if word.is_empty() || word_data.contains_key(&word) {
            continue;
        }
        let category = match level_of(card.id) {
            1 => "learning",
            2 => "young",
            3 => "mature",
            _ => "new",
        };
        *counts.entry(category).or_default() += 1;
        word_data.insert(word.clone(), json!({"fields": {"Term": term, "Definition": definition}, "category": category}));
        categories.insert(word.clone(), json!(category));
        if favorites.contains(&card.id) {
            starred.push(word.clone());
        }
        if let Some(times) = missed_by_card.get(&card.id.to_string()).filter(|t| **t > 0) {
            missed.insert(word.clone(), json!(times));
        }
        list.push(word);
    }
    json!({
        "words": list, "word_data": word_data, "categories": categories, "category_counts": counts,
        "field_used": if side == "definition" { "Definition" } else { "Term" },
        "available_fields": ["Term", "Definition"], "title": title, "starred": starred, "missed": missed,
    })
}
