from maker import parse_paste, is_simple_note, image_data


def test_parse_paste():
    assert parse_paste("hond\tdog\n\nkat;cat\nmuis,mouse") == [("hond", "dog"), ("kat", "cat"), ("muis", "mouse")]


def test_parse_paste_tab_wins():
    assert parse_paste("a, b\tc") == [("a, b", "c")]


def test_is_simple():
    assert is_simple_note({"fields": {"Front": {}, "Back": {}}})
    assert not is_simple_note({"fields": {"Text": {}, "Extra": {}, "X": {}}})
    assert not is_simple_note({"modelName": "Cloze", "fields": {"Text": {}, "Extra": {}}})
    assert not is_simple_note({"modelName": "Mijn type", "modelType": 1, "fields": {"Text": {}, "Extra": {}}})


def test_image_data():
    assert image_data("data:image/jpeg;base64,QUJD") == ("jpg", "QUJD")
    assert image_data("http://x/y.png") is None
