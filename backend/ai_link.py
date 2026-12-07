"""Per-user links to a Claude or ChatGPT subscription, kept in AI_DATA_DIR/<user_id>/ (/data/ai in the container).

Claude: a token from `claude setup-token`, in claude_token (mode 600), used as CLAUDE_CODE_OAUTH_TOKEN.
Codex:  `codex login --device-auth` with CODEX_HOME=<user dir>/codex; auth.json there means linked."""
import asyncio
import os
import re
import shutil
from pathlib import Path

AI_DIR = Path(os.getenv("AI_DATA_DIR", "/data/ai"))
PROVIDERS = ("claude", "codex")
CODEX_LOGIN = ["codex", "-c", 'cli_auth_credentials_store="file"', "login", "--device-auth"]
_logins: dict[int, asyncio.subprocess.Process] = {}


def user_dir(user_id: int) -> Path:
    path = AI_DIR / str(int(user_id))
    path.mkdir(parents=True, exist_ok=True, mode=0o700)
    return path


def codex_home(user_id: int) -> Path:
    return user_dir(user_id) / "codex"


def get_claude_token(user_id: int) -> str | None:
    path = user_dir(user_id) / "claude_token"
    return path.read_text().strip() if path.exists() else None


def set_claude_token(user_id: int, token: str) -> None:
    token = token.strip()
    if not 20 <= len(token) <= 1000 or re.search(r"\s", token):
        raise ValueError("That doesn't look like a token from `claude setup-token`")
    fd = os.open(user_dir(user_id) / "claude_token", os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as f:
        f.write(token)


def codex_linked(user_id: int) -> bool:
    return (codex_home(user_id) / "auth.json").exists()


def links(user_id: int) -> dict[str, bool]:
    return {"claude": get_claude_token(user_id) is not None, "codex": codex_linked(user_id)}


def _stop_login(user_id: int) -> None:
    proc = _logins.pop(user_id, None)
    if proc and proc.returncode is None:
        proc.kill()


def unlink(user_id: int, provider: str) -> None:
    if provider == "claude":
        (user_dir(user_id) / "claude_token").unlink(missing_ok=True)
    elif provider == "codex":
        _stop_login(user_id)
        shutil.rmtree(codex_home(user_id), ignore_errors=True)
    else:
        raise ValueError("Unknown provider")


def parse_device_auth(text: str) -> tuple[str, str] | None:
    """(url, code) from the output of `codex login --device-auth`, or None while it isn't complete."""
    text = re.sub(r"\x1b\[[0-9;]*[A-Za-z]", "", text)
    url = re.search(r"https://\S+", text)
    code = re.search(r"one-time code.*?\b([A-Z0-9]{3,8}-[A-Z0-9]{3,8})\b", text, re.S)
    return (url.group(0), code.group(1)) if url and code else None


async def start_codex(user_id: int, timeout: float = 30.0) -> dict:
    """Start the device login (a background process that ends when the user confirms in the browser)."""
    _stop_login(user_id)
    home = codex_home(user_id)
    home.mkdir(parents=True, exist_ok=True, mode=0o700)
    proc = await asyncio.create_subprocess_exec(
        *CODEX_LOGIN, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT,
        env={**os.environ, "CODEX_HOME": str(home), "NO_COLOR": "1"})
    _logins[user_id] = proc
    seen, found = "", None
    try:
        async with asyncio.timeout(timeout):
            while not found:
                chunk = await proc.stdout.read(1024)
                if not chunk:
                    raise RuntimeError("codex login ended without a code")
                seen += chunk.decode(errors="replace")
                found = parse_device_auth(seen)
    except (TimeoutError, RuntimeError):
        _stop_login(user_id)
        raise RuntimeError("Could not start the ChatGPT login")
    asyncio.create_task(_drain(proc))  # keep reading so the process isn't blocked on a full pipe
    return {"url": found[0], "code": found[1]}


async def _drain(proc) -> None:
    while await proc.stdout.read(1024):
        pass
