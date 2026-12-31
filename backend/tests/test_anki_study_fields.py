import pytest
from starlette.testclient import TestClient

from test_anki_cards import CHINESE


class FakeClient:
    def __init__(self):
        self.updated = []
        self.learned = []
        self.queries = []

    async def get_deck_names_and_ids(self):
        return {"Chinees": 1700000000001}

    async def find_notes(self, query):
        self.queries.append(query)
        if "-is:new -is:suspended" in query:
            return self.learned
        return [n["noteId"] for n in CHINESE]

    async def get_model_templates(self, model):
        assert model == "Chinees"
        return {"Card 1": {"Front": "{{Voorkant}}{{tts zh_CN voices=Apple_Tingting speed=0.8:cloze:Voorkant}}",
                           "Back": "{{FrontSide}}{{tts nl_NL:Betekenis}}{{tts en_US:Zin}}"}}

    async def get_notes_info(self, ids):
        return [n for n in CHINESE if n["noteId"] in ids]

    async def update_note_fields(self, note_id, fields):
        self.updated.append((note_id, fields))


@pytest.fixture
def http(db, monkeypatch):
    import main
    client = FakeClient()
    for module in (db, main):  # sets belong to a profile
        monkeypatch.setattr(module, "get_active_account", lambda: {"id": 1})
    main.app.dependency_overrides[main.require_auth] = lambda: {"user_id": 1}
    main.app.dependency_overrides[main.get_anki_client] = lambda: client
    monkeypatch.setattr(main, "get_anki_client", lambda: client)  # called directly by some routes
    yield TestClient(main.app), client
    main.app.dependency_overrides.clear()


def test_fields_choice_and_cards(http):
    api, client = http
    deck = 1700000000001
    default = api.get(f"/api/anki-study/{deck}/fields").json()
    assert default == {"fields": ["Voorkant", "Pinyin", "Betekenis", "Zin", "Extra"], "front": ["Voorkant"], "back": ["Pinyin"],
                       "learned_only": True, "learned": 0, "total": 2, "filtered": False, "front_lang": "zh_CN", "back_lang": None}
    anchor = api.post(f"/api/anki-study/{deck}").json()["quizlet_deck_id"]
    assert [c["id"] for c in api.get(f"/api/quizlet/decks/{anchor}").json()["cards"]] == [1, 4]

    for body in ({"front": [], "back": ["Pinyin"]}, {"front": ["Voorkant"], "back": ["Nope"]}, {"front": ["Voorkant"]}):
        assert api.put(f"/api/anki-study/{deck}/fields", json=body).status_code == 400
    assert api.get(f"/api/anki-study/{deck}/fields").json() == default
    assert api.put("/api/anki-study/5/fields", json={"front": ["a"], "back": ["b"]}).status_code == 404

    body = {"front": ["Voorkant", "Pinyin", "Zin"], "back": ["Betekenis", "Extra"]}
    expected = {**default, **body, "total": 3, "back_lang": "nl_NL"}
    assert api.put(f"/api/anki-study/{deck}/fields", json=body).json() == expected
    assert api.get(f"/api/anki-study/{deck}/fields").json() == expected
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


def test_learned_only(http):
    api, client = http
    deck = 1700000000001
    anchor = api.post(f"/api/anki-study/{deck}").json()["quizlet_deck_id"]
    ids = lambda: [c["id"] for c in api.get(f"/api/quizlet/decks/{anchor}").json()["cards"]]
    body = {"front": ["Voorkant", "Pinyin", "Zin"], "back": ["Betekenis", "Extra"]}
    api.put(f"/api/anki-study/{deck}/fields", json=body)

    client.learned = [1, 2]  # fewer than 4 learned notes: everything is used
    info = api.get(f"/api/anki-study/{deck}/fields").json()
    assert (info["learned_only"], info["learned"], info["total"], info["filtered"]) == (True, 2, 3, False)
    assert ids() == [1, 2, 4]
    assert '"deck:Chinees" -is:new -is:suspended' in client.queries

    # Enough learned notes (the fake only knows 3 notes, so lower the bar through more notes).
    import anki_cards
    anki_cards.MIN_LEARNED = 2
    try:
        info = api.get(f"/api/anki-study/{deck}/fields").json()
        assert (info["learned"], info["total"], info["filtered"]) == (2, 3, True)
        assert ids() == [1, 2]
        assert [c["position"] for c in api.get(f"/api/quizlet/decks/{anchor}").json()["cards"]] == [0, 1]

        # Only the learned setting changes; fields and languages stay.
        r = api.put(f"/api/anki-study/{deck}/fields", json={"learned_only": False}).json()
        assert (r["learned_only"], r["filtered"], r["front"], r["back"], r["front_lang"]) == (False, False, body["front"], body["back"], "zh_CN")
        assert ids() == [1, 2, 4]
        r = api.put(f"/api/anki-study/{deck}/fields", json={"learned_only": True}).json()
        assert (r["learned_only"], r["filtered"]) == (True, True) and ids() == [1, 2]
        # More learned cards show up at once.
        client.learned = [1, 2, 4]
        assert ids() == [1, 2, 4]
    finally:
        anki_cards.MIN_LEARNED = 4
    assert api.put(f"/api/anki-study/{deck}/fields", json={}).status_code == 400


def test_old_saved_choice_defaults_to_learned_only(http, db):
    api, _ = http
    import database
    database.set_setting(database._anki_fields_key(1700000000001), '{"front": ["Voorkant"], "back": ["Pinyin"]}')
    assert api.get("/api/anki-study/1700000000001/fields").json()["learned_only"] is True
