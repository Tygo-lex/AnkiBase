"""Term/definition cards as plain Anki Basic notes. Shared by the deck maker (main.py) and the MCP server."""
import hashlib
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
