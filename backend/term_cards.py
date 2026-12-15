"""Term/definition cards as plain Anki Basic notes. Shared by the deck maker (main.py) and the MCP server."""
import hashlib
import re
from typing import Optional

from fastapi import HTTPException

from anki_client import AnkiConnectClient
from maker import image_data


async def basic_model(client: AnkiConnectClient, reverse: bool = False) -> tuple[str, list[str]]:
    """Anki's front/back note type and its field names. Collections made in another language call it
    differently (Basis, Einfach, ...), so fall back to the first plain two-field type."""
    models = await client.get_model_names()
    wanted = "Basic (and reversed card)" if reverse else "Basic"
    if wanted in models:
        return wanted, await client.get_model_field_names(wanted)
    plain = [m for m in models if not any(x in m.lower() for x in ("cloze", "occlusion", "type"))]
    is_reversed = lambda m: any(x in m.lower() for x in ("revers", "omgekeerd", "umgekehrt", "invers"))
    for m in sorted(plain, key=lambda m: (is_reversed(m) != reverse, len(m))):
        fields = await client.get_model_field_names(m)
        if len(fields) == 2:
            return m, fields
    raise HTTPException(status_code=400, detail="No note type with a front and back field found")


LANG_CODE = re.compile(r"^[a-z]{2,3}(_[A-Z]{2})?$")
_ANKIBASE_MODEL = re.compile(r"^AnkiBase \((-|[a-z]{2,3}(?:_[A-Z]{2})?)/(-|[a-z]{2,3}(?:_[A-Z]{2})?)\)( omgekeerd)?$")
ANKIBASE_FIELDS = ["Front", "Back"]
ANKIBASE_CSS = ('.card {\n  font-family: system-ui, -apple-system, "Segoe UI", sans-serif;\n'
                "  font-size: 30px;\n  text-align: center;\n  line-height: 1.4;\n}\n.term {\n  font-size: 1.3em;\n}\n")


def ankibase_model_name(term_lang: Optional[str], definition_lang: Optional[str], reverse: bool) -> str:
    return f"AnkiBase ({term_lang or '-'}/{definition_lang or '-'})" + (" omgekeerd" if reverse else "")


def parse_ankibase_model(name: str) -> Optional[tuple[Optional[str], Optional[str], bool]]:
    """(term language, definition language, reverse) of an `AnkiBase (T/D)` note type name, else None."""
    m = _ANKIBASE_MODEL.match(name or "")
    if not m:
        return None
    return (None if m.group(1) == "-" else m.group(1)), (None if m.group(2) == "-" else m.group(2)), bool(m.group(3))


def ankibase_templates(term_lang: Optional[str], definition_lang: Optional[str], reverse: bool) -> list[dict]:
    term_tts = f"{{{{tts {term_lang}:Front}}}}" if term_lang else ""
    definition_tts = f"{{{{tts {definition_lang}:Back}}}}" if definition_lang else ""
    templates = [{
        "Name": "Card 1",
        "Front": '<div class="term">{{Front}}</div>' + term_tts,
        "Back": '{{FrontSide}}\n\n<hr id=answer>\n\n<div class="definition">{{Back}}</div>' + definition_tts,
    }]
    if reverse:
        templates.append({
            "Name": "Card 2",
            "Front": '<div class="definition">{{Back}}</div>' + definition_tts,
            "Back": '{{FrontSide}}\n\n<hr id=answer>\n\n<div class="term">{{Front}}</div>' + term_tts,
        })
    return templates


async def ensure_ankibase_model(client: AnkiConnectClient, term_lang: Optional[str], definition_lang: Optional[str],
                                reverse: bool) -> str:
    """The AnkiBase note type for these pronunciation languages, created when missing and
    otherwise left as it is. Returns its name."""
    name = ankibase_model_name(term_lang, definition_lang, reverse)
    if name not in await client.get_model_names():
        await client.create_model(name, ANKIBASE_FIELDS, ankibase_templates(term_lang, definition_lang, reverse), ANKIBASE_CSS)
    return name


async def ensure_deck(client: AnkiConnectClient, deck_name: str):
    if deck_name not in await client.get_deck_names():
        await client.create_deck(deck_name)


async def with_image(client: AnkiConnectClient, text: str, data_url: Optional[str]) -> str:
    image = image_data(data_url) if data_url else None
    if not image:
        return text
    ext, payload = image
    name = await client.store_media_file(f"ankibase_{hashlib.sha1(payload.encode()).hexdigest()[:16]}.{ext}", payload)
    return f'{text}<img src="{name}">'


async def add_term_cards(client: AnkiConnectClient, deck: str, cards: list[dict]) -> dict:
    """Add {term, definition} cards to a deck (created when missing). Cards with an empty
    term or definition are skipped. Returns {"deck", "added"}."""
    deck = deck.strip()
    if not deck:
        raise ValueError("deck is empty")
    todo = [(str(c.get("term") or "").strip(), str(c.get("definition") or "").strip()) for c in cards]
    todo = [t for t in todo if t[0] and t[1]]
    if not todo:
        return {"deck": deck, "added": 0}
    await ensure_deck(client, deck)
    model, (front, back) = await basic_model(client)
    added = 0
    for term, definition in todo:
        await client.add_note(deck, model, {front: term, back: definition}, allow_duplicate=True)
        added += 1
    return {"deck": deck, "added": added}
