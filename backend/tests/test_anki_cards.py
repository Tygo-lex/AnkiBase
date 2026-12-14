from anki_cards import notes_to_cards, deck_fields

N = lambda i, a, b: {"noteId": i, "fields": {"Front": {"value": a, "order": 0}, "Back": {"value": b, "order": 1}}}


def test_basic():
    assert notes_to_cards([N(1, "<b>hond</b>", "dog[sound:x.mp3]")])[0] == {"id": 1, "front": "hond", "back": "dog", "image": None, "position": 0}


def test_skips_empty_side():
    assert notes_to_cards([N(1, "hond", ""), N(2, "kat", "cat")])[0]["id"] == 2


def test_image():
    assert notes_to_cards([N(1, 'hond<img src="h.jpg">', "dog")])[0]["image"] == "h.jpg"


def M(i, model, **fields):
    return {"noteId": i, "modelName": model,
            "fields": {k: {"value": v, "order": n} for n, (k, v) in enumerate(fields.items())}}


CHINESE = [
    M(1, "Chinees", Voorkant="<b>你好</b>", Pinyin="nǐ&nbsp;hǎo[sound:a.mp3]", Betekenis="hallo<br>dag"),
    M(2, "Chinees", Voorkant="谢谢", Pinyin="", Betekenis='dank je <img src="x.png">'),
    M(3, "Chinees", Voorkant="", Pinyin="", Betekenis="geen voorkant"),
    M(4, "Zinnen", Zin="我爱你", Betekenis="ik hou van jou", Extra=""),
]


def test_deck_fields_most_used_first_and_default():
    info = deck_fields(CHINESE)
    assert info["fields"] == ["Voorkant", "Pinyin", "Betekenis", "Zin", "Extra"]
    assert (info["front"], info["back"], info["is_default"]) == (["Voorkant"], ["Pinyin"], True)
    assert deck_fields([]) == {"fields": [], "front": [], "back": [], "is_default": True}


def test_default_stays_the_first_two_fields_of_every_note():
    assert [c["id"] for c in notes_to_cards(CHINESE)] == [1, 4]
    assert [c["id"] for c in notes_to_cards(CHINESE, {"front": ["Voorkant"], "back": ["Pinyin"]})] == [1, 4]


def test_chosen_fields_joined_and_cleaned():
    saved = {"front": ["Voorkant", "Pinyin", "Zin"], "back": ["Betekenis", "Extra"]}
    cards = notes_to_cards(CHINESE, saved)
    assert [(c["id"], c["front"], c["back"], c["image"], c["position"]) for c in cards] == [
        (1, "你好 · nǐ hǎo", "hallo dag", None, 0),
        (2, "谢谢", "dank je", "x.png", 1),
        (4, "我爱你", "ik hou van jou", None, 2),
    ]


def test_saved_choice_with_missing_fields_falls_back():
    info = deck_fields(CHINESE, {"front": ["Weg"], "back": ["Betekenis"]})
    assert (info["front"], info["back"], info["is_default"]) == (["Voorkant"], ["Pinyin"], True)
    info = deck_fields(CHINESE, {"front": ["Weg", "Pinyin"], "back": ["Betekenis"]})
    assert (info["front"], info["back"], info["is_default"]) == (["Pinyin"], ["Betekenis"], False)
