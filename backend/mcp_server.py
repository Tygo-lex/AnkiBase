"""MCP server for AnkiBase: Anki tools over streamable HTTP at /mcp (python -m mcp_server).

Needs MCP_TOKEN: callers send `Authorization: Bearer <token>`, or use /<token>/mcp as the URL.
The chat's CLIs get a short-lived token of their own, made by mint_token(): it names the Anki profile of the
chat's user and the server then works on that profile only; the main token never reaches a CLI.
MCP_PORT (default 8001) and MCP_HOST (default 127.0.0.1; the container sets 0.0.0.0) pick the address.
MCP_PROFILE names the Anki profile to work on; by default it's the server's active one."""
import contextvars
import hashlib
import hmac
import os
import time
from typing import Callable

import uvicorn
from mcp.server.fastmcp import FastMCP
from mcp.server.transport_security import TransportSecuritySettings
from pydantic import BaseModel
from starlette.responses import JSONResponse

import anki_server
from anki_client import AnkiConnectClient
from term_cards import add_term_cards


class TermCard(BaseModel):
    term: str
    definition: str


# The profile of the request's scoped token (None: the main token, so MCP_PROFILE or the active one).
request_profile: contextvars.ContextVar = contextvars.ContextVar("mcp_request_profile", default=None)


def _sign(master: str, expires: str, profile: str) -> str:
    return hmac.new(master.encode(), f"{expires}.{profile}".encode(), hashlib.sha256).hexdigest()


def mint_token(master: str, profile: str, ttl: int) -> str:
    """A token for one profile that stops working after ttl seconds: v1.<expires>.<profile>.<hmac>."""
    expires = str(int(time.time()) + ttl)
    return f"v1.{expires}.{profile}.{_sign(master, expires, profile)}"


def check_token(master: str, candidate: str) -> tuple[bool, str | None]:
    """(valid, profile): the main token gives (True, None), a minted one (True, its profile)."""
    if master and hmac.compare_digest(candidate.encode(), master.encode()):
        return True, None
    version, _, rest = candidate.partition(".")
    expires, _, rest = rest.partition(".")
    profile, _, signature = rest.rpartition(".")
    if (master and version == "v1" and expires.isdigit() and profile and int(expires) >= time.time()
            and hmac.compare_digest(signature.encode(), _sign(master, expires, profile).encode())):
        return True, profile
    return False, None


def default_client() -> AnkiConnectClient:
    profile = request_profile.get() or os.getenv("MCP_PROFILE")
    if not profile:
        from database import get_active_account
        account = get_active_account()
        if not account:
            raise RuntimeError("No Anki profile yet")
        profile = account["container_name"]
    return AnkiConnectClient(anki_server.profile_url(profile), anki_server.api_key())


def _query_deck(deck: str) -> str:
    return 'deck:"' + deck.replace("\\", "\\\\").replace('"', '\\"') + '"'


def _note(n: dict) -> dict:
    fields = [v["value"] for _, v in sorted(n["fields"].items(), key=lambda kv: kv[1]["order"])]
    return {"note_id": n["noteId"], "model": n["modelName"], "fields": fields, "tags": n["tags"]}


def build_server(get_client: Callable[[], AnkiConnectClient] = default_client) -> FastMCP:
    mcp = FastMCP("AnkiBase", stateless_http=True,
                  # the bearer token is the protection; behind the reverse proxy the Host header is another name
                  transport_security=TransportSecuritySettings(enable_dns_rebinding_protection=False))

    @mcp.tool()
    async def list_decks() -> list[str]:
        """All deck names in the Anki collection."""
        return await get_client().get_deck_names()

    @mcp.tool()
    async def get_deck_cards(deck: str, limit: int = 200) -> list[dict]:
        """The notes in a deck (subdecks included): note_id, model, fields (front first) and tags."""
        client = get_client()
        ids = (await client.find_notes(_query_deck(deck)))[:max(1, limit)]
        return [_note(n) for n in await client.get_notes_info(ids)] if ids else []

    @mcp.tool()
    async def search_notes(query: str) -> list[dict]:
        """Notes matching an Anki search query (at most 50), e.g. `deck:Biologie tag:hoofdstuk3 mitose`."""
        client = get_client()
        ids = (await client.find_notes(query))[:50]
        return [_note(n) for n in await client.get_notes_info(ids)] if ids else []

    @mcp.tool()
    async def create_term_deck(deck: str, cards: list[TermCard]) -> dict:
        """Create a deck of term/definition cards (one concept per card) and return {deck, added}.
        Cards with an empty term or definition are skipped."""
        return await add_term_cards(get_client(), deck, [c.model_dump() for c in cards])

    @mcp.tool(name="add_term_cards")
    async def add_cards(deck: str, cards: list[TermCard]) -> dict:
        """Add term/definition cards to a deck (created if missing) and return {deck, added}."""
        return await add_term_cards(get_client(), deck, [c.model_dump() for c in cards])

    return mcp


class TokenAuth:
    """401 unless the request carries a valid token: as a Bearer header, or as the first path segment
    (/<token>/mcp). The path form stays because the Claude.ai and ChatGPT connectors can't set headers;
    that's why the path is never logged (see access_log=False below)."""

    def __init__(self, app, token: str):
        self.app = app
        self.token = token

    async def __call__(self, scope, receive, send):
        if scope["type"] != "http":
            return await self.app(scope, receive, send)
        auth = dict(scope["headers"]).get(b"authorization", b"").decode()
        ok, profile = check_token(self.token, auth[7:].strip()) if auth.startswith("Bearer ") else (False, None)
        if not ok:
            first, _, rest = scope["path"].lstrip("/").partition("/")
            if check_token(self.token, first)[0] and first == self.token:  # the path form is for the main token only
                scope = {**scope, "path": "/" + rest, "raw_path": ("/" + rest).encode()}
                ok = True
        if not ok:
            return await JSONResponse({"error": "unauthorized"}, status_code=401,
                                      headers={"WWW-Authenticate": "Bearer"})(scope, receive, send)
        reset = request_profile.set(profile)
        try:
            await self.app(scope, receive, send)
        finally:
            request_profile.reset(reset)


def make_app(token: str, get_client: Callable[[], AnkiConnectClient] = default_client):
    return TokenAuth(build_server(get_client).streamable_http_app(), token)


if __name__ == "__main__":
    token = os.getenv("MCP_TOKEN", "")
    if len(token) < 16:
        raise SystemExit("MCP_TOKEN is not set (at least 16 characters)")
    uvicorn.run(make_app(token), host=os.getenv("MCP_HOST", "127.0.0.1"), port=int(os.getenv("MCP_PORT", "8001")),
                log_level="warning", access_log=False)
