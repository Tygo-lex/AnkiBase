# Quizlet-modi op Anki-decks en deckmaker: bouwplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Anki-decks oefenen in de Quizlet-modi en Anki-decks maken/bewerken met een simpele (Quizlet) en geavanceerde (Anki) editor, plus een Docker-build via GitHub Actions.

**Architecture:** Een Anki-deck krijgt een "anker"-rij in `quizlet_decks` (`url = 'anki:<deck_id>'`). Zo blijven Learn-voortgang, sterren en reviews in de bestaande tabellen werken, terwijl `GET /api/quizlet/decks/{id}` voor ankers de kaarten live uit Anki leest (kaart-id = Anki note-id). De deckmaker praat via nieuwe `/api/maker/...`-endpoints met de Anki-engine via `AnkiConnectClient`.

**Tech Stack:** FastAPI (backend/main.py, database.py, anki_client.py), React + TypeScript + Vite (frontend), pytest, GitHub Actions + ghcr.io.

**Spec:** `docs/superpowers/specs/2026-12-07-quizlet-modi-en-deckmaker-design.md`

## Global Constraints

- In de Anki-collectie alleen standaard notities, notitietypes en media. Geen eigen velden of tags voor administratie.
- Bestaande API-endpoints houden hun gedrag voor bestaande data. Alleen ankers (`url LIKE 'anki:%'`) gedragen zich anders, en die bestaan alleen in de fork.
- Quizlet-modi op Anki-decks roepen nooit `answer_card` aan; de planning verandert niet.
- Bewerken past bestaande notities aan via `update_note_fields`; nooit verwijderen en opnieuw aanmaken.
- Nieuwe teksten in de UI via i18n-sleutels in `frontend/src/locales/en.json` (Nederlands volgt later in een apart project).
- Eerst alleen web; de iOS-app wordt niet aangepast.

## Review Focus

1. Anki-deck met notities met lege voor- of achterkant → die notities overslaan, niet crashen (test in Task 2).
2. Deck met subdecks (`Taal::Frans`) → alleen notities met kaarten in dat deck, inclusief subdecks, zoals Anki's `deck:` zoekopdracht (test in Task 2).
3. Plakken met gemengde scheidingstekens of lege regels → lege regels negeren, eerste tab, anders `;`, anders `,` per regel (test in Task 4).
4. Ankers verschijnen niet in de Quizlet-setlijst (`GET /api/quizlet/decks`) (test in Task 1).
5. Twee keer achter elkaar het anker opvragen voor hetzelfde deck → dezelfde id, geen dubbele rij (test in Task 1).

---

### Task 1: Anker-rijen en de instelling per profiel

**Files:**
- Modify: `backend/database.py` (bij de quizlet-functies, rond `create_quizlet_deck` r. 1095)
- Modify: `backend/main.py` (nieuwe routes bij de quizlet-routes, rond r. 2182; filter in `quizlet_list_decks` r. 2191)
- Create: `backend/tests/test_anki_anchor.py`, `backend/tests/conftest.py` (zet `ANKIBASE_DB` op een tijdelijk bestand en roept de init van database.py aan)

**Interfaces:**
- Produces: `get_or_create_anki_anchor(anki_deck_id: int, title: str) -> int` en `anki_deck_id_of_anchor(quizlet_deck_id: int) -> Optional[int]` in database.py.
- Produces: `GET /api/settings/quizlet-on-anki` → `{"enabled": bool}`, `PUT` met `{"enabled": bool}`; opgeslagen met `set_setting(f"quizlet_on_anki:{container_id}", "1"|"0")`, standaard aan.
- Produces: `POST /api/anki-study/{anki_deck_id}` → `{"quizlet_deck_id": int}`.

- [ ] **Step 1: Tests schrijven**

```python
def test_anchor_is_stable(db):
    a = get_or_create_anki_anchor(1700000000001, "Frans")
    assert get_or_create_anki_anchor(1700000000001, "Frans") == a
    assert anki_deck_id_of_anchor(a) == 1700000000001

def test_normal_deck_is_not_anchor(db):
    d = create_quizlet_deck("Set", "https://quizlet.com/x", [{"front": "a", "back": "b"}])
    assert anki_deck_id_of_anchor(d) is None

def test_anchor_hidden_from_list(db):
    get_or_create_anki_anchor(1700000000001, "Frans")
    assert all(not (d.get("url") or "").startswith("anki:") for d in get_quizlet_decks())
```

- [ ] **Step 2:** `cd backend && python -m pytest tests/test_anki_anchor.py -v` → FAIL (functies bestaan niet).
- [ ] **Step 3:** Functies implementeren (anker scoped op `get_active_account()` zoals `create_quizlet_deck`), filter `url NOT LIKE 'anki:%'` in de lijstquery, de drie routes toevoegen (`require_auth`).
- [ ] **Step 4:** pytest → PASS.
- [ ] **Step 5:** `git commit -m "feat: anker voor Quizlet-modi op Anki-decks en instelling per profiel"`

