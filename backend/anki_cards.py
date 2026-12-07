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


def notes_to_cards(notes: list[dict]) -> list[dict]:
    """Anki notes (notesInfo) to Quizlet cards; notes with an empty side are skipped."""
    cards = []
    for n in notes:
        front, back = _side(n, 0), _side(n, 1)
        if not _plain(front) or not _plain(back):
            continue
        img = _IMG.search(front) or _IMG.search(back)
        cards.append({"id": n["noteId"], "front": _plain(front), "back": _plain(back),
                      "image": img.group(1) if img else None, "position": len(cards)})
    return cards
