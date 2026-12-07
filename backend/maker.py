import re


def parse_paste(text: str) -> list[tuple[str, str]]:
    """Pasted lines to (term, definition): tab wins, then semicolon, then comma."""
    rows = []
    for line in text.splitlines():
        if not line.strip():
            continue
        for sep in ("\t", ";", ","):
            if sep in line:
                term, definition = line.split(sep, 1)
                rows.append((term.strip(), definition.strip()))
                break
    return rows


def is_simple_note(note: dict) -> bool:
    if "cloze" in note.get("modelName", "").lower() or note.get("modelType") == 1:
        return False
    return len(note["fields"]) == 2


def image_data(data_url: str) -> tuple[str, str] | None:
    """data:image/png;base64,... to (extension, base64 payload)."""
    match = re.match(r"data:image/([a-zA-Z0-9.+-]+);base64,(.+)$", data_url, re.S)
    if not match:
        return None
    ext = "jpg" if match.group(1) == "jpeg" else match.group(1).split("+")[0]
    return ext, match.group(2)
