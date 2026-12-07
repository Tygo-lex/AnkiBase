"""Chat with the user's own Claude or ChatGPT subscription through the official CLIs (claude -p, codex exec),
with AnkiBase's MCP server as the agent's tools. Streams the CLI's JSON lines as simplified events:
  {"type":"text","text"}  {"type":"tool","name"}  {"type":"deck","deck","added"}
  {"type":"done","conversation_id"}  {"type":"error","message","conversation_id"}"""
import asyncio
import json
import os
import re
import uuid
from pathlib import Path
from typing import AsyncIterator

import ai_link
from mcp_server import mint_token

TIMEOUT = 600  # seconds per message; the CLI is killed after that
MAX_FILES = 10
MAX_FILE_BYTES = 25 * 1024 * 1024
CONVERSATION_ID = re.compile(r"^[0-9a-f]{32}$")
DECK_TOOLS = ("create_term_deck", "add_term_cards")
SYSTEM = (
    "Je helpt bij het maken van Anki-kaarten uit de berichten en bijlagen van de gebruiker. "
    "Lees bijlagen met de Read-tool; ze staan in de huidige map. "
    "Maak kaarten met een term en een definitie, één begrip per kaart, in de taal van het bronmateriaal. "
    "Vraag eerst in welk deck de kaarten moeten komen, of stel een decknaam voor en wacht op het antwoord. "
    "Maak of vul het deck daarna met de tools create_term_deck en add_term_cards. "
    "Neem niets op wat niet in het materiaal staat. Antwoord in de taal van de gebruiker.")


def new_conversation_id() -> str:
    return uuid.uuid4().hex


def workdir(user_id: int, conversation_id: str) -> Path:
    """The conversation's own folder under the user's: /data/ai/<user_id>/chats/<conversation_id>/."""
    if not CONVERSATION_ID.match(conversation_id):
        raise ValueError("Invalid conversation id")
    return ai_link.sandbox_dir(user_id, "chats", conversation_id)


def safe_name(filename: str) -> str:
    """A file name that can't leave the folder: no directories, no leading dots, plain characters only."""
    name = re.split(r"[\\/]", filename or "")[-1]
    name = re.sub(r"[^A-Za-z0-9._-]+", "_", name).strip(".")
    # Shorten the stem, never the extension: the model goes by it to open the file (.pdf, .jpg).
    stem, dot, ext = name.rpartition(".")
    if not dot or len(ext) > 8:
        stem, dot, ext = name, "", ""
    name = (stem[:90].rstrip("._") + dot + ext).strip(".")
    return name or "bestand"


def save_upload(folder: Path, filename: str, data: bytes, user_id: int) -> str:
    name = safe_name(filename)
    stem, dot, ext = name.rpartition(".") if "." in name else (name, "", "")
    n = 1
    while (folder / name).exists():
        n += 1
        name = f"{stem}_{n}{dot}{ext}"
    target = (folder / name).resolve()
    if target.parent != folder.resolve():
        raise ValueError("Invalid file name")
    target.write_bytes(data)
    ai_link.own(target, user_id, 0o600)
    return name


def mcp_url() -> str:
    return f"http://127.0.0.1:{os.getenv('MCP_PORT', '8001')}/mcp"


def prompt_with_files(message: str, files: list[str]) -> str:
    return message + (f"\n\nBijlagen in de werkmap: {', '.join(files)}" if files else "")


def build_claude(prompt: str, session: str | None) -> list[str]:
    # The token for the MCP server comes from the environment (${MCP_TOKEN}), so it isn't in the arguments.
    config = {"mcpServers": {"anki": {"type": "http", "url": mcp_url(),
                                      "headers": {"Authorization": "Bearer ${MCP_TOKEN}"}}}}
    argv = ["claude", "-p", prompt, "--output-format", "stream-json", "--verbose",
            "--mcp-config", json.dumps(config), "--strict-mcp-config",
            "--tools", "Read", "--allowedTools", "mcp__anki__*", "Read(./**)",
            "--permission-mode", "dontAsk", "--append-system-prompt", SYSTEM]
    return argv + ["--resume", session] if session else argv


def build_codex(prompt: str, session: str | None, folder: Path, images: list[str]) -> list[str]:
    argv = ["codex", "-c", 'cli_auth_credentials_store="file"', "exec"]
    if session:
        argv += ["resume", session]
    argv += ["--json", "--skip-git-repo-check"]  # the process runs in the conversation's folder; sandbox is in config.toml
    for image in images:
        argv += ["-i", str(folder / image)]
    return argv + ["--", prompt if session else f"{SYSTEM}\n\n{prompt}"]


def write_codex_config(user_id: int) -> None:
    """The MCP server in this user's CODEX_HOME; the token is read from the environment."""
    path = ai_link.codex_home(user_id) / "config.toml"
    path.write_text(
        f'sandbox_mode = "read-only"\n\n[mcp_servers.anki]\nurl = "{mcp_url()}"\nbearer_token_env_var = "MCP_TOKEN"\n'
        'default_tools_approval_mode = "approve"\n')
    ai_link.own(path, user_id, 0o600)


def cli_env(user_id: int, provider: str, mcp_token: str) -> dict:
    """A small environment: no API keys or server secrets. mcp_token is the run's own scoped MCP token."""
    env = {"PATH": os.environ.get("PATH", ""), "HOME": str(ai_link.sandbox_dir(user_id, "home")), "LANG": "C.UTF-8",
           "NO_COLOR": "1", "MCP_TOKEN": mcp_token}
    if provider == "claude":
        env.update(CLAUDE_CONFIG_DIR=str(ai_link.sandbox_dir(user_id, "claude")),
                   CLAUDE_CODE_OAUTH_TOKEN=ai_link.get_claude_token(user_id) or "")
    else:
        env["CODEX_HOME"] = str(ai_link.codex_home(user_id))
    return env


