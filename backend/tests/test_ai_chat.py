import asyncio
import json
import os

import pytest

import ai_chat
import ai_link

TOKEN = "sk-ant-oat01-" + "x" * 40
CID = "a" * 32


@pytest.fixture(autouse=True)
def ai_dir(tmp_path, monkeypatch):
    monkeypatch.setattr(ai_link, "AI_DIR", tmp_path / "ai")
    monkeypatch.setenv("MCP_TOKEN", "m" * 24)


@pytest.mark.parametrize("name,expected", [("../../x", "x"), ("..\\..\\x.pdf", "x.pdf"), ("/etc/passwd", "passwd"),
                                           (".hidden", "hidden"), ("naam.", "naam"), ("foto één.jpg", "foto_n.jpg"), ("", "bestand"), ("..", "bestand")])
def test_safe_name(name, expected):
    assert ai_chat.safe_name(name) == expected


def test_upload_stays_in_workdir(tmp_path):
    folder = ai_chat.workdir(1, CID)
    assert ai_chat.save_upload(folder, "../../x", b"1", 1) == "x"
    assert ai_chat.save_upload(folder, "../../x", b"2", 1) == "x_2"
    assert sorted(p.name for p in folder.iterdir()) == ["x", "x_2"]
    assert not (tmp_path / "x").exists() and not (tmp_path / "ai" / "x").exists()


@pytest.mark.parametrize("bad", ["../x", "x" * 31, "A" * 32, "", "a/b"])
def test_conversation_id_must_be_plain(bad):
    with pytest.raises(ValueError):
        ai_chat.workdir(1, bad)


def test_workdirs_of_users_are_separate():
    assert ai_chat.workdir(1, CID) != ai_chat.workdir(2, CID)
    assert ai_chat.workdir(1, CID).parts[-3] == "1" and ai_chat.workdir(2, CID).parts[-3] == "2"


def test_build_claude():
    argv = ai_chat.build_claude("hoi", None)
    assert argv[:3] == ["claude", "-p", "hoi"] and "--resume" not in argv
    assert argv[argv.index("--output-format") + 1] == "stream-json" and "--verbose" in argv
    config = json.loads(argv[argv.index("--mcp-config") + 1])
    assert config["mcpServers"]["anki"]["url"].endswith(":8001/mcp") and "m" * 24 not in json.dumps(argv)
    assert argv[argv.index("--allowedTools") + 1] == "mcp__anki__*"
    assert argv[argv.index("--tools") + 1] == "Read"
    assert argv[argv.index("--allowedTools") + 2] == "Read(./**)" and argv[argv.index("--permission-mode") + 1] == "dontAsk"
    assert ai_chat.build_claude("hoi", "sess-1")[-2:] == ["--resume", "sess-1"]


def test_build_codex(tmp_path):
    new = ai_chat.build_codex("hoi", None, tmp_path, ["a.png"])
    assert new[new.index("-i") + 1] == str(tmp_path / "a.png")
    assert new[new.index("exec") + 1] == "--json" and new[-1].endswith("hoi") and "term" in new[-1]
    resumed = ai_chat.build_codex("hoi", "thr-1", tmp_path, [])
    assert resumed[resumed.index("exec") + 1:resumed.index("exec") + 3] == ["resume", "thr-1"] and resumed[-1] == "hoi"


def test_codex_config_and_env():
    ai_link.set_claude_token(1, TOKEN)
    ai_chat.write_codex_config(1)
    toml = (ai_link.codex_home(1) / "config.toml").read_text()
    assert "[mcp_servers.anki]" in toml and 'bearer_token_env_var = "MCP_TOKEN"' in toml and "m" * 24 not in toml
    env = ai_chat.cli_env(1, "claude", "run-token")
    assert env["CLAUDE_CODE_OAUTH_TOKEN"] == TOKEN and "CODEX_HOME" not in env
    assert env["MCP_TOKEN"] == "run-token" and "m" * 24 not in json.dumps(env)  # never the main token
    assert ai_chat.cli_env(2, "claude", "x")["CLAUDE_CODE_OAUTH_TOKEN"] == ""  # user 2 can't get user 1's token
    assert "ANTHROPIC_API_KEY" not in ai_chat.cli_env(1, "codex", "x")
    assert all(str(ai_link.user_dir(1)) in env[k] for k in ("HOME", "CLAUDE_CONFIG_DIR"))


