//! The deck maker (AnkiBase's `/api/maker/…`): editing real Anki notes, on the phone.
//!
//! The simple editor writes term/definition rows as notes of an AnkiBase note type (Front and
//! Back, a bigger text and, per deck, a pronunciation language for each side; images as media
//! files), the advanced one any note type. Editing changes the existing notes, so
//! their scheduling stays.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use anki::notetype::{CardTemplate, NoteField, Notetype};
use anki::prelude::*;
use anki_proto::notes::note_fields_check_response::State as FieldsState;
use anki_proto::notetypes::notetype::config::Kind;
use base64::Engine as _;
use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};

use crate::engine::{Engine, Failure, Outcome};
use crate::messages::Key;
use crate::notes::search_text;

#[derive(Deserialize)]
pub struct Row {
    pub note_id: Option<i64>,
    pub term: String,
    pub definition: String,
    pub term_image: Option<String>,
    pub definition_image: Option<String>,
}

/// The pronunciation (text-to-speech) language of each side, as Anki's codes (nl_NL, zh_CN, en).
#[derive(Deserialize, Default, Clone, PartialEq)]
pub struct Languages {
    #[serde(default)]
    pub term: Option<String>,
    #[serde(default)]
    pub definition: Option<String>,
}

impl Languages {
    fn valid(&self) -> bool {
        static CODE: OnceLock<Regex> = OnceLock::new();
        let code = CODE.get_or_init(|| Regex::new(r"^[a-z]{2,3}(_[A-Z]{2})?$").unwrap());
        [&self.term, &self.definition].iter().all(|l| l.as_deref().map_or(true, |l| code.is_match(l)))
    }
}

#[derive(Deserialize)]
pub struct SimpleSave {
    pub rows: Vec<Row>,
    #[serde(default)]
    pub deleted: Vec<i64>,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub languages: Option<Languages>,
}

#[derive(Deserialize)]
pub struct NewNote {
    pub deck: String,
    pub model: String,
    pub fields: Map<String, Value>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Deserialize)]
pub struct NoteChange {
    pub fields: Map<String, Value>,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// What Anki itself refuses is a bad gateway for the deck maker, as AnkiConnect's errors are.
fn anki_error(err: AnkiError) -> Failure {
    Failure::new(502, Failure::from(err).detail)
}

/// Whether the simple editor can show a note: two fields, and not a cloze type.
fn is_simple(notetype: &Notetype) -> bool {
    notetype.config.kind() != Kind::Cloze && !notetype.name.to_lowercase().contains("cloze") && notetype.fields.len() == 2
}

/// The CSS of the AnkiBase note types: bigger text, no colours (so night mode keeps working).
const ANKIBASE_CSS: &str = ".card {\n  font-family: system-ui, -apple-system, \"Segoe UI\", sans-serif;\n  font-size: 30px;\n  text-align: center;\n  line-height: 1.4;\n}\n.term {\n  font-size: 1.3em;\n}\n";

/// The name of the AnkiBase note type for these languages: `AnkiBase (zh_CN/-)`, with
/// ` omgekeerd` when it has the reverse card.
fn ankibase_name(languages: &Languages, reverse: bool) -> String {
    let code = |l: &Option<String>| l.clone().unwrap_or_else(|| "-".to_string());
    format!("AnkiBase ({}/{}){}", code(&languages.term), code(&languages.definition), if reverse { " omgekeerd" } else { "" })
}

/// The languages and reverse-ness an AnkiBase note type's name says; None for other names.
fn parse_ankibase_name(name: &str) -> Option<(Languages, bool)> {
    static NAME: OnceLock<Regex> = OnceLock::new();
    let pattern = NAME.get_or_init(|| {
        Regex::new(r"^AnkiBase \(([a-z]{2,3}(?:_[A-Z]{2})?|-)/([a-z]{2,3}(?:_[A-Z]{2})?|-)\)( omgekeerd)?$").unwrap()
    });
    let found = pattern.captures(name)?;
    let code = |i: usize| Some(found[i].to_string()).filter(|c| c != "-");
    Some((Languages { term: code(1), definition: code(2) }, found.get(3).is_some()))
}

/// A new AnkiBase note type: Front and Back, "Card 1" (and "Card 2" reversed), with the
/// text-to-speech of each side that has a language.
fn ankibase_notetype(languages: &Languages, reverse: bool) -> Notetype {
    let tts = |language: &Option<String>, field: &str| language.as_ref().map(|l| format!("{{{{tts {l}:{field}}}}}")).unwrap_or_default();
    let (term_tts, definition_tts) = (tts(&languages.term, "Front"), tts(&languages.definition, "Back"));
    let mut notetype = Notetype { name: ankibase_name(languages, reverse), ..Notetype::default() };
    notetype.fields = vec![NoteField::new("Front"), NoteField::new("Back")];
    notetype.config.css = ANKIBASE_CSS.to_string();
    notetype.templates.push(CardTemplate::new(
        "Card 1",
        format!("<div class=\"term\">{{{{Front}}}}</div>{term_tts}"),
        format!("{{{{FrontSide}}}}\n\n<hr id=answer>\n\n<div class=\"definition\">{{{{Back}}}}</div>{definition_tts}"),
    ));
    if reverse {
        notetype.templates.push(CardTemplate::new(
            "Card 2",
            format!("<div class=\"definition\">{{{{Back}}}}</div>{definition_tts}"),
            format!("{{{{FrontSide}}}}\n\n<hr id=answer>\n\n<div class=\"term\">{{{{Front}}}}</div>{term_tts}"),
        ));
    }
    notetype
}

fn field_names(notetype: &Notetype) -> Vec<String> {
    notetype.fields.iter().map(|f| f.name.clone()).collect()
}

/// A data URL's image as (extension, base64 text).
fn image_data(data_url: &str) -> Option<(String, String)> {
    static IMAGE: OnceLock<Regex> = OnceLock::new();
    let image = IMAGE.get_or_init(|| Regex::new(r"(?s)^data:image/([a-zA-Z0-9.+-]+);base64,(.+)$").unwrap());
    let found = image.captures(data_url)?;
    let kind = &found[1];
    let ext = if kind == "jpeg" { "jpg" } else { kind.split('+').next().unwrap_or(kind) };
    Some((ext.to_string(), found[2].to_string()))
}

impl Engine {
    /// Note types and their field names.
    pub fn maker_models(&mut self) -> Outcome<Value> {
        let mut notetypes = self.col()?.get_all_notetypes()?;
        notetypes.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(Value::Object(notetypes.iter().map(|nt| (nt.name.clone(), json!(field_names(nt)))).collect()))
    }

