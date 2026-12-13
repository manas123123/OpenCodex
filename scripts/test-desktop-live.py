"""Exercise the Windows UI and official App Server against a loopback provider."""

import argparse
import ctypes
from ctypes import wintypes
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
from queue import Queue
import subprocess
import struct
import time
from tempfile import TemporaryDirectory
from threading import Event, Thread
from time import monotonic, sleep
from uuid import uuid4
import zlib


PARTIAL = "A partial fixture reply"
COMPLETE = "A complete fixture reply"
DIAGRAM = "flowchart LR\n    A[Start] --> B[Finish]"
MIXED_PROMPT = "OpenCodex fixture text plus image"


def check_tray_quit(pid):
    """Send the same Win32 message that the tray Quit command posts."""
    user = ctypes.WinDLL("user32", use_last_error=True)
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    enum_window = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user.EnumWindows.argtypes = (enum_window, wintypes.LPARAM)
    user.GetWindowThreadProcessId.argtypes = (wintypes.HWND, ctypes.POINTER(wintypes.DWORD))
    user.GetWindowTextW.argtypes = (wintypes.HWND, wintypes.LPWSTR, ctypes.c_int)
    user.IsWindowVisible.argtypes = (wintypes.HWND,)
    user.PostMessageW.argtypes = (wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)
    kernel.OpenProcess.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.DWORD)
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.WaitForSingleObject.argtypes = (wintypes.HANDLE, wintypes.DWORD)
    kernel.WaitForSingleObject.restype = wintypes.DWORD
    kernel.CloseHandle.argtypes = (wintypes.HANDLE,)
    windows = []

    @enum_window
    def collect(handle, _):
        owner = wintypes.DWORD()
        user.GetWindowThreadProcessId(handle, ctypes.byref(owner))
        title = ctypes.create_unicode_buffer(64)
        if owner.value == pid and user.GetWindowTextW(handle, title, len(title)) and title.value == "OpenCodex":
            windows.append(handle)
        return True

    user.EnumWindows(collect, 0)
    if len(windows) != 1 or not user.IsWindowVisible(windows[0]):
        raise RuntimeError("Expected one visible window owned by the disposable OpenCodex process")
    window = windows[0]
    children = subprocess.run(
        ["powershell.exe", "-NoProfile", "-Command",
         f'(Get-CimInstance Win32_Process -Filter "ParentProcessId={int(pid)}" | '
         r"Where-Object { $_.Name -eq 'codex.exe' -and $_.CommandLine -match 'app-server' }).ProcessId"],
        check=True, capture_output=True, text=True, timeout=10,
    ).stdout.split()
    if len(children) != 1:
        raise RuntimeError("Expected one official App Server child before Quit")

    handles = []
    try:
        for process in (pid, int(children[0])):
            handle = kernel.OpenProcess(0x00100000, False, process)  # SYNCHRONIZE
            if not handle:
                raise ctypes.WinError(ctypes.get_last_error())
            handles.append(handle)
        if not user.PostMessageW(window, 0x0010, 0, 0):  # WM_CLOSE
            raise ctypes.WinError(ctypes.get_last_error())
        deadline = monotonic() + 5
        while user.IsWindowVisible(window) and monotonic() < deadline:
            sleep(0.05)
        if user.IsWindowVisible(window) or any(kernel.WaitForSingleObject(h, 0) != 258 for h in handles):
            raise RuntimeError("Window Close did not hide the window and keep both processes alive")
        if not user.PostMessageW(window, 0x8000 + 58, 0, 0):  # tray.rs QUIT_MESSAGE
            raise ctypes.WinError(ctypes.get_last_error())
        if any(kernel.WaitForSingleObject(h, 5000) != 0 for h in handles):
            raise RuntimeError("Tray Quit did not exit OpenCodex and its App Server child")
    finally:
        for handle in handles:
            kernel.CloseHandle(handle)


def write_fixture_config(home, port):
    (home / "config.toml").write_text(
        'model = "gpt-5.4"\nmodel_reasoning_effort = "medium"\nmodel_provider = "parity_loopback"\n'
        '[model_providers.parity_loopback]\nname = "Parity loopback fixture"\n'
        f'base_url = "http://127.0.0.1:{port}/v1"\nwire_api = "responses"\n',
        encoding="utf-8",
    )


