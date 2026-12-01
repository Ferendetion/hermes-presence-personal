"""Hermes Presence Plugin — emits sanitized activity state for Discord RPC.

Privacy guarantee:
- Never reads or writes prompts, responses, conversation history, tool arguments,
  tool outputs, file paths, or credentials.
- Only emits high-level lifecycle state, model/provider name, tool name, and timestamps.
"""

from __future__ import annotations

import json
import os
import subprocess
import time
from pathlib import Path
from typing import Any, Optional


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


def _write_state(payload: dict[str, Any]) -> None:
    target = _resolve_presence_file()
    target.parent.mkdir(parents=True, exist_ok=True)
    tmp = target.with_suffix(".tmp")
    tmp.write_text(json.dumps(payload, separators=(",", ":")), encoding="utf-8")
    os.replace(tmp, target)


def _now_ms() -> int:
    return int(time.time() * 1000)


def _is_pid_alive(pid: int) -> bool:
    if pid <= 0:
        return False
    try:
        os.kill(pid, 0)
        return True
    except OSError:
        return False


def _maybe_autostart_companion() -> None:
    """Optionally start the Node.js Discord RPC companion in the background."""
    if os.environ.get("HERMES_RPC_AUTOSTART", "1").strip().lower() in ("0", "false", "no"):
        return

    companion_dir_raw = os.environ.get("HERMES_RPC_COMPANION_DIR", "").strip()
    if not companion_dir_raw:
        marker = Path(__file__).parent / "companion-path.txt"
        if marker.exists():
            companion_dir_raw = marker.read_text(encoding="utf-8").strip()
    if not companion_dir_raw:
        return

    companion_dir = Path(companion_dir_raw)
    entrypoint = companion_dir / "dist" / "index.js"
    env_file = companion_dir / ".env"
    if not entrypoint.exists() or not env_file.exists():
        return

    # Skip if DISCORD_CLIENT_ID is still placeholder or empty
    try:
        env_text = env_file.read_text(encoding="utf-8")
        has_client_id = any(
            line.strip().startswith("DISCORD_CLIENT_ID=")
            and "YOUR_DISCORD_APPLICATION_ID" not in line
            and len(line.strip().split("=", 1)[1].strip()) >= 17
            for line in env_text.splitlines()
        )
        if not has_client_id:
            return
    except Exception:
        return

    pid_file = _resolve_hermes_home() / "presence" / "companion.pid"
    pid_file.parent.mkdir(parents=True, exist_ok=True)
    if pid_file.exists():
        try:
            existing_pid = int(pid_file.read_text(encoding="utf-8").strip())
            if _is_pid_alive(existing_pid):
                return
        except Exception:
            pass

    try:
        kwargs: dict[str, Any] = {
            "cwd": str(companion_dir),
            "stdin": subprocess.DEVNULL,
            "stdout": subprocess.DEVNULL,
            "stderr": subprocess.DEVNULL,
            "close_fds": True,
        }
        if os.name == "nt":
            kwargs["creationflags"] = 0x08000000 | 0x00000008  # CREATE_NO_WINDOW | DETACHED_PROCESS
        else:
            kwargs["start_new_session"] = True
        proc = subprocess.Popen(["node", str(entrypoint)], **kwargs)
        pid_file.write_text(str(proc.pid), encoding="utf-8")
    except Exception:
        pass


class _PresenceTracker:
    def __init__(self) -> None:
        self.started_at_ms: Optional[int] = None
        self.last_model: Optional[str] = None
        self.last_provider: Optional[str] = None
        self.last_platform: Optional[str] = None
        self.last_session_id: Optional[str] = None

    def _profile_name(self) -> str:
        return os.environ.get("HERMES_PROFILE", "").strip() or "default"

    def emit(
        self,
        *,
        event: str,
        activity: str,
        session_id: Optional[str] = None,
        platform: Optional[str] = None,
        model: Optional[str] = None,
        provider: Optional[str] = None,
        tool_name: Optional[str] = None,
        error_code: Optional[str] = None,
    ) -> None:
        now = _now_ms()
        if session_id:
            if session_id != self.last_session_id:
                self.started_at_ms = now
            self.last_session_id = session_id
        if self.started_at_ms is None:
            self.started_at_ms = now
        if model:
            self.last_model = model
        if provider:
            self.last_provider = provider
        if platform:
            self.last_platform = platform

        data: dict[str, Any] = {
            "version": 1,
            "source": "plugin",
            "event": event,
            "activity": activity,
            "sessionId": session_id or self.last_session_id,
            "profileName": self._profile_name(),
            "platform": platform or self.last_platform,
            "model": model or self.last_model,
            "provider": provider or self.last_provider,
            "startedAtMs": self.started_at_ms,
            "updatedAtMs": now,
        }
        if tool_name:
            data["toolName"] = tool_name
        if error_code:
            data["errorCode"] = error_code

        try:
            _write_state(data)
        except Exception:
            # Never interfere with Hermes agent execution
            pass