    /// A deck's notes (subdecks included) in the order they were made, for either editor.
    pub fn maker_deck(&mut self, deck: &str) -> Outcome<Value> {
        let col = self.col()?;
        let mut note_ids = col.search_notes_unordered(search_text("deck:", deck).as_str())?;
        note_ids.sort();
        let mut notes = Vec::new();
        let mut used: BTreeMap<String, usize> = BTreeMap::new();
        for nid in note_ids {
            let Some(note) = col.storage.get_note(nid)? else { continue };
            let notetype = col.get_notetype(note.notetype_id)?.or_not_found(note.notetype_id)?;
            let fields: Map<String, Value> =
                notetype.fields.iter().zip(note.fields()).map(|(f, value)| (f.name.clone(), json!(value))).collect();
            let simple = is_simple(&notetype);
            if simple && parse_ankibase_name(&notetype.name).is_some() {
                *used.entry(notetype.name.clone()).or_default() += 1;
            }
            notes.push(json!({"note_id": nid.0, "model": notetype.name, "fields": fields, "tags": note.tags, "simple": simple}));
        }
        // The pronunciation languages: those of the AnkiBase note type most simple notes use.
        let main = used.iter().fold(None, |best: Option<(&String, &usize)>, (name, count)| match best {
            Some((_, most)) if most >= count => best,
            _ => Some((name, count)),
        });
        let languages = main.and_then(|(name, _)| parse_ankibase_name(name)).map(|(l, _)| l).unwrap_or_default();
        Ok(json!({"deck": deck, "notes": notes, "languages": {"term": languages.term, "definition": languages.definition}}))
    }

    /// Save the simple editor: delete, update the rows that have a note, add the others.
    /// Notes of Basic (or an AnkiBase type) move to the AnkiBase note type of the requested
    /// languages, with their cards and scheduling.
    pub fn maker_save_simple(&mut self, deck: &str, request: &SimpleSave) -> Outcome<Value> {
        let languages = request.languages.clone().unwrap_or_default();
        if !languages.valid() {
            return Err(Failure::new(400, self.msg(Key::BadLanguage, &[])));
        }
        let did = self.ensure_deck(deck)?;
        if !request.deleted.is_empty() {
            let existing = self.existing_notes(&request.deleted)?;
            self.col()?.remove_notes(&existing).map_err(anki_error)?;
        }
        let basic_names: Vec<String> = [false, true].iter().filter_map(|r| self.basic_model(*r).ok().map(|(name, _)| name)).collect();
        let (model, fields) = self.ankibase_model(&languages, request.reverse)?;
        let mut ids = Vec::new();
        for row in &request.rows {
            let term = self.with_image(&row.term, row.term_image.as_deref())?;
            let definition = self.with_image(&row.definition, row.definition_image.as_deref())?;
            ids.push(match row.note_id.filter(|id| *id != 0) {
                Some(id) => {
                    self.switch_to_ankibase(id, &languages, &basic_names)?;
                    self.set_front_back(id, &term, &definition)?
                }
                None => self.add_note_with(did, &model, &[(fields[0].as_str(), term.as_str()), (fields[1].as_str(), definition.as_str())], &[], true)?,
            });
        }
        Ok(json!({"note_ids": ids}))
    }