### Task 2: Kaarten van een anker live uit Anki

**Files:**
- Create: `backend/anki_cards.py` (pure functie, testbaar zonder Anki)
- Modify: `backend/main.py` (`GET /api/quizlet/decks/{deck_id}` r. 2196, `PATCH .../cards/{card_id}` r. 2243, `POST .../review`)
- Create: `backend/tests/test_anki_cards.py`

**Interfaces:**
- Produces: `notes_to_cards(notes: list[dict]) -> list[dict]` met uitvoer `{"id": noteId, "front": str, "back": str, "image": Optional[str], "position": int}`; voorkant = veld met `order` 0, achterkant = veld met `order` 1, HTML/`[sound:]` weg, eerste `<img src>` als `image`.

- [ ] **Step 1: Tests schrijven**

```python
N = lambda i, a, b: {"noteId": i, "fields": {"Front": {"value": a, "order": 0}, "Back": {"value": b, "order": 1}}}

def test_basic():
    assert notes_to_cards([N(1, "<b>hond</b>", "dog[sound:x.mp3]")])[0] == {"id": 1, "front": "hond", "back": "dog", "image": None, "position": 0}

def test_skips_empty_side():
    assert notes_to_cards([N(1, "hond", ""), N(2, "kat", "cat")])[0]["id"] == 2

def test_image():
    assert notes_to_cards([N(1, 'hond<img src="h.jpg">', "dog")])[0]["image"] == "h.jpg"
```

- [ ] **Step 2:** pytest → FAIL.
- [ ] **Step 3:** `notes_to_cards` implementeren. In de GET-route: is het een anker, dan `find_notes(f'"deck:{naam}"')` (naam via `get_deck_names_and_ids`), `get_notes_info`, `notes_to_cards`. Afbeeldingen via de bestaande media-route van de frontend (zoals `study/media.ts` doet). PATCH op een anker → `update_note_fields` op de eerste twee velden. Review op een anker schrijft alleen in `quizlet_reviews`, nooit `answer_card`.
- [ ] **Step 4:** pytest → PASS. Handmatig: anker voor een deck met subdeck opvragen, kaarten van subdecks zitten erbij.
- [ ] **Step 5:** `git commit -m "feat: Quizlet-modi lezen Anki-kaarten live"`

### Task 3: Modusbalk bij Anki-decks en schakelaar in instellingen

**Files:**
- Modify: `frontend/src/api.ts` (nieuwe `ankiStudy.open(deckId)`, `settingsApi.quizletOnAnki.get/set`)
- Modify: `frontend/src/components/Study.tsx` (balk boven de reviewer als instelling aan is)
- Modify: `frontend/src/components/settings/StudyingSection.tsx` (schakelaar)
- Modify: `frontend/src/components/QuizletStudy.tsx` ("Back to Decks" gaat terug naar `/anki/<id>/study` als de set een anker is; edit-knop verborgen voor afbeeldingen)
- Modify: `frontend/src/locales/en.json`

**Interfaces:**
- Consumes: de drie routes uit Task 1.

- [ ] **Step 1:** Balk bouwen met dezelfde zes knoppen en iconen als `QuizletStudy` (hergebruik de component of het knoppenrooster daaruit, niet kopiëren). Klik → `ankiStudy.open(deckId)` → `navigate(/quizlet/<id>/study?mode=<modus>)`.
- [ ] **Step 2:** Schakelaar in StudyingSection, standaard aan.
- [ ] **Step 3:** `cd frontend && npm run build && npm run lint` → geen fouten.
- [ ] **Step 4:** Handmatig in `npm run dev` tegen een draaiende backend: balk zichtbaar, Learn op een Anki-deck werkt, schakelaar uit verbergt de balk, Anki-planning onveranderd (due-aantallen voor en na gelijk).
- [ ] **Step 5:** `git commit -m "feat: Quizlet-modusbalk bij Anki-decks"`

### Task 4: Deckmaker backend

**Files:**
- Create: `backend/maker.py` (pure helpers)
- Modify: `backend/anki_client.py` (`delete_notes(note_ids)`, `store_media_file(filename, data_b64) -> str` via `request("deleteNotes"/"storeMediaFile")`; controleer eerst dat anki-cli deze acties kent)
- Modify: `backend/main.py` (routes)
- Create: `backend/tests/test_maker.py`

