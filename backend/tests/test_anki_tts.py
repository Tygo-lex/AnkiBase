from anki_cards import select_cards, tts_languages, main_model

T = {"Card 1": {"Front": "{{Front}}{{tts zh_CN voices=Apple_Tingting speed=0.8:Front}}",
                "Back": "{{FrontSide}}{{tts nl_NL:text:Back}}"},
     "Card 2": {"Front": "{{tts en_US:Back}}", "Back": ""}}


def test_tts_languages():
    assert tts_languages(T, ["Front"], ["Back"]) == {"front_lang": "zh_CN", "back_lang": "nl_NL"}
    assert tts_languages(T, ["Back"], ["Front"]) == {"front_lang": "nl_NL", "back_lang": "zh_CN"}
    assert tts_languages(T, ["Extra"], ["Back", "Front"]) == {"front_lang": None, "back_lang": "zh_CN"}
    assert tts_languages({}, ["Front"], ["Back"]) == {"front_lang": None, "back_lang": None}


def test_select_cards():
    cards = [{"id": i, "front": "a", "back": "b", "image": None, "position": i} for i in range(6)]
    chosen, info = select_cards(cards, {1, 2, 3, 4}, True)
    assert ([c["id"] for c in chosen], [c["position"] for c in chosen], info) == (
        [1, 2, 3, 4], [0, 1, 2, 3], {"learned": 4, "total": 6, "filtered": True})
    assert len(select_cards(cards, {1, 2, 3}, True)[0]) == 6
    assert len(select_cards(cards, {1, 2, 3, 4}, False)[0]) == 6


def test_main_model():
    assert main_model([]) is None
    assert main_model([{"modelName": "A"}, {"modelName": "B"}, {"modelName": "B"}]) == "B"
