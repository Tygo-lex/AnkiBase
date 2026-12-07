import asyncio
import json

import pytest
from starlette.testclient import TestClient

import mcp_server

TOKEN = "t" * 24


class FakeClient:
    def __init__(self):
        self.decks = ["Default"]
        self.notes = []

    async def get_deck_names(self):
        return self.decks

    async def create_deck(self, name):
        self.decks.append(name)

    async def get_model_names(self):
        return ["Basic"]

    async def get_model_field_names(self, model):
        return ["Front", "Back"]

    async def add_note(self, deck, model, fields, tags=None, allow_duplicate=False):
        self.notes.append((deck, fields))
        return len(self.notes)


def call(client, tool, args):
    server = mcp_server.build_server(lambda: client)
    result = asyncio.run(server.call_tool(tool, args))
    content = result[0] if isinstance(result, tuple) else result
    return json.loads(content[0].text)


def test_empty_cards_skipped():
    client = FakeClient()
    out = call(client, "create_term_deck", {"deck": "Bio", "cards": [
        {"term": "cel", "definition": "kleinste eenheid"},
        {"term": "", "definition": "zonder term"},
        {"term": "zonder definitie", "definition": "  "},
    ]})
    assert out == {"deck": "Bio", "added": 1}
    assert client.notes == [("Bio", {"Front": "cel", "Back": "kleinste eenheid"})]
    assert "Bio" in client.decks


def test_only_empty_cards_makes_no_deck():
    client = FakeClient()
    assert call(client, "add_term_cards", {"deck": "Leeg", "cards": [{"term": "", "definition": ""}]})["added"] == 0
    assert "Leeg" not in client.decks and not client.notes


@pytest.mark.parametrize("headers,path", [({}, "/mcp"), ({"Authorization": "Bearer fout"}, "/mcp"),
                                          ({"Authorization": TOKEN}, "/mcp"), ({}, "/fout/mcp")])
def test_no_or_wrong_token_is_401(headers, path):
    with TestClient(mcp_server.make_app(TOKEN, FakeClient)) as http:
        assert http.post(path, headers=headers, json={}).status_code == 401


def test_right_token_passes():
    init = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}
    accept = {"Accept": "application/json, text/event-stream"}
    with TestClient(mcp_server.make_app(TOKEN, FakeClient)) as http:
        assert http.post("/mcp", headers={**accept, "Authorization": f"Bearer {TOKEN}"}, json=init).status_code == 200
        assert http.post(f"/{TOKEN}/mcp", headers=accept, json=init).status_code == 200


def test_scoped_token():
    import time
    t = mcp_server.mint_token(TOKEN, "mijn.profiel", 60)
    assert mcp_server.check_token(TOKEN, t) == (True, "mijn.profiel")
    assert mcp_server.check_token(TOKEN, TOKEN) == (True, None)
    assert mcp_server.check_token("x" * 24, t)[0] is False  # signed with another secret
    assert mcp_server.check_token(TOKEN, t.replace("mijn", "ander"))[0] is False  # profile can't be swapped
    assert mcp_server.check_token(TOKEN, mcp_server.mint_token(TOKEN, "p", -1))[0] is False  # expired
    assert mcp_server.check_token(TOKEN, "v1.9999999999.p.")[0] is False


def test_scoped_token_picks_the_profile_and_is_not_valid_in_the_path():
    seen = []

    def factory():
        seen.append(mcp_server.request_profile.get())
        return FakeClient()
    call_tool = {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "list_decks", "arguments": {}}}
    accept = {"Accept": "application/json, text/event-stream"}
    t = mcp_server.mint_token(TOKEN, "profiel-a", 60)
    with TestClient(mcp_server.make_app(TOKEN, factory)) as http:
        assert http.post("/mcp", headers={**accept, "Authorization": f"Bearer {t}"}, json=call_tool).status_code == 200
        assert http.post(f"/{t}/mcp", headers=accept, json=call_tool).status_code == 401
    assert seen == ["profiel-a"]