    /// The AnkiBase note type for these languages (its name and field names): made when it
    /// doesn't exist yet, an existing one is used as it is.
    fn ankibase_model(&mut self, languages: &Languages, reverse: bool) -> Outcome<(String, Vec<String>)> {
        let name = ankibase_name(languages, reverse);
        let col = self.col()?;
        if let Some(found) = col.get_notetype_by_name(&name)? {
            return Ok((name, field_names(&found)));
        }
        let mut notetype = ankibase_notetype(languages, reverse);
        col.add_notetype(&mut notetype, false).map_err(anki_error)?;
        Ok((name, field_names(&notetype)))
    }

    /// Move a note of Basic or of an AnkiBase type to the AnkiBase type of `languages` that
    /// has as many cards as the note has, so no card goes and scheduling stays. Notes of
    /// other note types stay as they are.
    fn switch_to_ankibase(&mut self, nid: i64, languages: &Languages, basic_names: &[String]) -> Outcome<()> {
        let col = self.col()?;
        let Some(note) = col.storage.get_note(NoteId(nid))? else { return Ok(()) };
        let old = col.get_notetype(note.notetype_id)?.or_not_found(note.notetype_id)?;
        let movable = basic_names.contains(&old.name) || old.name.starts_with("AnkiBase (");
        let cards = old.templates.len();
        if !movable || old.fields.len() != 2 || !(1..=2).contains(&cards) {
            return Ok(());
        }
        let target = ankibase_name(languages, cards == 2);
        if old.name == target {
            return Ok(());
        }
        self.ankibase_model(languages, cards == 2)?;
        let col = self.col()?;
        let new = col.get_notetype_by_name(&target)?.or_not_found(target.as_str())?;
        let mut input = col.notetype_change_info(old.id, new.id).map_err(anki_error)?.input;
        input.note_ids = vec![note.id];
        input.new_fields = vec![Some(0), Some(1)];
        input.new_templates = Some((0..new.templates.len()).map(Some).collect());
        col.change_notetype_of_notes(input).map_err(anki_error)?;
        Ok(())
    }

    /// Add a note of any type (the advanced editor).
    pub fn maker_add_note(&mut self, request: &NewNote) -> Outcome<Value> {
        let did = self.ensure_deck(&request.deck)?;
        let fields: Vec<(&str, &str)> =
            request.fields.iter().map(|(name, value)| (name.as_str(), value.as_str().unwrap_or_default())).collect();
        let id = self.add_note_with(did, &request.model, &fields, &request.tags, false)?;
        Ok(json!({"note_id": id}))
    }

    /// Replace a note's fields (by name) and tags (the advanced editor).
    pub fn maker_update_note(&mut self, nid: i64, request: &NoteChange) -> Outcome<Value> {
        let missing = self.msg(Key::NoteNotFound, &[]);
        let col = self.col()?;
        let mut note = col.storage.get_note(NoteId(nid))?.ok_or_else(|| Failure::new(404, missing))?;
        let notetype = col.get_notetype(note.notetype_id)?.or_not_found(note.notetype_id)?;
        for (name, value) in &request.fields {
            // Names the note type doesn't have are left out, as AnkiConnect does.
            if let Some(index) = notetype.fields.iter().position(|f| &f.name == name) {
                note.set_field(index, value.as_str().unwrap_or_default()).map_err(anki_error)?;
            }
        }
        note.tags = request.tags.clone();
        col.update_note(&mut note).map_err(anki_error)?;
        Ok(json!({"note_id": nid, "success": true}))
    }

    fn ensure_deck(&mut self, name: &str) -> Outcome<DeckId> {
        Ok(self.col()?.get_or_create_normal_deck(name).map_err(anki_error)?.id)
    }

    fn existing_notes(&mut self, ids: &[i64]) -> Outcome<Vec<NoteId>> {
        let col = self.col()?;
        let mut existing = Vec::new();
        for id in ids {
            if col.storage.get_note(NoteId(*id))?.is_some() {
                existing.push(NoteId(*id));
            }
        }
        Ok(existing)
    }

