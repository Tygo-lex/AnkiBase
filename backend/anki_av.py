"""
Sound and text-to-speech tags of a card side, as Anki numbers them.

Anki's renderer replaces every `[sound:file]` and `{{tts ...}}` of a side by a play marker,
`[anki:play:q:N]` (`a` for the answer), and returns the tags in that order. The reviewer
(AnkiConnect's guiCurrentCard) only gives the text, so the tags are found here:

- raw `[anki:tts lang=…]text[/anki:tts]` in the text is extracted like Anki does (in order,
  together with the `[sound:]` tags) and replaced by its marker;
- when the engine already replaced the tags by markers, the card's template is rendered
  (the part of Anki's template language that decides what a side plays) and the tags come
  from that output. They are only used when they fit the markers in the text.

A plain `[sound:file]` stays in the text (the web UI plays those from the text, as before);
it still counts for the numbering.
"""
from __future__ import annotations

import html as htmllib
import re
from typing import Optional

_TTS = re.compile(r"\[anki:tts\s*([^\]]*)\](.*?)\[/anki:tts\]", re.S)
_SOUND = re.compile(r"\[sound:([^\]]+)\]")
_PLAY = re.compile(r"\[anki:play:([qa]):(\d+)\]")
_TAG = re.compile(r"\[anki:tts[^\]]*\]|\[/anki:tts\]|\[sound:[^\]]+\]|\[anki:play:[qa]:\d+\]")
_OPTION = re.compile(r'([^\]\s=]+)=("[^"]*"|[^\]\s"]*)')
_BREAKS = re.compile(r"<br\s*/?>|</?div>|</?p>|</?li>|</?tr>|</?h\d>", re.I)
_HTML = re.compile(r"<!--.*?-->|<style.*?>.*?</style>|<script.*?>.*?</script>|<.*?>", re.S | re.I)


def _tts_text(html: str, blank: str = "blank") -> str:
    """The text a TTS tag reads: line breaks as spaces, tags gone, entities decoded."""
    return htmllib.unescape(_HTML.sub("", _BREAKS.sub(" ", html))).replace("[...]", blank)


def _tts_tag(options: str, content: str) -> Optional[dict]:
    opts = {k: v.strip('"') for k, v in _OPTION.findall(options)}
    lang = opts.get("lang", "")
    if not lang:  # Anki shows an error instead of playing
        return None
    try:
        speed = float(opts.get("speed", 1.0))
    except ValueError:
        speed = 1.0
    return {"type": "tts", "text": _tts_text(content, opts.get("cloze_blank", "blank")), "lang": lang,
            "voices": [v for v in opts.get("voices", "").split(",") if v], "speed": speed}


def has_markers(html: str) -> bool:
    return bool(_PLAY.search(html))


def marker_count(html: str) -> int:
    idx = [int(m.group(2)) for m in _PLAY.finditer(html)]
    return max(idx) + 1 if idx else 0


def extract(html: str, side: str) -> tuple[str, list[dict]]:
    """Raw TTS tags and sounds of a side's text, numbered in order: the text with each TTS
    tag replaced by its play marker, and the tags. A side that already has play markers is
    left as it is (its tags are unknown here)."""
    if has_markers(html) or ("[anki:tts" not in html and "[sound:" not in html):
        return _strip_stray_tts(html), []
    tags: list[dict] = []
    text = re.sub(r"\[sound:([^\]]+)\]|\[anki:tts\s*([^\]]*)\](.*?)\[/anki:tts\]",
                  lambda m: _numbered(m, tags, side), html, flags=re.S)
    return text, tags


def _numbered(m: re.Match, tags: list[dict], side: str) -> str:
    if m.group(1) is not None:
        tags.append({"type": "sound", "file": htmllib.unescape(m.group(1))})
        return m.group(0)
    tag = _tts_tag(m.group(2), m.group(3))
    if tag is None:
        return ""
    tags.append(tag)
    return f"[anki:play:{side}:{len(tags) - 1}]"


def _strip_stray_tts(html: str) -> str:
    """No raw TTS text may stay visible: unnumbered tags (next to markers) are dropped."""
    return re.sub(r"\[anki:tts[^\]]*\]|\[/anki:tts\]", "", html) if "[anki:tts" in html else html


# --- from the card's template ------------------------------------------------------------

