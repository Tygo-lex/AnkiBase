"""Quizlet sets and the hidden rows for Anki decks belong to one profile; others get a 404."""
import asyncio
from types import SimpleNamespace

import pytest
from fastapi import HTTPException

import main
import security


@pytest.fixture
def profile(db, monkeypatch):
    def use(account_id):
        monkeypatch.setattr(db, "get_active_account", lambda: {"id": account_id})
        monkeypatch.setattr(main, "get_active_account", lambda: {"id": account_id})
    use(1)
    return use


def test_anki_anchor_is_only_for_its_own_profile(db, profile):
    anchor = db.get_or_create_anki_anchor(1700000000001, "Frans")
    main._own_quizlet_deck(anchor)
    assert db.get_quizlet_deck(anchor)["title"] == "Frans"
    profile(2)
    assert db.get_quizlet_deck(anchor) is None
    assert not db.delete_quizlet_deck(anchor)
    with pytest.raises(HTTPException) as e:
        main._own_quizlet_deck(anchor)
    assert e.value.status_code == 404


def test_card_edit_on_another_profiles_anki_deck_never_reaches_anki(db, profile, monkeypatch):
    anchor = db.get_or_create_anki_anchor(1700000000001, "Frans")
    profile(2)
    monkeypatch.setattr(main, "get_anki_client", lambda: pytest.fail("reached Anki"))
    request = main.QuizletCardUpdateRequest(front="a", back="b", image=None)
    with pytest.raises(HTTPException) as e:
        asyncio.run(main.quizlet_update_card(anchor, 5, request, "x"))
    assert e.value.status_code == 404


def test_client_ip_is_the_one_the_proxy_added():
    def ip(peer, forwarded):
        return security.client_ip(SimpleNamespace(client=SimpleNamespace(host=peer), headers={"x-forwarded-for": forwarded}))
    assert ip("10.0.0.2", "1.2.3.4, 5.6.7.8") == "5.6.7.8"
    assert ip("9.9.9.9", "1.2.3.4") == "9.9.9.9"


def test_server_addresses():
    security.check_server_url("http://192.168.1.10:11434", False)
    security.check_server_url("http://127.0.0.1:11434", True)
    for url, admin in (("http://127.0.0.1:11434", False), ("http://169.254.169.254", True), ("http://[::ffff:127.0.0.1]", False)):
        with pytest.raises(HTTPException):
            security.check_server_url(url, admin)