**Interfaces:**
- Produces: `parse_paste(text: str) -> list[tuple[str, str]]`; `is_simple_note(note: dict) -> bool` (precies twee velden).
- Produces: `GET /api/maker/decks/{deck_name}` → `{"deck": str, "notes": [{"note_id", "model", "fields": {naam: waarde}, "tags": [...], "simple": bool}]}`.
- Produces: `POST /api/maker/decks/{deck_name}/simple` met `{"rows": [{"note_id": Optional[int], "term": str, "definition": str, "term_image": Optional[str], "definition_image": Optional[str]}], "deleted": [int], "reverse": bool}` → `{"note_ids": [...]}`. Nieuw = `add_note` met notitietype `Basic` (of `Basic (and reversed card)` bij `reverse`), bestaand = `update_note_fields`. Afbeeldingen (data-URL) via `store_media_file` en als `<img src="...">` achter de tekst.
- Produces: `GET /api/maker/models` → `{naam: [veldnamen]}`; `POST /api/maker/notes` met `{"deck", "model", "fields", "tags"}` en `PUT /api/maker/notes/{note_id}` met `{"fields", "tags"}`.

- [ ] **Step 1: Tests schrijven**

```python
def test_parse_paste():
    assert parse_paste("hond\tdog\n\nkat;cat\nmuis,mouse") == [("hond", "dog"), ("kat", "cat"), ("muis", "mouse")]

def test_parse_paste_tab_wins():
    assert parse_paste("a, b\tc") == [("a, b", "c")]

def test_is_simple():
    assert is_simple_note({"fields": {"Front": {}, "Back": {}}})
    assert not is_simple_note({"fields": {"Text": {}, "Extra": {}, "X": {}}})
```

- [ ] **Step 2:** pytest → FAIL.
- [ ] **Step 3:** Helpers en routes implementeren (`require("import")` voor schrijven, zoals `quizlet_save_deck`). Deck aanmaken met `create_deck` als het niet bestaat.
- [ ] **Step 4:** pytest → PASS. Handmatig met curl: deck maken, notitie bewerken, controleren in `get_notes_info` dat de note-id gelijk bleef.
- [ ] **Step 5:** `git commit -m "feat: deckmaker-API"`

### Task 5: Deckmaker frontend (simpel en geavanceerd)

**Files:**
- Create: `frontend/src/components/maker/DeckMaker.tsx` (pagina, schakelaar Simpel/Geavanceerd), `maker/SimpleEditor.tsx`, `maker/AdvancedEditor.tsx`
- Modify: `frontend/src/App.tsx` (routes `maker` en `maker/:deck`), `frontend/src/components/Decks.tsx` (knop "Nieuw deck" en "Bewerken" per Anki-deck), `frontend/src/api.ts`, `frontend/src/locales/en.json`

**Interfaces:**
- Consumes: routes uit Task 4, `ankiStudy.open` uit Task 3.

- [ ] **Step 1:** SimpleEditor zoals de StudyGo-schermafbeelding in de spec: titel, beschrijving, Importeren (plakveld dat `parse_paste`-regels volgt), wisselknop, genummerde rijen met term/definitie en afbeelding links/rechts, rij verwijderen, slepen om te ordenen (HTML5 drag-and-drop, geen nieuwe dependency), knoppen "Aanmaken" en "Maken en oefenen" (die laatste → `ankiStudy.open` → Learn). Notities met `simple: false` tonen als alleen-lezen rij met "Open in geavanceerd".
- [ ] **Step 2:** AdvancedEditor: notitietype kiezen (`/api/maker/models`), alle velden als tekstvak, tags, deck/subdeck kiezen, lijst van bestaande notities om te bewerken. Cloze werkt via het notitietype Cloze en `{{c1::...}}` in het veld.
- [ ] **Step 3:** `npm run build && npm run lint` → geen fouten.
- [ ] **Step 4:** Handmatig: deck maken in Simpel, openen in Geavanceerd en andersom, synchroniseren naar de syncserver en controleren dat Anki op iOS het deck toont.
- [ ] **Step 5:** `git commit -m "feat: deckmaker met simpele en geavanceerde modus"`

### Task 6: GitHub Actions: tests en Docker-image

**Files:**
- Create: `.github/workflows/build.yml`
- Modify: `Dockerfile` (label `org.opencontainers.image.source` naar `https://github.com/Tygo-lex/AnkiBase`)

- [ ] **Step 1:** Workflow op push naar `main` en op pull requests: job `test` (Python 3.11, `pip install -r backend/requirements.txt pytest`, `pytest backend/tests`; Node 20, `npm ci && npm run build` in `frontend`), job `docker` (alleen push naar main, na `test`): `docker/login-action` naar ghcr.io met `GITHUB_TOKEN`, `docker/build-push-action` naar `ghcr.io/tygo-lex/ankibase:latest` en `:sha-<kort>`. `permissions: packages: write`.
- [ ] **Step 2:** Pushen en `gh run watch` → beide jobs groen.
- [ ] **Step 3:** `git commit -m "ci: tests en Docker-image naar ghcr.io"`

Daarna op de server: in `~/ankibase/docker-compose.yml` het image naar `ghcr.io/tygo-lex/ankibase:latest` zetten, `docker compose pull && docker compose up -d`.
