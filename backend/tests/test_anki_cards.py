from anki_cards import notes_to_cards

N = lambda i, a, b: {"noteId": i, "fields": {"Front": {"value": a, "order": 0}, "Back": {"value": b, "order": 1}}}


def test_basic():
    assert notes_to_cards([N(1, "<b>hond</b>", "dog[sound:x.mp3]")])[0] == {"id": 1, "front": "hond", "back": "dog", "image": None, "position": 0}


def test_skips_empty_side():
    assert notes_to_cards([N(1, "hond", ""), N(2, "kat", "cat")])[0]["id"] == 2


def test_image():
    assert notes_to_cards([N(1, 'hond<img src="h.jpg">', "dog")])[0]["image"] == "h.jpg"
