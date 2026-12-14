import pytest
from starlette.testclient import TestClient

from test_anki_cards import CHINESE


class FakeClient:
    def __init__(self):
        self.updated = []

    async def get_deck_names_and_ids(self):
        return {"Chinees": 1700000000001}

    async def find_notes(self, query):
        return [n["noteId"] for n in CHINESE]

    async def get_notes_info(self, ids):
        return [n for n in CHINESE if n["noteId"] in ids]

    async def update_note_fields(self, note_id, fields):
        self.updated.append((note_id, fields))


@pytest.fixture
def http(db, monkeypatch):
    import main
    client = FakeClient()
    main.app.dependency_overrides[main.require_auth] = lambda: {"user_id": 1}
    main.app.dependency_overrides[main.get_anki_client] = lambda: client
    monkeypatch.setattr(main, "get_anki_client", lambda: client)  # called directly by some routes
    yield TestClient(main.app), client
    main.app.dependency_overrides.clear()


def test_fields_choice_and_cards(http):
    api, client = http
    deck = 1700000000001
    default = api.get(f"/api/anki-study/{deck}/fields").json()
    assert default == {"fields": ["Voorkant", "Pinyin", "Betekenis", "Zin", "Extra"], "front": ["Voorkant"], "back": ["Pinyin"]}
    anchor = api.post(f"/api/anki-study/{deck}").json()["quizlet_deck_id"]
    assert [c["id"] for c in api.get(f"/api/quizlet/decks/{anchor}").json()["cards"]] == [1, 4]

    for body in ({"front": [], "back": ["Pinyin"]}, {"front": ["Voorkant"], "back": ["Nope"]}, {"front": ["Voorkant"]}):
        assert api.put(f"/api/anki-study/{deck}/fields", json=body).status_code == 400
    assert api.get(f"/api/anki-study/{deck}/fields").json() == default
    assert api.put("/api/anki-study/5/fields", json={"front": ["a"], "back": ["b"]}).status_code == 404

    body = {"front": ["Voorkant", "Pinyin", "Zin"], "back": ["Betekenis", "Extra"]}
    assert api.put(f"/api/anki-study/{deck}/fields", json=body).json() == {"fields": default["fields"], **body}
    assert api.get(f"/api/anki-study/{deck}/fields").json() == {"fields": default["fields"], **body}
    cards = api.get(f"/api/quizlet/decks/{anchor}").json()["cards"]
    assert [(c["id"], c["front"], c["back"]) for c in cards] == [
        (1, "你好 · nǐ hǎo", "hallo dag"), (2, "谢谢", "dank je"), (4, "我爱你", "ik hou van jou")]
    assert cards[1]["image"].startswith("/api/media-file/x.png?t=")

    r = api.patch(f"/api/quizlet/decks/{anchor}/cards/1", json={"front": "x", "back": "y"})
    assert (r.status_code, r.json()["detail"]) == (409, "Edit this card in the deck maker")
    assert client.updated == []

    # Back to the default: editing works again (note 4 has plain fields).
    api.put(f"/api/anki-study/{deck}/fields", json={"front": ["Voorkant"], "back": ["Pinyin"]})
    r = api.patch(f"/api/quizlet/decks/{anchor}/cards/4", json={"front": "x", "back": "y"})
    assert r.status_code == 200 and client.updated == [(4, {"Zin": "x", "Betekenis": "y"})]
