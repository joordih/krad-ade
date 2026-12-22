#!/usr/bin/env python3
"""Report what a coding agent really offers over ACP (JSON-RPC over stdio).

  probe_acp.py -- kimi acp
  probe_acp.py --set-modes -- agy acp
  probe_acp.py --turn "Create a file a.txt with the word hi" -- commandcode acp

Without --turn it opens an empty session and spends no tokens. It works in a new
temporary folder, refuses every permission the agent asks for, and deletes the
session it opened when the agent supports it.
"""
import argparse
import collections
import json
import queue
import shutil
import subprocess
import sys
import tempfile
import threading
import time

METHOD_NOT_FOUND = -32601


class Agent:
    def __init__(self, command, cwd):
        self.process = subprocess.Popen(
            command, cwd=cwd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, text=True, bufsize=1)
        self.inbox = queue.Queue()
        self.stderr = collections.deque(maxlen=8)
        self.noise = 0
        self.last_id = 0
        self.updates = collections.Counter()
        self.asks = []
        self.text = ""
        threading.Thread(target=self._read_out, daemon=True).start()
        threading.Thread(target=self._read_err, daemon=True).start()

    def _read_out(self):
        for line in self.process.stdout:
            try:
                message = json.loads(line)
            except ValueError:
                self.noise += 1
                continue
            if isinstance(message, dict):
                self.inbox.put(message)
        self.inbox.put(None)

    def _read_err(self):
        for line in self.process.stderr:
            self.stderr.append(line.rstrip()[:200])

    def _send(self, message):
        try:
            self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
            self.process.stdin.flush()
        except OSError:
            pass

    def _serve(self, message):
        method, params = message["method"], message.get("params") or {}
        if method == "session/update":
            update = params.get("update") or {}
            kind = update.get("sessionUpdate", "?")
            self.updates[kind] += 1
            if kind == "agent_message_chunk":
                self.text += (update.get("content") or {}).get("text", "")
        if "id" not in message:
            return
        if method == "session/request_permission":
            options = params.get("options") or []
            self.asks.append({
                "title": (params.get("toolCall") or {}).get("title"),
                "options": [(o.get("name"), o.get("kind")) for o in options]})
            refusal = next((o for o in options if o.get("kind") == "reject_once"), None)
            outcome = ({"outcome": "selected", "optionId": refusal["optionId"]}
                       if refusal else {"outcome": "cancelled"})
            self._send({"id": message["id"], "result": {"outcome": outcome}})
            return
        self.updates["request:" + method] += 1
        self._send({"id": message["id"],
                    "error": {"code": METHOD_NOT_FOUND, "message": "not offered by the probe"}})

    def request(self, method, params, timeout):
        self.last_id += 1
        wanted = self.last_id
        self._send({"id": wanted, "method": method, "params": params})
        deadline = time.monotonic() + timeout
        while (left := deadline - time.monotonic()) > 0:
            try:
                message = self.inbox.get(timeout=left)
            except queue.Empty:
                break
            if message is None:
                return None, "the process ended (exit %s)" % self.process.wait()
            if "method" in message:
                self._serve(message)
            elif message.get("id") == wanted:
                if "error" in message:
                    error = message["error"]
                    return None, "%s %s" % (error.get("code"), error.get("message"))
                return message.get("result") or {}, None
        return None, "no answer in %ss" % timeout

    def drain(self, seconds):
        deadline = time.monotonic() + seconds
        while (left := deadline - time.monotonic()) > 0:
            try:
                message = self.inbox.get(timeout=left)
            except queue.Empty:
                return
            if message is None:
                return
            if "method" in message:
                self._serve(message)

    def close(self):
        self.process.terminate()
        try:
            self.process.wait(3)
        except subprocess.TimeoutExpired:
            self.process.kill()


def compact(value, limit=600):
    text = json.dumps(value, ensure_ascii=False)
    return text if len(text) <= limit else text[:limit] + "…"


def option_values(option):
    values = []
    for entry in option.get("options") or []:
        nested = entry.get("options")
        values += [o.get("value") for o in nested] if nested else [entry.get("value")]
    return values


