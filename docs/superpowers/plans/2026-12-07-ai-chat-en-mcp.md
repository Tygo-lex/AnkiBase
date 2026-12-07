# AI-chat en MCP-server: bouwplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development. Steps use checkbox (`- [ ]`) syntax.

**Goal:** MCP-server met Anki-tools, het koppelen van Claude/ChatGPT per gebruiker, en een chatpagina die met die CLI's decks maakt uit uploads.

**Architecture:** `backend/mcp_server.py` (FastMCP, streamable HTTP, poort 8001) gebruikt `AnkiConnectClient` en een gedeelde helper `backend/term_cards.py` (verplaatst uit main.py: `_basic_model`, `_maker_with_image`, `_maker_ensure_deck`). `backend/ai_link.py` beheert koppelingen in `/data/ai/<user_id>/`. `backend/ai_chat.py` start de CLI's als subprocess en streamt JSON-regels. De Dockerfile installeert Node en beide CLI's, en het startscript start het MCP-proces naast uvicorn.

**Tech Stack:** FastAPI, `mcp` (Python SDK), Node 20, `@anthropic-ai/claude-code`, `@openai/codex`, React.

**Spec:** `docs/superpowers/specs/2026-12-07-ai-chat-en-mcp-design.md`

## Global Constraints
- Geen API-sleutels van Anthropic of OpenAI. Alleen `CLAUDE_CODE_OAUTH_TOKEN` (via `claude setup-token`) en `codex login --device-auth` met `CODEX_HOME` per gebruiker.
- Tokens nooit loggen, nooit naar de frontend terugsturen (alleen `{"claude": bool, "codex": bool}`).
- MCP-tools maken alleen standaard Basic-notities via `term_cards.py`.
- MCP extern alleen met `Authorization: Bearer $MCP_TOKEN`. Het lokale gebruik door de chat gaat via 127.0.0.1 met hetzelfde token.
- Bestaande endpoints ongewijzigd.

## Review Focus
1. Gebruiker A kan nooit de koppeling of chat-werkmap van gebruiker B gebruiken (test in Task 3).
2. Een upload met een pad als `../../x` komt niet buiten de werkmap (test in Task 4).
3. Een CLI die niet stopt: time-out na 10 minuten, proces wordt gekild (Task 4).
4. MCP zonder of met fout token → 401 (test in Task 1).
5. Lege kaarten in `create_term_deck` worden overgeslagen, niet als lege notitie toegevoegd (test in Task 1).

---

### Task 1: term_cards.py en MCP-server
**Files:** Create `backend/term_cards.py`, `backend/mcp_server.py`, `backend/tests/test_mcp.py`. Modify `backend/main.py` (helpers importeren uit term_cards), `backend/requirements.txt` (`mcp` met vaste versie).
**Produces:** tools `list_decks()`, `get_deck_cards(deck: str, limit: int = 200)`, `search_notes(query: str)`, `create_term_deck(deck: str, cards: list[{term, definition, image_url?}])` → `{deck, added}`, `add_term_cards(deck, cards)` → idem. Starten met `python -m mcp_server` op `MCP_PORT` (standaard 8001), pad `/mcp`.
- [ ] Tests: token ontbreekt/fout → 401; `create_term_deck` slaat lege term/definitie over (met een nep-client).
- [ ] Implementeren, pytest groen, commit.

### Task 2: Docker en proces
**Files:** Modify `Dockerfile` (Node 20 + vaste versies van beide CLI's, `EXPOSE 8001`), het startscript van de container (zoek waar uvicorn start) zodat `mcp_server` meedraait, `docker-compose.yml` (poort `8001:8001`, `MCP_TOKEN` uit `.env`).
- [ ] `docker build .` lokaal of in CI groen, commit.

### Task 3: AI-koppelingen
**Files:** Create `backend/ai_link.py`, routes in `backend/main.py`, `backend/tests/test_ai_link.py`.
**Produces:** `GET /api/ai/links` → `{claude: bool, codex: bool}`; `PUT /api/ai/links/claude {token}`; `POST /api/ai/links/codex/start` → `{url, code}` (device auth als achtergrondproces); `GET /api/ai/links/codex/status` → `{linked: bool}`; `DELETE /api/ai/links/{provider}`. Opslag in `/data/ai/<user_id>/` (`claude_token`, mode 600; `codex/` als CODEX_HOME).
- [ ] Verifieer eerst in de npm-pakketten dat `setup-token` en `--device-auth` bestaan; anders BLOCKED melden.
- [ ] Tests met tmp-map: gebruikers gescheiden, token komt niet terug in de GET.
- [ ] Commit.

### Task 4: Chat-backend
**Files:** Create `backend/ai_chat.py`, routes in `backend/main.py`, `backend/tests/test_ai_chat.py`.
**Produces:** `POST /api/ai/chat` (multipart: `provider`, `message`, `conversation_id?`, `files[]`) → `text/event-stream` met events `{"type":"text","text":...}`, `{"type":"tool","name":...}`, `{"type":"done","conversation_id":...}`, `{"type":"error","message":...}`. Werkmap `/data/ai/<user_id>/chats/<conversation_id>/` (bestandsnamen gesaneerd). Claude: `claude -p <prompt> --output-format stream-json --verbose --mcp-config <json> --allowedTools mcp__anki__*` (plus `--resume` voor vervolg). Codex: `codex exec --json` met de MCP in een per-gebruiker config.toml. Systeeminstructie: term/definitie-kaarten via de anki-tools.
- [ ] Tests: padsanering, het bouwen van het commando (zonder echt te draaien), time-out.
- [ ] Commit.

### Task 5: UI (controller)
AI-koppelingen in Instellingen, de pagina `/chat` met berichten, uploads, providerkeuze en de knop "Oefenen". i18n en+nl.