    /// The front/back note type and its field names. A collection in another language calls
    /// "Basic" differently (Basis, Einfach…), so fall back to the first plain two-field type.
    fn basic_model(&mut self, reverse: bool) -> Outcome<(String, Vec<String>)> {
        let none = self.msg(Key::NoFrontBackNotetype, &[]);
        let mut notetypes = self.col()?.get_all_notetypes()?;
        notetypes.sort_by(|a, b| a.name.cmp(&b.name));
        let wanted = if reverse { "Basic (and reversed card)" } else { "Basic" };
        if let Some(found) = notetypes.iter().find(|nt| nt.name == wanted) {
            return Ok((found.name.clone(), field_names(found)));
        }
        let is_reversed = |name: &str| ["revers", "omgekeerd", "umgekehrt", "invers"].iter().any(|x| name.to_lowercase().contains(x));
        let mut plain: Vec<_> = notetypes
            .iter()
            .filter(|nt| !["cloze", "occlusion", "type"].iter().any(|x| nt.name.to_lowercase().contains(x)))
            .collect();
        plain.sort_by_key(|nt| (is_reversed(&nt.name) != reverse, nt.name.len()));
        plain
            .into_iter()
            .find(|nt| nt.fields.len() == 2)
            .map(|nt| (nt.name.clone(), field_names(nt)))
            .ok_or_else(|| Failure::new(400, none))
    }

    /// `text` with the image (a data URL) stored as media and shown after it.
    fn with_image(&mut self, text: &str, data_url: Option<&str>) -> Outcome<String> {
        let Some((ext, payload)) = data_url.and_then(image_data) else { return Ok(text.to_string()) };
        let bad_image = Failure::new(400, self.msg(Key::BadImage, &[]));
        let clean: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = base64::engine::general_purpose::STANDARD.decode(clean).map_err(|_| bad_image)?;
        // The same picture gets the same name (as the server names it), so it's stored once.
        let digest: String = Sha1::digest(payload.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        let wanted = format!("ankibase_{}.{ext}", &digest[..16]);
        let name = self.col()?.media()?.add_file(&wanted, &bytes).map_err(anki_error)?.into_owned();
        Ok(format!("{text}<img src=\"{name}\">"))
    }

    /// Put `front` and `back` in the first two fields of an existing note.
    fn set_front_back(&mut self, nid: i64, front: &str, back: &str) -> Outcome<i64> {
        let (missing, few) = (self.msg(Key::NoteNotFound, &[]), self.msg(Key::NotetypeTooFewFields, &[]));
        let col = self.col()?;
        let mut note = col.storage.get_note(NoteId(nid))?.ok_or_else(|| Failure::new(404, missing))?;
        if note.fields().len() < 2 {
            return Err(Failure::new(400, few));
        }
        note.set_field(0, front).map_err(anki_error)?;
        note.set_field(1, back).map_err(anki_error)?;
        col.update_note(&mut note).map_err(anki_error)?;
        Ok(nid)
    }

    /// Add a note of type `model` with the given fields (names the type doesn't have are
    /// left out). Without `allow_duplicate`, a first field another note has is refused.
    fn add_note_with(&mut self, did: DeckId, model: &str, fields: &[(&str, &str)], tags: &[String], allow_duplicate: bool)
        -> Outcome<i64> {
        let unknown = self.msg(Key::NotetypeNotFound, &[model]);
        let col = self.col()?;
        let notetype = col.get_notetype_by_name(model)?.ok_or_else(|| Failure::new(502, unknown))?;
        let mut note = notetype.new_note();
        for (name, value) in fields {
            if let Some(index) = notetype.fields.iter().position(|f| f.name == *name) {
                note.set_field(index, *value).map_err(anki_error)?;
            }
        }
        note.tags = tags.to_vec();
        let refusal = match col.note_fields_check(&note).map_err(anki_error)? {
            FieldsState::Normal => None,
            FieldsState::Duplicate if allow_duplicate => None,
            FieldsState::Duplicate => Some(Key::NoteDuplicate),
            FieldsState::Empty => Some(Key::NoteEmpty),
            FieldsState::MissingCloze | FieldsState::NotetypeNotCloze => Some(Key::NoteMissingCloze),
            FieldsState::FieldNotCloze => Some(Key::NoteNotCloze),
        };
        if let Some(key) = refusal {
            return Err(Failure::new(502, self.msg(key, &[])));
        }
        self.col()?.add_note(&mut note, did).map_err(anki_error)?;
        Ok(note.id.0)
    }
}
