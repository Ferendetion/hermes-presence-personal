"""Hermes Gateway Hook for Discord Rich Presence companion.

Note: Gateway Hooks execute inside the Hermes Gateway process without a separate
sandbox and only fire during Gateway sessions (Telegram, Discord, Slack, etc.).

Privacy guarantee:
- Never reads or writes message text, response text, user IDs, or chat IDs.
- Only emits sanitized activity state, model/provider, tool name, and timestamps.
"""

from __future__ import annotations

import json
import os
import time
from pathlib import Path
from typing import Any, Optional

_STARTED_AT_MS: Optional[int] = None


def _resolve_hermes_home() -> Path:
    env_home = os.environ.get("HERMES_HOME", "").strip()
    if env_home:
        return Path(env_home).expanduser().resolve()
    if os.name == "nt":
        local_app_data = os.environ.get("LOCALAPPDATA", "").strip()
        if local_app_data:
            win_home = Path(local_app_data) / "hermes"
            if win_home.exists():
                return win_home
    return Path.home() / ".hermes"


def _resolve_presence_file() -> Path:
    custom = os.environ.get("HERMES_PRESENCE_FILE", "").strip()
    if custom:
        return Path(custom).expanduser().resolve()
    return _resolve_hermes_home() / "presence" / "live-state.json"


def handle(event_type: str, context: dict[str, Any]) -> None:
    global _STARTED_AT_MS
    now_ms = int(time.time() * 1000)

    if event_type in ("gateway:startup", "session:reset", "session:end"):
        activity = "idle"
        if event_type != "session:end":
            _STARTED_AT_MS = now_ms
    elif event_type in ("session:start", "agent:start"):
        activity = "thinking"
        if _STARTED_AT_MS is None or event_type == "session:start":
            _STARTED_AT_MS = now_ms
    elif event_type == "agent:step":
        tool_names = context.get("tool_names") or []
        activity = "tool" if tool_names else "thinking"
    elif event_type == "agent:end":
        activity = "completed"
    else:
        activity = "thinking"

    tool_names = context.get("tool_names") or []
    latest_tool = tool_names[-1] if isinstance(tool_names, list) and tool_names else None

    payload: dict[str, Any] = {
        "version": 1,
        "source": "gateway-hook",
        "event": event_type,
        "activity": activity,
        "sessionId": context.get("session_id"),
        "profileName": os.environ.get("HERMES_PROFILE", "").strip() or "default",
        "platform": context.get("platform"),
        "model": context.get("model"),
        "provider": context.get("provider"),
        "iteration": context.get("iteration"),
        "startedAtMs": _STARTED_AT_MS or now_ms,
        "updatedAtMs": now_ms,
    }
    if latest_tool:
        payload["toolName"] = str(latest_tool)

    try:
        target = _resolve_presence_file()
        target.parent.mkdir(parents=True, exist_ok=True)
        tmp = target.with_suffix(".tmp")
        tmp.write_text(json.dumps(payload, separators=(",", ":")), encoding="utf-8")
        os.replace(tmp, target)
    except Exception:
        pass