def _cloze(text: str, ord_: int, question: bool, only: bool = False) -> str:
    def one(m: re.Match) -> str:
        n, body, hint = int(m.group(1)), m.group(2), m.group(3)
        if n != ord_ + 1:
            return "" if only else body
        if question:
            return f'<span class=cloze>[{hint or "..."}]</span>'
        return f"<span class=cloze>{body}</span>"
    return re.sub(r"\{\{c(\d+)::(.*?)(?:::(.*?))?\}\}", one, text, flags=re.S)


def _filter(name: str, value: str, ctx: dict) -> str:
    name = name.strip()
    if name.startswith("tts "):
        return f"[anki:tts lang={name[4:].strip()}]{value}[/anki:tts]"
    if name == "text":
        return _tts_text(value, "[...]")
    if name in ("cloze", "cloze-only"):
        return _cloze(value, ctx.get("ord") or 0, ctx["question"], only=name == "cloze-only")
    if name in ("hint", "type"):
        return ""
    if name in ("kana", "kanji", "furigana"):
        pick = {"kana": r"\2", "kanji": r"\1", "furigana": r"\1"}[name]
        return re.sub(r" ?([^ >]+?)\[(.+?)\]", pick, value)
    return value


def render(template: str, fields: dict, ctx: dict, front: str = "") -> str:
    """The text of one side of a template with Anki's raw tags, enough of the template
    language for what is played: fields, filters, `{{FrontSide}}` and conditional sections."""
    section = re.compile(r"\{\{([#^])\s*([^}]+?)\s*\}\}(.*?)\{\{/\s*\2\s*\}\}", re.S)

    def block(m: re.Match) -> str:
        present = bool(_TAG.sub("", _HTML.sub("", fields.get(m.group(2), ""))).strip())
        return render(m.group(3), fields, ctx, front) if present == (m.group(1) == "#") else ""

    def token(m: re.Match) -> str:
        parts = [p.strip() for p in m.group(1).split(":")]
        field, filters = parts[-1], parts[:-1]
        if m.group(1).lstrip().startswith(("!", "/", "#", "^")):
            return ""
        value = front if field == "FrontSide" else fields.get(field, "")
        for f in reversed(filters):
            value = _filter(f, value, ctx)
        return value

    return re.sub(r"\{\{([^{}]*)\}\}", token, section.sub(block, template))


async def from_template(client, cur: dict) -> Optional[dict]:
    """The tags of both sides from the card's template, or None when it can't be found."""
    try:
        model = cur.get("modelName", "")
        templates = await client.request("modelTemplates", modelName=model)
        fields = {k: v.get("value", "") for k, v in (cur.get("fields") or {}).items()}
        name, ord_ = cur.get("template"), cur.get("ord")
        if name not in templates:
            if ord_ is None:
                ord_ = ((await client.request("cardsInfo", cards=[cur["cardId"]])) or [{}])[0].get("ord")
            names = list(templates)
            name = names[ord_] if ord_ is not None and ord_ < len(names) else (names[0] if len(names) == 1 else None)
        if name is None:
            return None
        tpl = templates[name]
        if ord_ is None and "cloze:" in tpl["Front"] + tpl["Back"]:
            ord_ = ((await client.request("cardsInfo", cards=[cur["cardId"]])) or [{}])[0].get("ord")
            if ord_ is None:
                return None
        front = render(tpl["Front"], fields, {"ord": ord_, "question": True})
        back = render(tpl["Back"], fields, {"ord": ord_, "question": False}, front)
        return {"q": extract(front, "q")[1], "a": extract(back, "a")[1]}
    except Exception:
        return None


async def av_for_card(client, cur: dict) -> tuple[str, str, Optional[dict]]:
    """(question, answer, av) of a reviewer card: the texts without raw TTS tags and
    {"q": [...], "a": [...]} in the order of the play markers (None when they can't be told)."""
    raw = {"q": cur.get("question", ""), "a": cur.get("answer", "")}
    texts, tags = {}, {}
    for side, html in raw.items():
        texts[side], tags[side] = extract(html, side)
    unknown = [side for side, html in raw.items() if has_markers(html)]
    if unknown:
        derived = await from_template(client, cur)
        for side in unknown:
            if not derived or len(derived[side]) != marker_count(texts[side]):
                return texts["q"], texts["a"], None
            tags[side] = derived[side]
    return texts["q"], texts["a"], {"q": tags["q"], "a": tags["a"]}
