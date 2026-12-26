import pytest
from starlette.testclient import TestClient

from anki_client import AnkiError
from term_cards import ankibase_model_name, ankibase_templates, parse_ankibase_model, ANKIBASE_CSS


def note(i, model, front="a", back="b"):
    return {"noteId": i, "modelName": model, "modelType": 0, "tags": [],
            "fields": {"Front": {"value": front, "order": 0}, "Back": {"value": back, "order": 1}}}


class FakeClient:
    def __init__(self, notes=(), models=None):
        self.notes = {n["noteId"]: n for n in notes}
        self.models = models or {"Basic": 1, "Basic (and reversed card)": 2}
        self.created, self.added, self.switched, self.updated, self.deleted = [], [], [], [], []
        self.switch_fails = False

    async def get_deck_names(self):
        return ["D"]

    async def delete_notes(self, ids):
        self.deleted += ids

    async def get_model_names(self):
        return list(self.models)

    async def get_model_field_names(self, name):
        return ["Front", "Back"]

    async def get_model_templates(self, name):
        return {f"Card {i + 1}": {} for i in range(self.models[name])}

    async def create_model(self, name, fields, templates, css):
        self.created.append((name, fields, templates, css))
        self.models[name] = len(templates)

    async def get_notes_info(self, ids):
        return [self.notes[i] for i in ids if i in self.notes]

    async def find_notes(self, query):
        return list(self.notes)

    async def add_note(self, deck, model, fields, tags=None, allow_duplicate=False):
        self.added.append((deck, model, fields))
        return 100 + len(self.added)

    async def update_note_model(self, note_id, model, fields):
        if self.switch_fails:
            raise AnkiError("compatibilityError")
        self.switched.append((note_id, model, fields))
        self.notes[note_id] = note(note_id, model)

    async def update_note_fields(self, note_id, fields):
        self.updated.append((note_id, fields))


def api_with(monkeypatch, client):
    import main
    main.app.dependency_overrides[main.require_auth] = lambda: {"user_id": 1, "is_admin": True}
    main.app.dependency_overrides[main.get_anki_client] = lambda: client
    return TestClient(main.app)


@pytest.fixture(autouse=True)
def _clear():
    yield
    import main
    main.app.dependency_overrides.clear()


def test_model_names_and_templates():
    assert ankibase_model_name(None, None, False) == "AnkiBase (-/-)"
    assert ankibase_model_name("zh_CN", None, False) == "AnkiBase (zh_CN/-)"
    assert ankibase_model_name("zh_CN", "nl_NL", True) == "AnkiBase (zh_CN/nl_NL) omgekeerd"
    assert parse_ankibase_model("AnkiBase (zh_CN/-) omgekeerd") == ("zh_CN", None, True)
    assert parse_ankibase_model("AnkiBase (-/nl)") == (None, "nl", False)
    assert parse_ankibase_model("Basic") is None
    one = ankibase_templates("zh_CN", None, False)
    assert one == [{"Name": "Card 1", "Front": '<div class="term">{{Front}}</div>{{tts zh_CN:Front}}',
                    "Back": '{{FrontSide}}\n\n<hr id=answer>\n\n<div class="definition">{{Back}}</div>'}]
    two = ankibase_templates("zh_CN", "nl_NL", True)
    assert two[0]["Back"].endswith("{{tts nl_NL:Back}}")
    assert two[1] == {"Name": "Card 2", "Front": '<div class="definition">{{Back}}</div>{{tts nl_NL:Back}}',
                      "Back": '{{FrontSide}}\n\n<hr id=answer>\n\n<div class="term">{{Front}}</div>{{tts zh_CN:Front}}'}
    assert ANKIBASE_CSS.startswith(".card {\n  font-family: system-ui") and ANKIBASE_CSS.endswith(".term {\n  font-size: 1.3em;\n}\n")