def run_mixed_prompt_test(binary, home, port, received):
    home.mkdir()
    write_fixture_config(home, port)
    def chunk(kind, data):
        payload = kind + data
        return struct.pack(">I", len(data)) + payload + struct.pack(">I", zlib.crc32(payload))

    (home / "mixed-image.png").write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(b"\x00\xff\x00\x00")) + chunk(b"IEND", b"")
    )
    env = dict(os.environ, CODEX_HOME=str(home), OPENCODEX_WORKSPACE=str(home),
               OPENCODEX_LOCAL_IMAGE_FIXTURE=str(port), NO_PROXY="127.0.0.1,localhost")
    subprocess.run([binary, "--ignored", "mixed_prompt_reaches_loopback"], cwd=home,
                   env=env, check=True, timeout=25)
    request = json.loads(received.get(timeout=5))
    user = next(item for item in reversed(request["input"]) if item.get("role") == "user")
    parts = user["content"]
    if not any(part.get("type") == "input_text" and part.get("text") == MIXED_PROMPT for part in parts):
        raise RuntimeError("The loopback provider did not receive the exact draft text")
    images = [part for part in parts if part.get("type") == "input_image"]
    if len(images) != 1 or not images[0].get("image_url", "").startswith("data:image/"):
        raise RuntimeError("The text and encoded image were not in the same provider message")
    print("The local provider received the exact composer text and one image in the same message.")


