from database import (
    get_or_create_anki_anchor, anki_deck_id_of_anchor, create_quizlet_deck, get_quizlet_decks,
)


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