def test_new_rows_create_model_once(monkeypatch):
    client = FakeClient()
    api = api_with(monkeypatch, client)
    body = {"rows": [{"term": "x", "definition": "y"}, {"term": "z", "definition": "w"}],
            "reverse": True, "languages": {"term": "zh_CN", "definition": None}}
    assert api.post("/api/maker/decks/D/simple", json=body).json() == {"note_ids": [101, 102]}
    assert [c[0] for c in client.created] == ["AnkiBase (zh_CN/-) omgekeerd"]
    assert client.created[0][1] == ["Front", "Back"] and len(client.created[0][2]) == 2
    assert client.added[0] == ("D", "AnkiBase (zh_CN/-) omgekeerd", {"Front": "x", "Back": "y"})
    # Exists now: reused unchanged.
    api.post("/api/maker/decks/D/simple", json=body)
    assert len(client.created) == 1
    # No languages given: AnkiBase (-/-)
    api.post("/api/maker/decks/D/simple", json={"rows": [{"term": "x", "definition": "y"}]})
    assert client.added[-1][1] == "AnkiBase (-/-)"


@pytest.mark.parametrize("languages", [{"term": "zh-CN"}, {"definition": "NL"}, {"term": "zh_cn"}, {"term": ""}])
def test_invalid_language(monkeypatch, languages):
    api = api_with(monkeypatch, FakeClient())
    r = api.post("/api/maker/decks/D/simple", json={"rows": [], "languages": languages})
    assert r.status_code == 400


def test_existing_rows_switch_keeping_reverseness(monkeypatch):
    client = FakeClient([note(1, "Basic"), note(2, "Basic (and reversed card)"), note(3, "AnkiBase (-/-)"),
                         note(4, "Mijn type"), note(5, "AnkiBase (zh_CN/nl_NL)")],
                        {"Basic": 1, "Basic (and reversed card)": 2, "AnkiBase (-/-)": 1, "AnkiBase (zh_CN/nl_NL)": 1})
    api = api_with(monkeypatch, client)
    rows = [{"note_id": i, "term": f"t{i}", "definition": f"d{i}"} for i in range(1, 6)]
    r = api.post("/api/maker/decks/D/simple", json={"rows": rows, "languages": {"term": "zh_CN", "definition": "nl_NL"}})
    assert r.json() == {"note_ids": [1, 2, 3, 4, 5]}
    assert [(i, m) for i, m, _ in client.switched] == [
        (1, "AnkiBase (zh_CN/nl_NL)"), (2, "AnkiBase (zh_CN/nl_NL) omgekeerd"), (3, "AnkiBase (zh_CN/nl_NL)")]
    assert client.switched[0][2] == {"Front": "t1", "Back": "d1"}
    assert client.updated == [(1, {"Front": "t1", "Back": "d1"}), (2, {"Front": "t2", "Back": "d2"}),
                              (3, {"Front": "t3", "Back": "d3"}), (4, {"Front": "t4", "Back": "d4"}),
                              (5, {"Front": "t5", "Back": "d5"})]  # 5 already has the target type: untouched


def test_switch_failure_falls_back_to_fields(monkeypatch):
    client = FakeClient([note(1, "Basic")])
    client.switch_fails = True
    api = api_with(monkeypatch, client)
    r = api.post("/api/maker/decks/D/simple", json={"rows": [{"note_id": 1, "term": "a", "definition": "b"}]})
    assert r.status_code == 200 and client.updated == [(1, {"Front": "a", "Back": "b"})]


def test_deck_languages(monkeypatch):
    client = FakeClient([note(1, "AnkiBase (zh_CN/-)"), note(2, "AnkiBase (zh_CN/-) omgekeerd"), note(3, "AnkiBase (-/nl_NL)"),
                         note(4, "Basic")])
    api = api_with(monkeypatch, client)
    r = api.get("/api/maker/decks/D").json()
    assert r["languages"] == {"term": "zh_CN", "definition": None}
    assert [n["simple"] for n in r["notes"]] == [True] * 4
    assert api_with(monkeypatch, FakeClient([note(1, "Basic")])).get("/api/maker/decks/D").json()["languages"] == {"term": None, "definition": None}
