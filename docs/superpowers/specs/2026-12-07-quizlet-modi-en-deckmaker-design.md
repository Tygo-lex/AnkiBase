# Fork AnkiBase: Quizlet-modi op Anki-decks en deckmaker

Datum: 7 december 2026. Fork van Macro002/AnkiBase (MIT) onder Tygo-lex. Eerst alleen web.

## Waarom
Anki-decks oefenen op de manier van Quizlet/StudyGo, en decks maken met een scherm dat zo simpel is als Quizlet, zonder dat de Anki-collectie, de sync of de bestaande iOS-app breekt.

## Harde eisen
- Alles wat in de collectie komt, is standaard Anki: gewone notities, notitietypes en media. Andere Anki-clients (desktop, iOS, AnkiDroid) lezen en bewerken het zonder verschil.
- Bestaande API-endpoints blijven ongewijzigd. Alleen nieuwe endpoints erbij, zodat de huidige iOS-app blijft werken.
- Oefenen in Quizlet-modi telt niet als Anki-review en verandert de planning niet.

## Deel 1: Quizlet-modi boven Anki-decks (aanpak A)
- Nieuw endpoint levert de kaarten van een Anki-deck in hetzelfde formaat als een Quizlet-set. Voor- en achterkantveld zijn te kiezen, standaard de eerste twee velden.
- Het Anki-deckscherm krijgt dezelfde knoppenbalk als bij Quizlet-sets (Flashcards, Learn, Test, Blocks, Blast, Match), met hergebruik van de bestaande modi.
- Voortgang, sterren en sessies komen in de eigen database van AnkiBase, gekoppeld aan het Anki-deck-id.
- Instelling per profiel: "Quizlet-modi bij Anki-decks", aan of uit.
- Verworpen: B (automatische kopie als Quizlet-set), omdat die verouderd raakt.

## Deel 2: Deckmaker
Beide modi maken en bewerken echte Anki-notities in een Anki-deck. Het verschil zit in de bediening, niet in het formaat.

**Simpel** (zoals Quizlet/StudyGo):
- Titel (deck) en beschrijving (deckbeschrijving).
- Genummerde rijen met term en definitie, elk met optionele afbeelding. Rijen toevoegen, verwijderen en slepen.
- Importeren door een lijst te plakken (tab, komma of puntkomma als scheiding).
- Knop om term en definitie te wisselen.
- "Aanmaken" en "Maken en oefenen" (opent direct de Quizlet-modi van deel 1).
- Opslag: notitietype Basic (term in Front, definitie in Back), afbeeldingen als media met `<img>`.

**Geavanceerd** (zoals Anki): notitietype kiezen, alle velden, tags, cloze, subdeck kiezen.

**Beide richtingen:** een bestaand Anki-deck opent in de simpele modus als de notities twee velden hebben. Notities met een ander type staan daar alleen-lezen, met een knop "Open in geavanceerd". Bewerken past bestaande notities aan, zonder ze opnieuw aan te maken, zodat de planning behouden blijft.

Niet in de eerste versie: Openbaar/delen, diagrammen, suggesties.

## Later, als aparte projecten
1. Nederlandse interface: hardgecodeerde teksten naar i18n, daarna `nl.json`, vertaald met Haiku op medium.
2. StudyGo-import: eerst uitzoeken of en hoe dat kan.
3. Nieuwe schermen in de iOS-app (de app bouwt zijn eigen interface in).

## Aan de bouwer
Componentindeling, naam en vorm van de nieuwe endpoints, de opzet van de databasetabellen en de manier van testen.