def show_session(session):
    modes = session.get("modes") or {}
    if modes:
        print("modes       ", [m.get("id") for m in modes.get("availableModes") or []],
              "current:", modes.get("currentModeId"))
    else:
        print("modes        none declared")
    options = session.get("configOptions") or []
    for option in options:
        values = option_values(option)
        print("option      ", option.get("id"), "category=%s" % option.get("category"),
              "current=%s" % option.get("currentValue"),
              "%d values: %s" % (len(values), values[:8]))
    if not options:
        print("options      none declared")
    models = (session.get("models") or {}).get("availableModels") or []
    if models:
        print("models      ", len(models), [m.get("modelId") for m in models][:8])


def probe(agent, args, cwd):
    info, error = agent.request("initialize", {
        "protocolVersion": 1, "clientCapabilities": {},
        "clientInfo": {"name": "acp-probe", "version": "1"}}, args.timeout)
    if error:
        print("initialize   FAILED:", error)
        return 1
    print("agent       ", compact(info.get("agentInfo")), "protocol", info.get("protocolVersion"))
    print("capabilities", compact(info.get("agentCapabilities"), 1500))
    print("auth methods", [m.get("id") for m in info.get("authMethods") or []])
    session, error = agent.request("session/new", {"cwd": cwd, "mcpServers": []}, args.timeout)
    if error:
        print("session/new  FAILED:", error)
        return 1
    show_session(session)
    known = {"sessionId": session.get("sessionId")}
    modes = session.get("modes") or {}
    if args.set_modes:
        for mode in modes.get("availableModes") or []:
            _, error = agent.request("session/set_mode", {**known, "modeId": mode["id"]}, args.timeout)
            print("set_mode    ", mode["id"], "->", error or "accepted")
        if modes.get("currentModeId"):
            agent.request("session/set_mode", {**known, "modeId": modes["currentModeId"]}, args.timeout)
    if args.mode:
        _, error = agent.request("session/set_mode", {**known, "modeId": args.mode}, args.timeout)
        print("set_mode    ", args.mode, "->", error or "accepted")
    if args.turn:
        result, error = agent.request("session/prompt", {
            **known, "prompt": [{"type": "text", "text": args.turn}]}, args.turn_timeout)
        print("turn        ", error or compact(result))
        print("answer      ", repr(agent.text[:400]))
        if not error and not agent.text and not agent.asks:
            print("warning      the turn ended with no text: check the agent's sign-in and its log")
        for ask in agent.asks:
            print("permission  ", compact(ask))
        if not agent.asks:
            print("permission   none asked")
    agent.drain(1)
    print("updates     ", dict(agent.updates))
    offered = ((info.get("agentCapabilities") or {}).get("sessionCapabilities") or {})
    if "delete" in offered:
        _, error = agent.request("session/delete", known, args.timeout)
        print("cleanup     ", error or "session deleted")
    else:
        print("cleanup      no session/delete: one session stays in the agent's history")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--timeout", type=int, default=30, help="seconds for each request")
    parser.add_argument("--turn", metavar="PROMPT", help="run one model turn (spends tokens)")
    parser.add_argument("--turn-timeout", type=int, default=180)
    parser.add_argument("--mode", help="mode id to set before the turn")
    parser.add_argument("--set-modes", action="store_true",
                        help="try every declared mode, then go back to the first one")
    parser.add_argument("command", nargs="+", help="the agent's ACP command, after --")
    args = parser.parse_args()
    if not shutil.which(args.command[0]):
        print("not on PATH:", args.command[0])
        return 2
    with tempfile.TemporaryDirectory(prefix="acp-probe-", ignore_cleanup_errors=True) as cwd:
        agent = Agent(args.command, cwd)
        try:
            status = probe(agent, args, cwd)
        finally:
            agent.close()
        if agent.noise:
            print("warning     ", agent.noise, "stdout lines were not JSON")
        if status and agent.stderr:
            print("stderr      ", *agent.stderr, sep="\n  ")
    return status


if __name__ == "__main__":
    sys.exit(main())
