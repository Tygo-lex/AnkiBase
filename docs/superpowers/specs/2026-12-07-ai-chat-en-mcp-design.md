# AI-chat en MCP-server voor AnkiBase

Datum: 7 december 2026. Fork Tygo-lex/AnkiBase.

## Waarom
Kaarten maken uit boeken, foto's en documenten zonder overtypen, met je eigen Claude- of ChatGPT-abonnement. Daarnaast vanuit de Claude- en ChatGPT-apps zelf in de Anki-collectie werken. Anki blijft de kern: alles wat de AI maakt, zijn gewone Anki-notities.

## Onderdelen

### 1. MCP-server
- Draait in de AnkiBase-container als apart proces op poort 8001 (streamable HTTP, Python `mcp`-SDK), en praat met de Anki-engine via de bestaande `AnkiConnectClient`.
- Tools: `list_decks`, `get_deck_cards(deck)`, `create_term_deck(deck, cards[{term, definition, image?}])`, `add_term_cards(deck, cards)`, `search_notes(query)`.
- Kaarten worden aangemaakt via dezelfde logica als de deckmaker (`_basic_model`, Basic-notities, media). Daardoor zijn ze direct bruikbaar in de Quizlet-modi (term/definitie).
- Extern bereikbaar via Pangolin op `anki-mcp.lxls.nl` (door Lex ingericht), als connector in Claude en ChatGPT.
- Toegang: geheim token (`MCP_TOKEN` in de omgeving) als Bearer-header of in het pad. Het token blijft op de server. Pangolin-SSO staat voor dit adres uit, omdat de Claude- en ChatGPT-servers anders niet bij de MCP kunnen.

### 2. Accounts koppelen (per AnkiBase-gebruiker)
- **Claude (Pro/Max):** de gebruiker draait eenmalig `claude setup-token` en plakt het token in Instellingen → AI-koppelingen. Opgeslagen per gebruiker en gebruikt als `CLAUDE_CODE_OAUTH_TOKEN`.
- **ChatGPT (Plus/Pro):** knop "Koppel ChatGPT". De server start `codex login --device-auth` met een eigen `CODEX_HOME` per gebruiker. De UI toont de link en de code, en de gebruiker bevestigt die in de browser.
- Opslag: een eigen map per gebruiker onder `/data/ai/<user_id>/`, alleen leesbaar voor de container. Ontkoppelen verwijdert die map.

### 3. Chat in AnkiBase
- Nieuwe pagina "AI-chat" met berichten, het uploaden van bestanden (foto's, pdf, tekst) en een keuze tussen Claude en Codex (alleen gekoppelde providers).
- De server bewaart uploads in een werkmap per gesprek en draait `claude -p --output-format stream-json --mcp-config <lokale MCP>` of `codex exec --json` met dezelfde MCP. Het antwoord komt als stream binnen in de UI.
- Systeeminstructie: kaarten maken met een term en een definitie, één begrip per kaart, en het deck aanmaken via de MCP-tools. De AI vraagt welk deck, of stelt een naam voor.
- Na afloop toont de chat een link naar het nieuwe deck en de knop "Oefenen" (de Quizlet-modi).

## Harde eisen
- Geen Anthropic- of OpenAI-API-sleutels. Alleen de abonnementen van de gebruiker via de officiële CLI's.
- Tokens nooit in logs of in de frontend. Elke gebruiker alleen zijn eigen koppeling.
- Bestaande API-endpoints en de compatibiliteit met de iOS-app blijven ongewijzigd.

## Aanpakken
- **Gekozen: CLI's (`claude -p`, `codex exec`) in de container met abonnementstokens.** Geen kosten per bericht, en de agents kunnen de MCP-tools zelf aanroepen.
- Verworpen: API-sleutels (kosten per gebruik) en een eigen tool-loop met de API (meer code, dezelfde kosten).

## Te verifiëren door de bouwer
- Dat `claude setup-token` en `codex login --device-auth` met de huidige CLI-versies werken zoals hierboven beschreven. Bij afwijkingen eerst melden.
- De exacte CLI-vlaggen voor de MCP-configuratie en voor de JSON-stream.
- Node.js en beide CLI's toevoegen aan de Dockerfile (vaste versies, geen `latest` tijdens de build).
