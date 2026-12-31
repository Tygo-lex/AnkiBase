#!/bin/sh
# Container start: permissions on /data, the MCP server (restarted when it stops), then the backend.
# Unlike the original AnkiBase, the backend stays root here: it starts each user's CLI under that
# user's own uid and owns the files they may not read (backend/ai_link.py).
mkdir -p /data/app /data/anki /data/ai
# The AI CLIs run as unprivileged uids (10000+user id). They may walk through /data and /data/ai (711)
# but nothing else in /data is readable for them: the rest stays root-only.
chmod 711 /data /data/ai
find /data -mindepth 1 -maxdepth 1 ! -name ai -exec chmod go-rwx {} +
umask 077

if [ -n "$MCP_TOKEN" ]; then
    ( while true; do
        python -m mcp_server
        echo "mcp_server stopped, restarting in 2 seconds" >&2
        sleep 2
    done ) &
fi
exec uvicorn main:app --host 0.0.0.0 --port "${APP_PORT}"