def _deck_event(tool: str, result) -> dict | None:
    if tool.rsplit("__", 1)[-1] not in DECK_TOOLS:
        return None
    if isinstance(result, list):  # MCP content blocks
        result = "".join(b.get("text", "") for b in result if isinstance(b, dict))
    try:
        data = json.loads(result) if isinstance(result, str) else result
        return {"type": "deck", "deck": str(data["deck"]), "added": int(data["added"])}
    except (ValueError, TypeError, KeyError):
        return None


def translate_claude(msg: dict, state: dict) -> list[dict]:
    """One stream-json line to events; state keeps the session id and the tool names by call id."""
    kind, out = msg.get("type"), []
    if msg.get("session_id"):
        state["session"] = msg["session_id"]
    if kind == "assistant":
        for block in msg.get("message", {}).get("content", []):
            if block.get("type") == "text" and block.get("text"):
                out.append({"type": "text", "text": block["text"]})
            elif block.get("type") == "tool_use":
                state.setdefault("tools", {})[block.get("id")] = block.get("name", "")
                out.append({"type": "tool", "name": block.get("name", "").removeprefix("mcp__anki__")})
    elif kind == "user":
        content = msg.get("message", {}).get("content", [])
        for block in content if isinstance(content, list) else []:
            if block.get("type") == "tool_result" and not block.get("is_error"):
                event = _deck_event(state.get("tools", {}).get(block.get("tool_use_id"), ""), block.get("content"))
                if event:
                    out.append(event)
    elif kind == "result" and msg.get("is_error"):
        out.append({"type": "error", "message": str(msg.get("result") or "The AI returned an error")})
    return out


def translate_codex(msg: dict, state: dict) -> list[dict]:
    kind, item = msg.get("type"), msg.get("item") or {}
    if kind == "thread.started":
        state["session"] = msg.get("thread_id")
    elif kind == "item.started" and item.get("type") == "mcp_tool_call":
        state.setdefault("announced", set()).add(item.get("id"))
        return [{"type": "tool", "name": item.get("tool", "")}]
    elif kind == "item.completed":
        if item.get("type") == "agent_message" and item.get("text"):
            return [{"type": "text", "text": item["text"]}]
        if item.get("type") == "mcp_tool_call":
            out = [] if item.get("id") in state.get("announced", ()) else [{"type": "tool", "name": item.get("tool", "")}]
            result = item.get("result") or {}
            event = None if item.get("status") == "failed" else _deck_event(
                item.get("tool", ""), result.get("content") or result.get("structured_content"))
            return out + ([event] if event else [])
    elif kind in ("turn.failed", "error"):
        error = msg.get("error") or msg
        return [{"type": "error", "message": str(error.get("message") if isinstance(error, dict) else error)}]
    return []


async def run_process(argv: list[str], env: dict, cwd: Path, timeout: float = None) -> AsyncIterator[str]:
    """Stdout lines of a process; killed when it runs past the time-out or the caller stops listening.
    Raises TimeoutError on the time-out."""
    timeout = TIMEOUT if timeout is None else timeout
    proc = await asyncio.create_subprocess_exec(
        *argv, cwd=cwd, env=env, stdin=asyncio.subprocess.DEVNULL, stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.DEVNULL, limit=16 * 1024 * 1024)
    try:
        async with asyncio.timeout(timeout):
            async for line in proc.stdout:
                yield line.decode(errors="replace")
            await proc.wait()
    finally:
        if proc.returncode is None:
            proc.kill()
            await proc.wait()
    if proc.returncode:
        raise RuntimeError(f"exit code {proc.returncode}")


async def stream_chat(user_id: int, provider: str, message: str, conversation_id: str, files: list[str],
                      profile: str) -> AsyncIterator[dict]:
    folder = workdir(user_id, conversation_id)
    session_file = folder / f".session_{provider}"
    session = session_file.read_text().strip() if session_file.exists() else None
    prompt = prompt_with_files(message, files)
    if provider == "claude":
        argv, translate = build_claude(prompt, session), translate_claude
    else:
        write_codex_config(user_id)
        images = [f for f in files if f.lower().endswith((".png", ".jpg", ".jpeg", ".gif", ".webp"))]
        argv, translate = build_codex(prompt, session, folder, images), translate_codex
    env, state, failed = cli_env(user_id, provider, mint_token(os.getenv("MCP_TOKEN", ""), profile, TIMEOUT + 60)), {}, False
    secrets = [s for s in (env.get("CLAUDE_CODE_OAUTH_TOKEN"), env["MCP_TOKEN"]) if s]
    clean = lambda text: _scrub(text, secrets)[:500]
    try:
        async for line in run_process(ai_link.isolate(argv, user_id), env, folder):
            try:
                msg = json.loads(line)
            except ValueError:
                continue
            for event in translate(msg, state):
                if event["type"] == "error":
                    failed = True
                    event.update(message=clean(event["message"]), conversation_id=conversation_id)
                yield event
    except TimeoutError:
        failed = True
        yield {"type": "error", "conversation_id": conversation_id,
               "message": f"The AI took longer than {int(TIMEOUT // 60)} minutes and was stopped"}
    except (RuntimeError, OSError) as e:
        if not failed:
            failed = True
            yield {"type": "error", "conversation_id": conversation_id, "message": clean(f"The AI could not run ({e})")}
    if state.get("session"):
        session_file.write_text(state["session"])
    if not failed:
        yield {"type": "done", "conversation_id": conversation_id}


def _scrub(text: str, secrets: list[str]) -> str:
    for secret in secrets:
        text = text.replace(secret, "***")
    return text