def test_translate_claude():
    state, out = {}, []
    for msg in [
        {"type": "system", "subtype": "init", "session_id": "s1"},
        {"type": "assistant", "message": {"content": [{"type": "text", "text": "Ik maak het deck."},
         {"type": "tool_use", "id": "t1", "name": "mcp__anki__create_term_deck", "input": {}}]}},
        {"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1",
         "content": [{"type": "text", "text": '{"deck": "Bio", "added": 12}'}]}]}},
        {"type": "result", "is_error": False, "session_id": "s1"}]:
        out += ai_chat.translate_claude(msg, state)
    assert out == [{"type": "text", "text": "Ik maak het deck."}, {"type": "tool", "name": "create_term_deck"},
                   {"type": "deck", "deck": "Bio", "added": 12}]
    assert state["session"] == "s1"
    assert ai_chat.translate_claude({"type": "result", "is_error": True, "result": "kapot"}, {}) == [{"type": "error", "message": "kapot"}]


def test_translate_codex():
    state, out = {}, []
    for msg in [
        {"type": "thread.started", "thread_id": "th1"},
        {"type": "item.started", "item": {"id": "i1", "type": "mcp_tool_call", "tool": "add_term_cards"}},
        {"type": "item.completed", "item": {"id": "i1", "type": "mcp_tool_call", "tool": "add_term_cards", "status": "completed",
         "result": {"content": [{"type": "text", "text": '{"deck": "Bio", "added": 3}'}]}}},
        {"type": "item.completed", "item": {"type": "agent_message", "text": "Klaar"}}]:
        out += ai_chat.translate_codex(msg, state)
    assert out == [{"type": "tool", "name": "add_term_cards"}, {"type": "deck", "deck": "Bio", "added": 3}, {"type": "text", "text": "Klaar"}]
    assert state["session"] == "th1"


def test_timeout_kills_process(tmp_path):
    pids = []

    async def run():
        original = asyncio.create_subprocess_exec

        async def spy(*a, **k):
            proc = await original(*a, **k)
            pids.append(proc)
            return proc
        asyncio.create_subprocess_exec = spy
        try:
            with pytest.raises(TimeoutError):
                async for _ in ai_chat.run_process(["sleep", "30"], dict(os.environ), tmp_path, timeout=0.5):
                    pass
        finally:
            asyncio.create_subprocess_exec = original
    asyncio.run(run())
    assert pids[0].returncode is not None


def test_stream_chat_end_to_end(tmp_path, monkeypatch):
    ai_link.set_claude_token(1, TOKEN)
    fake = tmp_path / "claude"
    fake.write_text("#!/bin/sh\necho '{\"type\":\"system\",\"session_id\":\"s9\"}'\n"
                    "echo '{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"hoi\"}]}}'\n")
    fake.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tmp_path}:{os.environ['PATH']}")

    async def collect():
        return [e async for e in ai_chat.stream_chat(1, "claude", "hallo", CID, [], "profiel")]
    assert asyncio.run(collect()) == [{"type": "text", "text": "hoi"}, {"type": "done", "conversation_id": CID}]
    assert (ai_chat.workdir(1, CID) / ".session_claude").read_text() == "s9"


def test_stream_chat_runs_the_cli_as_the_users_uid(tmp_path, monkeypatch):
    ai_link.set_claude_token(5, TOKEN)
    seen = []

    async def fake_run(argv, env, cwd, timeout=None):
        seen.append((argv, env, cwd))
        return
        yield
    monkeypatch.setattr(ai_chat, "run_process", fake_run)
    monkeypatch.setattr(os, "geteuid", lambda: 0)
    monkeypatch.setattr(os, "chown", lambda *a: None)

    async def collect():
        return [e async for e in ai_chat.stream_chat(5, "claude", "x", CID, [], "mijn-profiel")]
    asyncio.run(collect())
    argv, env, cwd = seen[0]
    assert argv[:3] == ["setpriv", "--reuid", "10005"] and argv[7] == "claude"
    assert cwd == ai_chat.workdir(5, CID)
    from mcp_server import check_token
    assert check_token("m" * 24, env["MCP_TOKEN"]) == (True, "mijn-profiel")


def test_error_event_carries_conversation_id(tmp_path, monkeypatch):
    ai_link.set_claude_token(1, TOKEN)
    fake = tmp_path / "claude"
    fake.write_text("#!/bin/sh\necho '{\"type\":\"result\",\"is_error\":true,\"result\":\"kapot\"}'\n")
    fake.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tmp_path}:{os.environ['PATH']}")

    async def collect():
        return [e async for e in ai_chat.stream_chat(1, "claude", "x", CID, [], "p")]
    assert asyncio.run(collect()) == [{"type": "error", "message": "kapot", "conversation_id": CID}]


def test_safe_name_keeps_extension_of_long_names():
    long = "[Learn Chinese - Learn Chinese] Reading and Writing Chinese{William McNaughton}(2016, none){100282607} libgen.li.pdf"
    name = ai_chat.safe_name(long)
    assert name.endswith(".pdf") and len(name) <= 100