def run_test(binary, agent, home, server, received, sent_delta, release):
    session = f"opencodex-live-{uuid4().hex}"
    timings = {}

    def desktop(*arguments, allow_pending_value=False):
        result = subprocess.run(
            [agent, *arguments, "--session", session],
            capture_output=True, text=True, encoding="utf-8", timeout=15,
        )
        response = json.loads(result.stdout)
        if not response["ok"]:
            error = response["error"]
            if (allow_pending_value and error.get("details", {}).get("kind") == "post_action_verification"
                    and error.get("disposition", {}).get("delivery") == "delivered_unverified"):
                return None
            raise RuntimeError(f"{arguments[0]}: {error}")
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
        set_draft(prompt)
        send_ref = control(snapshot(), "Send", "Click")
        started = monotonic()
        desktop("click", send_ref)
        request = received.get(timeout=10)
        if prompt.encode() not in request:
            raise RuntimeError("The loopback provider did not receive the submitted draft")
        if prompt == "OpenCodex fixture interruption":
            timings["stream_action_started"] = started
            timings["send_to_provider_ms"] = round((monotonic() - started) * 1000)
        return json.loads(request)

    def has_text(tree, value):
        return any(value in (node.get("name"), node.get("value")) for node in tree)

    def click(name):
        tree = wait_for(lambda tree: any(node.get("name") == name and node.get("role") == "button"
                                        and "Click" in (node.get("available_actions") or ())
                                        for node in tree), f"the {name} action")
        desktop("click", control(tree, name, "Click", "button"))

    def set_draft(text):
        update = desktop("set-value", control(snapshot(), "Message", "SetValue"), text,
                         allow_pending_value=True)
        if update is None:
            wait_for(lambda tree: desktop("get", control(tree, "Message", "SetValue"),
                                          "--property", "value")["value"] == text,
                     "the unverified draft write to settle")

    def expect_draft(text):
        editor = control(snapshot(), "Message", "SetValue")
        if desktop("get", editor, "--property", "value")["value"] != text:
            raise RuntimeError("The wrong draft was visible after navigation")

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

    write_fixture_config(home, server.server_port)
    launch_started = monotonic()
    launch = desktop("launch", binary, "--no-attach", "--cwd", str(home),
                     "--env", f"CODEX_HOME={home}", "--env", f"OPENCODEX_WORKSPACE={home}")
    window = launch["window"]["id"]
    tray_quit_verified = False
    try:
        snapshot("--wait-for", "textfield:Message", "--wait-timeout", "7000")
        wait_for(lambda tree: any((node.get("name") or "").startswith("Connected")
                                  for node in tree), "a connected status")
        timings["launch_to_connected_ms"] = round((monotonic() - launch_started) * 1000)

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
        timings["send_to_first_observed_delta_ms"] = round((monotonic() - timings.pop("stream_action_started")) * 1000)
        desktop("click", control(tree, "Stop", "Click"))
        tree = snapshot("--wait-for", "status:Turn interrupted", "--wait-timeout", "7000")
        control(tree, "Send", "Click")
        wait_for(lambda tree: has_text(tree, PARTIAL), "the retained partial reply after Stop")
        cancel_image_picker()
        wait_for(lambda tree: any(node.get("name") == "Attach images"
                                  and "Click" in (node.get("available_actions") or ())
                                  for node in tree), "the attachment action after cancel")

        draft_a, draft_b = "Unsent in the first chat", "Unsent in the diagram chat"
        title_a, title_b = "OpenCodex fixture failure", "OpenCodex fixture diagram"
        set_draft(draft_a)
        desktop("toggle", control(snapshot(), "Hide sidebar", "Toggle"))
        wait_for(lambda tree: has_text(tree, "Show sidebar") and not has_text(tree, "New chat"),
                 "a hidden live sidebar")
        expect_draft(draft_a)
        desktop("toggle", control(snapshot(), "Show sidebar", "Toggle"))
        click("Light theme")
        wait_for(lambda tree: has_text(tree, "Dark theme"), "the light theme selection")
        click("Dark theme")
        click("New chat")
        expect_draft("")

        desktop("toggle", control(snapshot(), "Model and effort", "Toggle"))
        click("Select model")
        click("GPT-6.2-Sol")
        click("Low")
        click("Select model")
        click("Use chat settings")
        desktop("toggle", control(snapshot(), "Model and effort", "Toggle"))
        request = send(title_b)
        if request.get("model") != "gpt-5.4" or (request.get("reasoning") or {}).get("effort") != "medium":
            raise RuntimeError("Reset did not restore the fixture's default model and effort")

        wait_for(lambda tree: has_text(tree, "Open Mermaid diagram"), "the inline diagram")
        click("Open Mermaid diagram")
        wait_for(lambda tree: has_text(tree, "Close diagram"), "the diagram viewer")
        click("Zoom diagram in")
        wait_for(lambda tree: has_text(tree, "Diagram zoom 125 percent"), "diagram zoom in")
        click("Zoom diagram out")
        wait_for(lambda tree: has_text(tree, "Diagram zoom 100 percent"), "diagram zoom out")
        click("Zoom diagram in")
        click("Fit")
        wait_for(lambda tree: has_text(tree, "Diagram zoom 100 percent"), "diagram fit reset")
        click("Source")
        wait_for(lambda tree: any((node.get("name") or "").strip() == DIAGRAM for node in tree),
                 "the diagram source in the viewer")
        click("Diagram")
        click("Close diagram")
        wait_for(lambda tree: not has_text(tree, "Close diagram"), "the closed viewer")

        set_draft(draft_b)
        started = monotonic()
        click(title_a)
        wait_for(lambda tree: has_text(tree, "OpenCodex fixture completion"),
                 "the first chat's restored history")
        timings["open_saved_chat_ms"] = round((monotonic() - started) * 1000)
        expect_draft(draft_a)
        click(title_b)
        wait_for(lambda tree: has_text(tree, "Open Mermaid diagram"), "the diagram chat's restored history")
        expect_draft(draft_b)
        resumed = send("OpenCodex fixture resume")
        chat_key = request.get("prompt_cache_key")
        if not chat_key or resumed.get("prompt_cache_key") != chat_key or not any(
            title_b in json.dumps(item) for item in resumed["input"][:-1]
        ):
            raise RuntimeError("The resumed request did not keep the diagram chat's context")
        wait_for(lambda tree: has_text(tree, COMPLETE), "the resumed chat reply")
        click("Usage and context")
        wait_for(lambda tree: has_text(tree, "Latest request tokens · 16"), "authoritative chat token totals")
        wait_for(lambda tree: any("300 min · 11.0% used" in (node.get("name") or "") for node in tree),
                 "the rate-limit window reported by the fixture")
        click("Refresh usage")
        click("Hide usage details")

        click("Sandbox permissions")
        click("Read only · Ask")
        send("OpenCodex fixture command decline")
        wait_for(lambda tree: has_text(tree, "Command approval"), "a scoped command approval")
        click("Decline")
        declined = json.loads(received.get(timeout=15))
        outcome = next(item for item in reversed(declined["input"]) if item.get("type") == "function_call_output")
        if "fixture command output" in str(outcome.get("output")):
            raise RuntimeError("The declined command ran")
        wait_for(lambda tree: any(has_text(tree, status) for status in ("Command · Declined", "Command · Failed")),
                 "the declined activity card")

        wait_for(lambda tree: has_text(tree, "Send"), "Send after the declined command")
        send("OpenCodex fixture command allow")
        wait_for(lambda tree: has_text(tree, "Command approval"), "the second scoped approval")
        click("Allow once")
        allowed = json.loads(received.get(timeout=15))
        outcome = next(item for item in reversed(allowed["input"]) if item.get("type") == "function_call_output")
        if "fixture command output" not in str(outcome.get("output")):
            raise RuntimeError(f"The approved local command did not return the expected output: {outcome}")
        def work_controls(tree):
            return [node["ref_id"] for node in tree
                    if (node.get("name") or "").startswith(("Worked for ", "Work details"))
                    and "Click" in (node.get("available_actions") or ())]
        tree = wait_for(lambda tree: work_controls(tree) and has_text(tree, "Send"),
                        "the completed turn's work summary")
        if has_text(tree, "Command · Completed"):
            raise RuntimeError("Completed commands should be folded into the work summary")
        desktop("click", work_controls(tree)[-1])
        wait_for(lambda tree: any("fixture command output" in (node.get("name") or "")
                                  for node in tree), "the command output preview")

        wait_for(lambda tree: has_text(tree, "Sandbox permissions"), "the idle permissions control")
        click("Sandbox permissions")
        click("Workspace write · Ask")
        send("OpenCodex fixture file change")
        patch_tree = wait_for(lambda tree: not received.empty() or has_text(tree, "Allow once"),
                              "the patch output or its approval")
        if received.empty():
            desktop("click", control(patch_tree, "Allow once", "Click"))
        request = json.loads(received.get(timeout=15))
        patch_result = next((item for item in reversed(request["input"])
                             if item.get("type") in ("custom_tool_call_output", "function_call_output")
                             and item.get("call_id") == "call_patch"), None)
        if not patch_result:
            raise RuntimeError("The local patch did not produce a tool result")
        changed_file = home / "review-fixture.txt"
        if not changed_file.exists() or changed_file.read_text(encoding="utf-8").strip() != "local patch fixture":
            raise RuntimeError(f"The patch did not create the expected disposable fixture file: {patch_result['output']}")
        wait_for(lambda tree: has_text(tree, "File changes · Completed"), "the completed file change")
        click("File changes · Completed")
        wait_for(lambda tree: any("review-fixture.txt" in (node.get("name") or "")
                                  and "local patch fixture" in (node.get("name") or "")
                                  for node in tree), "the file diff")

        wait_for(lambda tree: has_text(tree, "Review changes"), "the idle review control")
        click("Review changes")
        click("Custom instructions")
        review_prompt = "Review the local fixture only"
        desktop("set-value", control(snapshot(), "Review target", "SetValue"), review_prompt)
        click("Start review")
        request = received.get(timeout=15)
        if review_prompt.encode() not in request:
            raise RuntimeError("The inline review did not reach the loopback provider")
        wait_for(lambda tree: has_text(tree, "Review · Completed"), "the completed inline review card")
        check_tray_quit(launch["pid"])
        tray_quit_verified = True
        print("Windows verified close-to-tray and graceful exit of OpenCodex and App Server.")
        print(json.dumps({"local_fixture_timings": timings}))
        print("Agent Desktop passed: existing chat workflows, sandbox selection, approval and decline, command output, file diffs, inline review, rate limits, and chat usage.")
    finally:
        release.set()
        # Close hides the live window. End only the exact disposable instance we launched.
        desktop_window = launch["window"]
        if not tray_quit_verified and desktop_window["app_name"].casefold() == Path(binary).name.casefold():
            subprocess.run(
                ["taskkill", "/PID", str(launch["pid"]), "/F"],
                capture_output=True, timeout=10,
            )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--composer-test-executable", type=Path,
                        help="The Rust test executable from cargo test --no-run, for the isolated mixed prompt test")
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
            if "fixture diagram" in prompt:
                reply = f"```mermaid\n{DIAGRAM}\n```"
            else:
                reply = PARTIAL if hold else COMPLETE
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("x-codex-primary-used-percent", "11")
            self.send_header("x-codex-primary-window-minutes", "300")
            self.send_header("x-codex-primary-reset-at", str(int(time.time()) + 600))
            self.end_headers()
            response_id = uuid4().hex
            item = {"type": "message", "role": "assistant", "id": response_id,
                    "content": [{"type": "output_text", "text": ""}]}
            self.event("response.created", response={"id": response_id})
            command_case = next((mode for mode in ("allow", "decline") if f"fixture command {mode}" in prompt), None)
            if command_case:
                call = f"call_{command_case}"
                if not any(item.get("type") == "function_call_output" and item.get("call_id") == call
                           for item in messages):
                    self.event("response.output_item.done", item={
                        "type": "function_call", "id": f"fc_{command_case}", "call_id": call,
                        "name": "exec_command",
                        "arguments": json.dumps({
                            "cmd": "Write-Output 'fixture command output'",
                            "sandbox_permissions": "require_escalated",
                            "justification": "Run a harmless command in the disposable local fixture?",
                        }),
                    })
                    self.complete(response_id)
                    return
            if "fixture file change" in prompt:
                if not any(item.get("type") in ("custom_tool_call_output", "function_call_output")
                           and item.get("call_id") == "call_patch"
                           for item in messages):
                    patch = "*** Begin Patch\n*** Add File: review-fixture.txt\n+local patch fixture\n*** End Patch"
                    tool = next((tool for tool in json.loads(body).get("tools", [])
                                 if tool.get("name") == "apply_patch"), None)
                    if tool and tool["type"] == "custom":
                        invocation = {"type":"custom_tool_call", "name":"apply_patch", "input":patch}
                    elif tool:
                        field = next(iter(tool.get("parameters", {}).get("properties", {"patch": {}})))
                        invocation = {"type":"function_call", "name":"apply_patch", "arguments":json.dumps({field:patch})}
                    else:
                        invocation = {"type":"function_call", "name":"exec_command",
                                      "arguments":json.dumps({"cmd": f"apply_patch <<'PATCH'\n{patch}\nPATCH"})}
                    self.event("response.output_item.done", item={
                        **invocation, "id": "patch_fixture", "call_id": "call_patch",
                    })
                    self.complete(response_id)
                    return
            self.event("response.output_item.added", item=item)
            self.event("response.output_text.delta", delta=reply)
            if hold:
                sent_delta.set()
                release.wait(timeout=20)
                return
            item["content"][0]["text"] = reply
            self.event("response.output_item.done", item=item)
            self.complete(response_id)

        def complete(self, response_id):
            self.event("response.completed", response={"id": response_id, "usage": {
                "input_tokens": 12, "output_tokens": 4, "total_tokens": 16,
                "input_tokens_details": {"cached_tokens": 2},
                "output_tokens_details": {"reasoning_tokens": 1},
            }})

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
                if args.composer_test_executable:
                    run_mixed_prompt_test(str(args.composer_test_executable.resolve(strict=True)),
                                          Path(temp) / "mixed", server.server_port, received)
                run_test(str(args.executable.resolve(strict=True)),
                         str(args.agent_desktop.resolve(strict=True)), Path(temp), server,
                         received, sent_delta, release)
            finally:
                server.shutdown()
                worker.join()


if __name__ == "__main__":
    main()
