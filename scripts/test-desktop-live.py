"""Exercise the Windows UI and official App Server against a loopback provider."""

import argparse
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
from queue import Queue
import subprocess
from tempfile import TemporaryDirectory
from threading import Event, Thread
from time import monotonic, sleep
from uuid import uuid4


PARTIAL = "A partial fixture reply"
COMPLETE = "A complete fixture reply"


def run_test(binary, agent, home, server, received, sent_delta, release):
    session = f"opencodex-live-{uuid4().hex}"

    def desktop(*arguments):
        result = subprocess.run(
            [agent, *arguments, "--session", session],
            capture_output=True, text=True, encoding="utf-8", timeout=15,
        )
        response = json.loads(result.stdout)
        if not response["ok"]:
            raise RuntimeError(f"{arguments[0]}: {response['error']}")
        return response["data"]

    def nodes(node):
        if node:
            yield node
            for child in node.get("children") or ():
                yield from nodes(child)

    def snapshot(*arguments, window_id=None):
        limits = ("--max-depth", "12", "--timeout-ms", "8500") if window_id else ("--max-depth", "20")
        result = desktop("snapshot", "--window-id", window_id or window, *limits, *arguments)
        if not result["complete"]:
            raise RuntimeError("Incomplete OpenCodex accessibility tree")
        return list(nodes(result["tree"]))

    def control(tree, name, action, role=None):
        matches = [
            node["ref_id"] for node in tree
            if node.get("name") == name and action in (node.get("available_actions") or ())
            and (role is None or node.get("role") == role)
        ]
        if len(matches) != 1:
            raise RuntimeError(f"Expected one {name} control supporting {action}, found {len(matches)}")
        return matches[0]

    def wait_for(test, description):
        deadline = monotonic() + 10
        while monotonic() < deadline:
            tree = snapshot()
            if test(tree):
                return tree
            sleep(0.1)
        labels = [node["name"] for node in tree if node.get("name")]
        raise RuntimeError(f"OpenCodex did not expose {description}. Exposed labels: {labels[:30]}")

    def send(prompt):
        desktop("set-value", control(snapshot(), "Message", "SetValue"), prompt)
        desktop("click", control(snapshot(), "Send", "Click"))
        request = received.get(timeout=10)
        if prompt.encode() not in request:
            raise RuntimeError("The loopback provider did not receive the submitted draft")
        return json.loads(request)

    def has_text(tree, value):
        return any(value in (node.get("name"), node.get("value")) for node in tree)

    def cancel_image_picker():
        desktop("click", control(snapshot(), "Attach images", "Click"))
        deadline = monotonic() + 6
        while monotonic() < deadline:
            dialogs = [
                entry["id"] for entry in desktop("list-windows")
                if entry["pid"] == launch["pid"] and entry["title"] == "Open"
            ]
            if len(dialogs) == 1:
                break
            sleep(0.1)
        else:
            raise RuntimeError("The test instance did not open its file picker")
        dialog = dialogs[0]
        desktop("click", control(snapshot(window_id=dialog), "Cancel", "Click"))

    (home / "config.toml").write_text(
        'model = "gpt-5.4"\nmodel_provider = "parity_loopback"\n'
        '[model_providers.parity_loopback]\nname = "Parity loopback fixture"\n'
        f'base_url = "http://127.0.0.1:{server.server_port}/v1"\nwire_api = "responses"\n',
        encoding="utf-8",
    )
    launch = desktop("launch", binary, "--no-attach", "--cwd", str(home),
                     "--env", f"CODEX_HOME={home}")
    window = launch["window"]["id"]
    try:
        snapshot("--wait-for", "textfield:Message", "--wait-timeout", "7000")
        wait_for(lambda tree: any((node.get("name") or "").startswith("Connected")
                                  for node in tree), "a connected status")

        send("OpenCodex fixture failure")
        tree = snapshot("--wait-for", "status:Turn failed", "--wait-timeout", "7000")
        editor = control(tree, "Message", "SetValue")
        if desktop("get", editor, "--property", "value")["value"] != "":
            raise RuntimeError("The accepted draft was not cleared")
        control(snapshot(), "Send", "Click")

        tree = snapshot()
        desktop("toggle", control(tree, "Model and effort", "Toggle"))
        tree = wait_for(lambda tree: any(node.get("name") == "Select model"
                                        for node in tree), "model navigation")
        desktop("click", control(tree, "Select model", "Click"))
        tree = wait_for(lambda tree: any(node.get("name") == "GPT-6.2-Sol"
                                        for node in tree), "the GPT-6.2-Sol catalog entry")
        desktop("click", control(tree, "GPT-6.2-Sol", "Click"))
        tree = wait_for(lambda tree: any(node.get("name") == "Low"
                                        for node in tree), "the Low effort option")
        desktop("click", control(tree, "Low", "Click"))
        desktop("toggle", control(snapshot(), "Model and effort", "Toggle"))
        request = send("OpenCodex fixture completion")
        if request.get("model") != "gpt-6.2-sol" or (request.get("reasoning") or {}).get("effort") != "low":
            raise RuntimeError(f"Unexpected model or effort: {request.get('model')}, {request.get('reasoning')}")
        tree = wait_for(lambda tree: any((node.get("name") or "").startswith("Connected")
                                         for node in tree)
                        and any(node.get("name") == "Send" for node in tree),
                        "a return to Send after successful completion")
        control(tree, "Send", "Click")
        wait_for(lambda tree: has_text(tree, COMPLETE), "the completed reply in the transcript")

        send("OpenCodex fixture interruption")
        if not sent_delta.wait(timeout=7):
            raise RuntimeError("The fixture did not start streaming")
        tree = wait_for(lambda tree: has_text(tree, PARTIAL), "the partial reply before completion")
        desktop("click", control(tree, "Stop", "Click"))
        tree = snapshot("--wait-for", "status:Turn interrupted", "--wait-timeout", "7000")
        control(tree, "Send", "Click")
        wait_for(lambda tree: has_text(tree, PARTIAL), "the retained partial reply after Stop")
        cancel_image_picker()
        wait_for(lambda tree: any(node.get("name") == "Attach images"
                                  and "Click" in (node.get("available_actions") or ())
                                  for node in tree), "the attachment action after cancel")

        print("Agent Desktop passed: model and effort, streaming, Stop, failure recovery, and native picker cancellation.")
    finally:
        release.set()
        # Close hides the live window. End only the exact disposable instance we launched.
        desktop_window = launch["window"]
        if desktop_window["app_name"].casefold() == Path(binary).name.casefold():
            subprocess.run(
                ["taskkill", "/PID", str(launch["pid"]), "/F"],
                capture_output=True, timeout=10,
            )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--agent-desktop", type=Path, default=Path(os.environ["APPDATA"]) /
                        "npm/node_modules/agent-desktop/bin/agent-desktop-win32-x64.exe")
    args = parser.parse_args()
    received = Queue()
    sent_delta = Event()
    release = Event()

    class ModelFixture(BaseHTTPRequestHandler):
        def do_POST(self):
            body = self.rfile.read(int(self.headers["Content-Length"]))
            received.put(body)
            messages = json.loads(body).get("input", [])
            user = next((item for item in reversed(messages) if item.get("role") == "user"), {})
            prompt = json.dumps(user)
            if "fixture failure" in prompt:
                self.send_error(400, "Deliberate fixture failure")
                return
            hold = "fixture interruption" in prompt
            reply = PARTIAL if hold else COMPLETE
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.end_headers()
            response_id = uuid4().hex
            item = {"type": "message", "role": "assistant", "id": response_id,
                    "content": [{"type": "output_text", "text": ""}]}
            self.event("response.created", response={"id": response_id})
            self.event("response.output_item.added", item=item)
            self.event("response.output_text.delta", delta=reply)
            if hold:
                sent_delta.set()
                release.wait(timeout=20)
                return
            item["content"][0]["text"] = reply
            self.event("response.output_item.done", item=item)
            self.event("response.completed", response={"id": response_id})

        def event(self, name, **data):
            self.wfile.write(f"event: {name}\ndata: {json.dumps(dict(type=name, **data))}\n\n".encode())
            self.wfile.flush()

        def log_message(self, *_arguments):
            pass

    with TemporaryDirectory(prefix="opencodex-parity-", ignore_cleanup_errors=True) as temp:
        with ThreadingHTTPServer(("127.0.0.1", 0), ModelFixture) as server:
            worker = Thread(target=server.serve_forever)
            worker.start()
            try:
                run_test(str(args.executable.resolve(strict=True)),
                         str(args.agent_desktop.resolve(strict=True)), Path(temp), server,
                         received, sent_delta, release)
            finally:
                server.shutdown()
                worker.join()


if __name__ == "__main__":
    main()
