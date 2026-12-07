import asyncio
import os
import stat

import pytest

import ai_link

TOKEN = "sk-ant-oat01-" + "x" * 40

OUTPUT = """Welcome to Codex [v0.174.0]

1. Open this link in your browser and sign in to your account
   \x1b[94mhttps://auth.openai.com/codex/device\x1b[0m

2. Enter this one-time code \x1b[90m(expires in 15 minutes)\x1b[0m
   \x1b[94mOQN1-ML8NO\x1b[0m
"""


@pytest.fixture(autouse=True)
def ai_dir(tmp_path, monkeypatch):
    monkeypatch.setattr(ai_link, "AI_DIR", tmp_path / "ai")


def test_users_are_separate():
    ai_link.set_claude_token(1, TOKEN)
    (ai_link.codex_home(2) / "auth.json").write_text("{}")
    assert ai_link.links(1) == {"claude": True, "codex": False}
    assert ai_link.links(2) == {"claude": False, "codex": True}
    assert ai_link.get_claude_token(2) is None
    ai_link.unlink(1, "claude")
    assert ai_link.links(1)["claude"] is False and ai_link.links(2)["codex"] is True
    ai_link.unlink(2, "codex")
    assert ai_link.links(2) == {"claude": False, "codex": False}


def test_token_never_in_links_and_file_is_private():
    ai_link.set_claude_token(1, TOKEN)
    assert TOKEN not in str(ai_link.links(1))
    assert stat.S_IMODE((ai_link.user_dir(1) / "claude_token").stat().st_mode) == 0o600
    assert stat.S_IMODE(ai_link.user_dir(1).stat().st_mode) == 0o711  # walkable for the user's uid, not listable
    assert stat.S_IMODE(ai_link.codex_home(1).stat().st_mode) == 0o700


def test_isolate_runs_as_the_users_own_uid(monkeypatch):
    monkeypatch.setattr(os, "geteuid", lambda: 0)
    argv = ai_link.isolate(["claude", "-p", "x"], 7)
    assert argv[:7] == ["setpriv", "--reuid", "10007", "--regid", "10007", "--clear-groups", "--no-new-privs"]
    assert argv[7:] == ["claude", "-p", "x"]
    assert ai_link.isolate(["a"], 8)[2] == "10008"
    monkeypatch.setattr(os, "geteuid", lambda: 1000)
    assert ai_link.isolate(["a"], 7) == ["a"]


def test_sandbox_dirs_are_chowned_to_the_users_uid(monkeypatch):
    calls = []
    monkeypatch.setattr(os, "geteuid", lambda: 0)
    monkeypatch.setattr(os, "chown", lambda path, uid, gid: calls.append((path.name, uid, gid)))
    ai_link.sandbox_dir(3, "chats", "abc")
    assert calls == [("chats", 10003, 10003), ("abc", 10003, 10003)]


@pytest.mark.parametrize("bad", ["", "kort", "heeft spatie " + "x" * 30])
def test_bad_token_rejected(bad):
    with pytest.raises(ValueError):
        ai_link.set_claude_token(1, bad)


def test_parse_device_auth():
    assert ai_link.parse_device_auth(OUTPUT) == ("https://auth.openai.com/codex/device", "OQN1-ML8NO")
    assert ai_link.parse_device_auth(OUTPUT[:120]) is None


def test_start_codex_reads_url_and_code(tmp_path, monkeypatch):
    fake = tmp_path / "codex"
    fake.write_text("#!/bin/sh\ncat <<'EOF'\n" + OUTPUT + "EOF\nsleep 5\n")
    fake.chmod(0o755)
    monkeypatch.setattr(ai_link, "CODEX_LOGIN", [str(fake)])

    async def run():
        out = await ai_link.start_codex(7)
        ai_link.unlink(7, "codex")
        return out
    assert asyncio.run(run()) == {"url": "https://auth.openai.com/codex/device", "code": "OQN1-ML8NO"}
