//! Quizlet modes (Flashcards, Learn, Test, Blocks, Blast, Match) on Anki decks, on the phone.
//!
//! The web UI opens an Anki deck as a Quizlet set through an "anchor". On the server an
//! anchor is a hidden Quizlet set; here it is the Anki deck's id with a minus sign, so it
//! can't clash with the server's own Quizlet sets (positive ids), which keep going to the
//! server. The cards are read from the collection each time (a note's first two fields,
//! as the server's `anki_cards.py` does); progress, stars and the modes' saved games are kept
//! on the phone, next to the collection, with or without a server. Practising here is
//! never an Anki review: the collection's scheduling isn't touched.

use std::collections::{BTreeMap, HashSet};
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

/// One card of an anchor: a note's term and definition fields. Its id is the note's id.
pub struct Card {
    pub id: i64,
    pub front: String,
    pub back: String,
    pub image: Option<String>,
}

/// The note fields that are the term (`front`) and the definition (`back`), and whether
/// the modes only use notes that were learned in Anki.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub front: Vec<String>,
    pub back: Vec<String>,
    /// Only notes with a card that isn't new or suspended (while at least `MIN_LEARNED` are).
    #[serde(default = "yes")]
    pub learned_only: bool,
}

fn yes() -> bool {
    true
}

impl Default for Choice {
    fn default() -> Choice {
        Choice { front: Vec::new(), back: Vec::new(), learned_only: true }
    }
}

/// Fewer learned notes than this and the modes use every note, so a fresh deck still works.
const MIN_LEARNED: usize = 4;

/// An Anki deck's fields and which of them are term and definition.
pub struct AnchorFields {
    /// Every field of the note types used in the deck, most-used note type first.
    pub fields: Vec<String>,
    /// What is used now: the saved choice, or the default.
    pub choice: Choice,
    /// Whether that is the default (the first two fields of the most-used note type).
    pub is_default: bool,
    /// Notes with something on both sides that are learned.
    pub learned: usize,
    /// Notes with something on both sides.
    pub total: usize,
    /// The text-to-speech language of the term and of the definition, from the note type's templates.
    pub front_lang: Option<String>,
    pub back_lang: Option<String>,
}

impl AnchorFields {
    /// Whether the modes only get the learned notes now.
    pub fn filtered(&self) -> bool {
        self.choice.learned_only && self.learned >= MIN_LEARNED
    }

    pub fn json(&self) -> Value {
        json!({"fields": self.fields, "front": self.choice.front, "back": self.choice.back,
               "learned_only": self.choice.learned_only, "learned": self.learned, "total": self.total,
               "filtered": self.filtered(), "front_lang": self.front_lang, "back_lang": self.back_lang})
    }
}

