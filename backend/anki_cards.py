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
