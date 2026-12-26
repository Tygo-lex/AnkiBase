import re
from typing import Optional

_IMG = re.compile(r'<img[^>]+src=["\']([^"\']+)["\']', re.I)


def _plain(html: str) -> str:
    text = re.sub(r"\[sound:[^\]]*\]", "", html)
    text = re.sub(r"<br\s*/?>", " ", text, flags=re.I)
    text = re.sub(r"<[^>]+>", "", text)
    return text.replace("&nbsp;", " ").strip()


def _side(note: dict, order: int) -> str:
    return next((f["value"] for f in note["fields"].values() if f["order"] == order), "")


def _field_names(note: dict) -> list[str]:
    return [name for name, _ in sorted(note["fields"].items(), key=lambda kv: kv[1]["order"])]


def deck_fields(notes: list[dict], saved: Optional[dict] = None) -> dict:
    """The fields of the note types used in a deck (most-used note type first, no duplicates)
    and the term / definition choice: `saved` ({"front": [...], "back": [...]}) while its
    fields still exist and each side has one, else the first two fields of the most-used note
    type. Returns {"fields", "front", "back", "is_default"}."""
    models: dict[str, list[str]] = {}
    used: dict[str, int] = {}
    for n in notes:
        model = n.get("modelName", "")
        models.setdefault(model, _field_names(n))
        used[model] = used.get(model, 0) + 1
    order = sorted(models, key=lambda m: -used[m])  # stable: the first one seen wins a tie
    fields: list[str] = []
    for model in order:
        fields += [f for f in models[model] if f not in fields]
    main = models[order[0]] if order else []
    default = {"front": main[:1], "back": main[1:2]}
    kept = {side: [f for f in (saved or {}).get(side, []) if f in fields] for side in ("front", "back")}
    choice = kept if kept["front"] and kept["back"] else default
    return {"fields": fields, "front": choice["front"], "back": choice["back"], "is_default": choice == default}


def _chosen(note: dict, names: list[str]) -> tuple[str, Optional[str]]:
    values = [note["fields"][n]["value"] for n in names if n in note["fields"]]
    text = " · ".join(t for t in (_plain(v) for v in values) if t)
    image = next((m.group(1) for m in map(_IMG.search, values) if m), None)
    return text, image


def notes_to_cards(notes: list[dict], saved: Optional[dict] = None) -> list[dict]:
    """Anki notes (notesInfo) to Quizlet cards; notes with an empty side are skipped.
    Without a choice of fields (`saved`, see deck_fields) a side is the note's first / second
    field; otherwise it is the chosen fields the note has, joined with " · "."""
    info = deck_fields(notes, saved)
    cards = []
    for n in notes:
        if info["is_default"]:
            front, back = _side(n, 0), _side(n, 1)
            img = _IMG.search(front) or _IMG.search(back)
            front, back, image = _plain(front), _plain(back), img.group(1) if img else None
        else:
            front, front_image = _chosen(n, info["front"])
            back, back_image = _chosen(n, info["back"])
            image = front_image or back_image
        if not front or not back:
            continue
        cards.append({"id": n["noteId"], "front": front, "back": back, "image": image, "position": len(cards)})
    return cards


MIN_LEARNED = 4  # fewer learned notes than this and the Quizlet modes use every note (Learn/Test need distractors)


def select_cards(cards: list[dict], learned_ids: set[int], learned_only: bool = True) -> tuple[list[dict], dict]:
    """The cards the Quizlet modes get: only the learned notes' when `learned_only` and at least
    MIN_LEARNED of them are learned, else all. Returns (cards, {"learned", "total", "filtered"}),
    where learned and total count the notes with both sides filled in."""
    learned = [c for c in cards if c["id"] in learned_ids]
    filtered = learned_only and len(learned) >= MIN_LEARNED
    chosen = learned if filtered else cards
    chosen = [{**c, "position": i} for i, c in enumerate(chosen)]
    return chosen, {"learned": len(learned), "total": len(cards), "filtered": filtered}


_TTS = re.compile(r"\{\{\s*tts\s+([^\s:}]+)([^}]*)\}\}")


def main_model(notes: list[dict]) -> Optional[str]:
    """The note type most notes use (the first one seen wins a tie)."""
    used: dict[str, int] = {}
    for n in notes:
        used[n.get("modelName", "")] = used.get(n.get("modelName", ""), 0) + 1
    return max(used, key=lambda m: used[m]) if used else None


def tts_languages(templates: dict, front: list[str], back: list[str]) -> dict:
    """The TTS language of each side from a note type's templates ({name: {"Front", "Back"}}):
    the language of the first {{tts LANG[ options]:FIELD}} whose FIELD (the part after the last
    colon, so `cloze:Text` counts as Text) is one of that side's fields."""
    found: dict[str, Optional[str]] = {"front_lang": None, "back_lang": None}
    for template in (templates or {}).values():
        for html in (template.get("Front", ""), template.get("Back", "")):
            for lang, rest in _TTS.findall(html or ""):
                if ":" not in rest:
                    continue
                field = rest.rsplit(":", 1)[1].strip()
                for key, side in (("front_lang", front), ("back_lang", back)):
                    if found[key] is None and field in side:
                        found[key] = lang
    return found