/// The language of the first `{{tts LANG[ options]:FIELD}}` tag of `templates` whose field
/// (the last `:` part, so `cloze:Text` counts as `Text`) is one of `fields`.
fn tts_language(templates: &str, fields: &[String]) -> Option<String> {
    static TAG: OnceLock<Regex> = OnceLock::new();
    let tag = TAG.get_or_init(|| Regex::new(r"\{\{\s*tts\s+([A-Za-z]{2,3}(?:[_-][A-Za-z]{2})?)([\s:][^}]*)\}\}").unwrap());
    tag.captures_iter(templates)
        .find(|found| {
            let field = found[2].rsplit(':').next().unwrap_or_default().trim();
            found[2].contains(':') && fields.iter().any(|f| f == field)
        })
        .map(|found| found[1].to_string())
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

/// One side of a card: the non-empty chosen fields as text, joined with " · ".
fn side_text(chosen: &[String], values: &[String], names: &[String]) -> (String, Option<String>) {
    let chosen: Vec<&String> = chosen.iter().filter_map(|name| names.iter().position(|f| f == name).and_then(|i| values.get(i))).collect();
    let text: Vec<String> = chosen.iter().map(|html| one_line(html)).filter(|text| !text.is_empty()).collect();
    (text.join(" · "), chosen.iter().find_map(|html| first_image(html)))
}

impl Engine {
    /// An Anki deck's title, its notes (subdecks included, oldest first), the field names of
    /// each note's note type, and the deck's fields and choice (`saved` is the stored one).
    fn anchor_scan(&mut self, deck_id: i64, saved: Option<Choice>) -> Outcome<Scan> {
        let missing = self.msg(Key::DeckMissing, &[]);
        let col = self.col()?;
        let title = col.get_deck(DeckId(deck_id))?.ok_or_else(|| Failure::new(404, missing))?.human_name();
        let mut note_ids = col.search_notes_unordered(search_text("deck:", &title).as_str())?;
        note_ids.sort();
        let mut notes = Vec::new();
        let mut names: BTreeMap<i64, Vec<String>> = BTreeMap::new();
        let mut used: BTreeMap<i64, usize> = BTreeMap::new();
        for nid in note_ids {
            let Some(note) = col.storage.get_note(nid)? else { continue };
            let ntid = note.notetype_id.0;
            if !names.contains_key(&ntid) {
                let fields = col.get_notetype(note.notetype_id)?.map(|nt| nt.fields.iter().map(|f| f.name.clone()).collect());
                names.insert(ntid, fields.unwrap_or_default());
            }
            *used.entry(ntid).or_default() += 1;
            notes.push(note);
        }
        // Most-used note type first (the older id wins a tie).
        let mut order: Vec<i64> = used.keys().copied().collect();
        order.sort_by_key(|ntid| (std::cmp::Reverse(used[ntid]), *ntid));
        let mut fields: Vec<String> = Vec::new();
        for ntid in &order {
            for name in &names[ntid] {
                if !fields.contains(name) {
                    fields.push(name.clone());
                }
            }
        }
        let main = order.first().map(|ntid| &names[ntid]);
        // The templates of the most-used note type, for the text-to-speech languages.
        let templates = match order.first() {
            Some(ntid) => col
                .get_notetype(NotetypeId(*ntid))?
                .map(|nt| nt.templates.iter().map(|t| format!("{} {}", t.config.q_format, t.config.a_format)).collect::<Vec<_>>().join(" "))
                .unwrap_or_default(),
            None => String::new(),
        };
        let default = Choice {
            front: main.and_then(|n| n.first()).cloned().into_iter().collect(),
            back: main.and_then(|n| n.get(1)).cloned().into_iter().collect(),
            learned_only: true,
        };
        let learned_only = saved.as_ref().map_or(true, |c| c.learned_only);
        // A saved choice only counts while its fields still exist and each side has one.
        let saved = saved
            .map(|c| Choice {
                front: c.front.into_iter().filter(|f| fields.contains(f)).collect(),
                back: c.back.into_iter().filter(|f| fields.contains(f)).collect(),
                learned_only,
            })
            .filter(|c| !c.front.is_empty() && !c.back.is_empty());
        let choice = saved.unwrap_or_else(|| Choice { learned_only, ..default.clone() });
        let is_default = choice.front == default.front && choice.back == default.back;
        // A note is learned when one of its cards in the deck is neither new nor suspended.
        let learned_ids: HashSet<i64> = col
            .search_notes_unordered(format!("{} -is:new -is:suspended", search_text("deck:", &title)).as_str())?
            .into_iter()
            .map(|nid| nid.0)
            .collect();
        let mut cards = Vec::new();
        for note in &notes {
            if let Some(card) = card_of(note, &choice, is_default, &names) {
                cards.push((card, learned_ids.contains(&note.id.0)));
            }
        }
        let learned = cards.iter().filter(|(_, learned)| *learned).count();
        let info = AnchorFields {
            front_lang: tts_language(&templates, &choice.front),
            back_lang: tts_language(&templates, &choice.back),
            fields,
            choice,
            is_default,
            learned,
            total: cards.len(),
        };
        Ok(Scan { title, cards, info })
    }

    /// The fields of an Anki deck and the choice for term and definition.
    pub fn anchor_fields(&mut self, deck_id: i64, saved: Option<Choice>) -> Outcome<AnchorFields> {
        Ok(self.anchor_scan(deck_id, saved)?.info)
    }

    /// The title of an Anki deck and its cards: its notes (subdecks included) with something
    /// on both sides, oldest first. Only the learned notes when the choice says so and enough
    /// are learned.
    pub fn anchor_cards(&mut self, deck_id: i64, saved: Option<Choice>) -> Outcome<(String, Vec<Card>)> {
        let scan = self.anchor_scan(deck_id, saved)?;
        let filtered = scan.info.filtered();
        let cards = scan.cards.into_iter().filter(|(_, learned)| *learned || !filtered).map(|(card, _)| card).collect();
        Ok((scan.title, cards))
    }

    /// The anchor as the web UI reads a Quizlet set, with media links like the server's.
    pub fn anchor_deck(&mut self, deck_id: i64, saved: Option<Choice>) -> Outcome<Value> {
        let (title, cards) = self.anchor_cards(deck_id, saved)?;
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

/// What `anchor_scan` read of a deck.
struct Scan {
    title: String,
    /// Every card (oldest first) and whether its note is learned.
    cards: Vec<(Card, bool)>,
    info: AnchorFields,
}

/// A note as a card, if it has something on both sides.
fn card_of(note: &Note, choice: &Choice, is_default: bool, names: &BTreeMap<i64, Vec<String>>) -> Option<Card> {
    let (front, back, image) = if is_default {
        // Without a choice: the first two fields, whatever the note type calls them.
        let side = |index: usize| note.fields().get(index).cloned().unwrap_or_default();
        let (front, back) = (side(0), side(1));
        let image = first_image(&front).or_else(|| first_image(&back));
        (one_line(&front), one_line(&back), image)
    } else {
        let names = names.get(&note.notetype_id.0).map(Vec::as_slice).unwrap_or_default();
        let (front, front_image) = side_text(&choice.front, note.fields(), names);
        let (back, back_image) = side_text(&choice.back, note.fields(), names);
        (front, back, front_image.or(back_image))
    };
    if front.is_empty() || back.is_empty() {
        return None;
    }
    Some(Card { id: note.id.0, front, back, image })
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
    /// Which note fields are term and definition; None: the first two.
    #[serde(default)]
    choice: Option<Choice>,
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

    /// Forget everything about an anchor, except which fields are term and definition (a
    /// setting of the Anki deck, as on the server).
    fn clear(&self, anchor: i64) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        match self.load(anchor).choice {
            Some(choice) => self.save(anchor, &Progress { choice: Some(choice), ..Progress::default() }),
            None => {
                let _ = std::fs::remove_file(self.path(anchor));
            }
        }
    }

    fn choice(&self, anchor: i64) -> Option<Choice> {
        self.read(anchor, |p| p.choice.clone())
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
        ("GET", ["anki-study", id, "fields"]) => fields(app, id, None, &language),
        ("PUT", ["anki-study", id, "fields"]) => fields(app, id, Some(&body()), &language),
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
    let saved = app.local_anchors().choice(anchor_id(deck_id));
    match app.with_engine(|engine| engine.anchor_cards(deck_id, saved).map(|_| ())) {
        Ok(Ok(())) => Reply::ok(json!({"quizlet_deck_id": anchor_id(deck_id)})),
        Ok(Err(failure)) => crate::api::failure(failure),
        Err(reply) => reply,
    }
}

/// `GET`/`PUT /api/anki-study/{anki_deck_id}/fields`: which note fields are term and definition.
fn fields(app: &App, id: &str, put: Option<&Value>, language: &str) -> Reply {
    let Ok(deck_id) = id.parse::<i64>() else { return Reply::error(404, messages::text(language, Key::DeckMissing, &[])) };
    let anchors = app.local_anchors();
    let anchor = anchor_id(deck_id);
    let saved = anchors.choice(anchor);
    let current = match app.with_engine(|engine| engine.anchor_fields(deck_id, saved)) {
        Ok(Ok(current)) => current,
        Ok(Err(failure)) => return crate::api::failure(failure),
        Err(reply) => return reply,
    };
    let Some(body) = put else { return Reply::ok(current.json()) };
    let invalid = || Reply::error(400, messages::text(language, Key::FieldsInvalid, &[]));
    let names = |side: &str| -> Option<Vec<String>> {
        body[side].as_array()?.iter().map(|name| name.as_str().map(String::from)).collect()
    };
    // The fields are optional (then the saved or default ones stay); with one side, both are needed.
    let mut choice = anchors.choice(anchor).unwrap_or_default();
    if !body["front"].is_null() || !body["back"].is_null() {
        let (Some(front), Some(back)) = (names("front"), names("back")) else { return invalid() };
        let valid = |side: &Vec<String>| !side.is_empty() && side.iter().all(|name| current.fields.contains(name));
        if !valid(&front) || !valid(&back) {
            return invalid();
        }
        choice.front = front;
        choice.back = back;
    }
    match &body["learned_only"] {
        Value::Null => {}
        Value::Bool(learned_only) => choice.learned_only = *learned_only,
        _ => return Reply::error(400, messages::text(language, Key::BadRequest, &[])),
    }
    anchors.change(anchor, |p| p.choice = Some(choice.clone()));
    from_engine(app.with_engine(|engine| engine.anchor_fields(deck_id, Some(choice)).map(|fields| fields.json())))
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
        ("GET", []) => from_engine(app.with_engine(|engine| engine.anchor_deck(deck_id, anchors.choice(anchor)))),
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
            if let Some(choice) = anchors.choice(anchor) {
                // Only the first two fields can be edited here; with another choice the deck maker can't show the card.
                let current = app.with_engine(|engine| engine.anchor_fields(deck_id, Some(choice)));
                if matches!(current, Ok(Ok(ref current)) if !current.is_default) {
                    return Reply::error(409, text(Key::EditInMaker));
                }
            }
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
            from_engine(app.with_engine(|engine| engine.anchor_cards(deck_id, anchors.choice(anchor))).map(|cards| cards.map(|(title, cards)| {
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
