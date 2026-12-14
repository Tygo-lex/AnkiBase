import asyncio

import anki_av
import review


class FakeClient:
    url = "fake"

    def __init__(self, card, templates=None, ord_=0):
        self.card, self.templates, self.ord = card, templates or {}, ord_
        self.calls = []

    async def request(self, action, **params):
        self.calls.append(action)
        if action == "guiCurrentCard":
            return self.card
        if action == "modelTemplates":
            return self.templates
        if action == "cardsInfo":
            return [{"ord": self.ord}]
        if action == "getDeckStats":
            return {}
        if action == "modelStyling":
            return {"css": ""}
        raise AssertionError(action)


FIELDS = {"Voorkant": {"value": "<b>你好</b>", "order": 0}, "Betekenis": {"value": "hallo", "order": 1}}


def card(question, answer, **extra):
    return {"cardId": 7, "question": question, "answer": answer, "modelName": "Chinees", "deckName": "Chinees",
            "fields": FIELDS, "template": "Kaart 1", **extra}


def run(coro):
    return asyncio.run(coro)


def test_raw_tts_becomes_markers_and_tags():
    q = "[anki:tts lang=zh_CN voices=Apple_Tingting,Other speed=0.8]<b>你好</b><br>ni[/anki:tts] 你好[sound:a.mp3]"
    a = "x[sound:b.mp3] [anki:tts lang=nl_NL]hallo &amp; dag[/anki:tts]"
    client = FakeClient(card(q, a))
    question, answer, av = run(anki_av.av_for_card(client, client.card))
    assert question == "[anki:play:q:0] 你好[sound:a.mp3]"
    assert answer == "x[sound:b.mp3] [anki:play:a:1]"
    assert av == {
        "q": [{"type": "tts", "text": "你好 ni", "lang": "zh_CN", "voices": ["Apple_Tingting", "Other"], "speed": 0.8},
              {"type": "sound", "file": "a.mp3"}],
        "a": [{"type": "sound", "file": "b.mp3"}, {"type": "tts", "text": "hallo & dag", "lang": "nl_NL", "voices": [], "speed": 1.0}],
    }
    assert client.calls == []  # nothing to look up: the text had the tags


def test_tts_without_language_is_not_left_visible():
    question, _, av = run(anki_av.av_for_card(FakeClient(card("", "")), card("a [anki:tts]x[/anki:tts] b", "")))
    assert question == "a  b" and av == {"q": [], "a": []}


def test_markers_from_the_engine_get_their_tags_from_the_template():
    templates = {"Kaart 1": {
        "Front": "{{tts zh_CN speed=0.8:Voorkant}} {{Voorkant}}{{#Extra}}{{tts en_US:Extra}}{{/Extra}}",
        "Back": "{{FrontSide}}<hr id=answer>{{Betekenis}}{{tts nl_NL:text:Betekenis}}"}}
    c = card("[anki:play:q:0] <b>你好</b>", "[anki:play:a:0]<hr id=answer>hallo[anki:play:a:1]")
    client = FakeClient(c, templates)
    question, answer, av = run(anki_av.av_for_card(client, c))
    assert (question, answer) == (c["question"], c["answer"])
    assert av["q"] == [{"type": "tts", "text": "你好", "lang": "zh_CN", "voices": [], "speed": 0.8}]
    assert [t["text"] for t in av["a"]] == ["你好", "hallo"] and av["a"][1]["lang"] == "nl_NL"


def test_sounds_in_fields_are_numbered_with_the_markers():
    c = card("[anki:play:q:0]", "[anki:play:a:0][anki:play:a:1]",
             fields={"Voorkant": {"value": "[sound:a.mp3]", "order": 0}, "Betekenis": {"value": "[sound:b.mp3]", "order": 1}})
    client = FakeClient(c, {"Kaart 1": {"Front": "{{Voorkant}}", "Back": "{{FrontSide}}{{Betekenis}}"}})
    av = run(anki_av.av_for_card(client, c))[2]
    assert av == {"q": [{"type": "sound", "file": "a.mp3"}],
                  "a": [{"type": "sound", "file": "a.mp3"}, {"type": "sound", "file": "b.mp3"}]}


def test_cloze_template_uses_the_cards_ordinal():
    c = card("[anki:play:q:0]", "[anki:play:a:0]", modelName="Cloze", template="Cloze",
             fields={"Text": {"value": "Het {{c1::huis}} en de {{c2::tuin}}", "order": 0}})
    c.pop("template")
    client = FakeClient(c, {"Cloze": {"Front": "{{tts nl_NL:cloze:Text}}", "Back": "{{tts nl_NL:cloze:Text}}"}}, ord_=1)
    av = run(anki_av.av_for_card(client, c))[2]
    assert av["q"][0]["text"] == "Het huis en de blank" and av["a"][0]["text"] == "Het huis en de tuin"


def test_av_left_out_when_it_does_not_fit_the_markers():
    c = card("[anki:play:q:0][anki:play:q:1]", "")
    client = FakeClient(c, {"Kaart 1": {"Front": "{{Voorkant}}", "Back": "{{Betekenis}}"}})
    question, _, av = run(anki_av.av_for_card(client, c))
    assert question == c["question"] and av is None


def test_review_payload_has_av_and_keeps_its_fields():
    c = card("[anki:tts lang=zh_CN]你好[/anki:tts]", "ok", css="p{}", buttons=[1, 2, 3], nextReviews=["<1m"])
    state = run(review.current(FakeClient(c), "Chinees"))
    payload = state["card"]
    assert payload["av"]["q"][0]["lang"] == "zh_CN" and payload["av"]["a"] == []
    assert payload["question"] == "[anki:play:q:0]" and payload["answer"] == "ok"
    assert {"card_id", "css", "model", "deck", "buttons", "next_reviews", "fields"} <= set(payload)