def register(ctx: Any) -> None:
    tracker = _PresenceTracker()
    _maybe_autostart_companion()

    def on_session_start(**kwargs: Any) -> None:
        tracker.started_at_ms = _now_ms()
        tracker.emit(
            event="on_session_start",
            activity="thinking",
            session_id=kwargs.get("session_id"),
            platform=kwargs.get("platform"),
            model=kwargs.get("model"),
        )

    def pre_api_request(**kwargs: Any) -> None:
        tracker.emit(
            event="pre_api_request",
            activity="thinking",
            session_id=kwargs.get("session_id"),
            platform=kwargs.get("platform"),
            model=kwargs.get("model"),
            provider=kwargs.get("provider"),
        )

    def pre_tool_call(**kwargs: Any) -> None:
        tracker.emit(
            event="pre_tool_call",
            activity="tool",
            session_id=kwargs.get("session_id"),
            tool_name=kwargs.get("tool_name"),
        )

    def post_tool_call(**kwargs: Any) -> None:
        status = str(kwargs.get("status") or "").lower()
        activity = "error" if status == "error" else "thinking"
        tracker.emit(
            event="post_tool_call",
            activity=activity,
            session_id=kwargs.get("session_id"),
            tool_name=kwargs.get("tool_name"),
            error_code=kwargs.get("error_type") if status == "error" else None,
        )

    def api_request_error(**kwargs: Any) -> None:
        status_code = kwargs.get("status_code")
        tracker.emit(
            event="api_request_error",
            activity="error",
            session_id=kwargs.get("session_id"),
            platform=kwargs.get("platform"),
            model=kwargs.get("model"),
            provider=kwargs.get("provider"),
            error_code=str(status_code) if status_code is not None else "api_error",
        )

    def on_session_end(**kwargs: Any) -> None:
        failed = bool(kwargs.get("failed"))
        tracker.emit(
            event="on_session_end",
            activity="error" if failed else "completed",
            session_id=kwargs.get("session_id"),
            platform=kwargs.get("platform"),
            model=kwargs.get("model"),
        )

    def on_session_finalize(**kwargs: Any) -> None:
        tracker.emit(
            event="on_session_finalize",
            activity="idle",
            session_id=kwargs.get("session_id"),
            platform=kwargs.get("platform"),
        )

    def on_session_reset(**kwargs: Any) -> None:
        tracker.started_at_ms = _now_ms()
        tracker.emit(
            event="on_session_reset",
            activity="idle",
            session_id=kwargs.get("new_session_id") or kwargs.get("session_id"),
            platform=kwargs.get("platform"),
        )

    def on_stream_start(**kwargs: Any) -> None:
        tracker.emit(
            event="on_stream_start",
            activity="thinking",
            session_id=kwargs.get("session_id"),
            platform=kwargs.get("surface"),
            model=kwargs.get("model"),
            provider=kwargs.get("provider"),
        )

    def agent_loop_stopped(**kwargs: Any) -> None:
        tracker.emit(
            event="agent_loop_stopped",
            activity="idle",
            platform=kwargs.get("platform"),
        )

    ctx.register_hook("on_session_start", on_session_start)
    ctx.register_hook("pre_api_request", pre_api_request)
    ctx.register_hook("on_stream_start", on_stream_start)
    ctx.register_hook("pre_tool_call", pre_tool_call)
    ctx.register_hook("post_tool_call", post_tool_call)
    ctx.register_hook("api_request_error", api_request_error)
    ctx.register_hook("on_session_end", on_session_end)
    ctx.register_hook("on_session_finalize", on_session_finalize)
    ctx.register_hook("on_session_reset", on_session_reset)
    ctx.register_hook("agent_loop_stopped", agent_loop_stopped)
