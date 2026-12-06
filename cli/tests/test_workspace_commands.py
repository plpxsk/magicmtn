"""Check workspace command payloads and persisted defaults against a loopback API."""
import hashlib
import http.server
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import unittest
import uuid


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def do_GET(self):
        self.reply(None)

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"null")
        self.reply(body)

    def reply(self, body):
        if self.headers.get("Authorization") != "Bearer fixture-session":
            self.send_error(401)
            return
        self.server.calls.append((self.command, self.path, body))
        if self.path.endswith("/catalog"):
            result = self.server.catalog
        elif self.path == "/v1/gateway-inference-connections":
            result = {"connections": self.server.connections}
        else:
            result = {"ok": True, "body": body}
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(result).encode())


@unittest.skipUnless(os.environ.get("MAGICMTN_TEST_MAGIC"), "set MAGICMTN_TEST_MAGIC to a development-server build")
class WorkspaceCommandsTest(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.TemporaryDirectory()
        self.addCleanup(self.root.cleanup)
        self.home = Path(self.root.name)
        self.model, self.other, self.connection, self.workspace = [str(uuid.uuid4()) for _ in range(4)]
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.origin = f"http://127.0.0.1:{self.server.server_port}/"
        self.server.calls = []
        self.server.catalog = {"models": [{"id": self.model}, {"id": self.other}],
                               "defaults": {"model_id": self.model, "connection_id": None},
                               "scope": {"user_id": str(uuid.uuid4()), "organization_id": str(uuid.uuid4())}}
        self.server.connections = [{"id": self.connection, "revoked": False}]
        directory = self.home / ".config/magicmtn/cli"
        directory.mkdir(parents=True)
        (directory / (hashlib.sha256(self.origin.encode()).hexdigest() + ".json")).write_text(
            json.dumps({"server": self.origin, "token": "fixture-session"}))
        self.env = {**os.environ, "HOME": str(self.home), "XDG_CONFIG_HOME": str(self.home / ".config"),
                    "MAGIC_NO_INSTALL_ANALYTICS": "1"}
        self.binary = str(Path(os.environ["MAGICMTN_TEST_MAGIC"]).resolve())

    def call(self, *args, input=None, success=True):
        result = subprocess.run([self.binary, "--server-url", self.origin, *args], env=self.env,
                                input=input, capture_output=True, text=True, timeout=15)
        self.assertEqual(result.returncode == 0, success, result.stderr)
        return json.loads(result.stdout) if success else result.stderr

    def test_workspace_actions_and_inference_payloads(self):
        for client in ("pi", "opencode"):
            path = f"/v1/{client}/workspaces"
            self.call(client, "list")
            self.assertEqual(self.server.calls[-1], ("GET", path, None))
            self.call(client, "status", self.workspace)
            self.assertEqual(self.server.calls[-1], ("GET", f"{path}/{self.workspace}/session", None))
            for action in ("stop", "restart", "terminate"):
                self.call(client, action, self.workspace)
                self.assertEqual(self.server.calls[-1], ("POST", f"{path}/{self.workspace}/{action}", {}))
            self.call(client, "inference", "--model", self.model)
            self.assertEqual(self.server.calls[-1], ("POST", f"/v1/{client}/inference", {"model_id": self.model}))
            self.call(client, "connections")
            self.assertEqual(self.server.calls[-1][1], "/v1/gateway-inference-connections")
            self.call(client, "disconnect", self.connection)
            self.assertEqual(self.server.calls[-1], ("POST", f"/v1/gateway-inference-connections/{self.connection}/revoke", {}))

    def test_creation_preserves_explicit_identity_and_selection(self):
        for client, flag in (("pi", "--pi-connection"), ("opencode", "--connection")):
            for selection in (("--model", self.model), (flag, self.connection)):
                key = str(uuid.uuid4())
                response = self.call(client, "create", *selection, "--idempotency-key", key)
                body = response["body"]
                self.assertEqual(body["idempotency_key"], key)
                self.assertEqual(body["model_id"], self.model if selection[0] == "--model" else None)
                field = "pi_connection_id" if client == "pi" else "connection_id"
                self.assertEqual(body[field], self.connection if selection[0] == flag else None)
        self.call("pi", "create", "--model", self.model, "--canonical-revision", "42",
                  "--sandbox-connection-id", self.connection)
        self.assertEqual(self.server.calls[-1][2]["canonical_revision"], 42)
        self.assertEqual(self.server.calls[-1][2]["sandbox_connection_id"], self.connection)

    def test_opencode_defaults_select_models_connections_and_account_scope(self):
        self.call("opencode", "defaults", "--model", self.other)
        self.assertEqual(self.call("opencode", "catalog")["defaults"]["model_id"], self.other)
        self.assertEqual(self.call("opencode", "create")["body"]["model_id"], self.other)
        self.call("opencode", "defaults", "--model", str(uuid.uuid4()), success=False)
        self.server.catalog["models"] = [{"id": self.model}]
        self.assertEqual(self.call("opencode", "catalog")["defaults"]["model_id"], self.model)
        self.call("opencode", "defaults", "--connection", self.connection)
        self.assertEqual(self.call("opencode", "create")["body"]["connection_id"], self.connection)
        self.server.connections[0]["revoked"] = True
        self.call("opencode", "defaults", "--connection", self.connection, success=False)
        self.server.catalog["scope"]["user_id"] = str(uuid.uuid4())
        self.assertIsNone(self.call("opencode", "catalog")["defaults"]["connection_id"])

    def test_connect_input_validation_and_extension_installation(self):
        self.call("opencode", "connect", input=json.dumps({"model": "fixture", "api_key": "fixture-key"}))
        self.assertEqual(self.server.calls[-1], ("POST", "/v1/gateway-inference-connections", {"model": "fixture", "api_key": "fixture-key"}))
        for value in ("not json", "x" * 32769):
            before = len(self.server.calls)
            self.call("opencode", "connect", input=value, success=False)
            self.assertEqual(len(self.server.calls), before)
        result = subprocess.run([self.binary, "--server-url", self.origin, "agents", "install", "opencode"],
                                env=self.env, capture_output=True, text=True, timeout=15)
        self.assertEqual(result.returncode, 0, result.stderr)
        directory = self.home / ".config/opencode/plugins/magicmtn"
        for name in ("index.js", "tui.js", "magic.js", "config.js", "package.json"):
            self.assertTrue((directory / name).is_file(), name)
        self.assertIn(self.binary, (directory / "config.js").read_text())

    def test_canonical_pi_installation_and_legacy_alias(self):
        self.env["PI_CODING_AGENT_DIR"] = str(self.home / "pi")
        for args in (("agents", "install", "pi"), ("pi", "install")):
            result = subprocess.run([self.binary, "--server-url", self.origin, *args],
                                    env=self.env, capture_output=True, text=True, timeout=15)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(self.server.calls[-1], ("POST", "/v1/agents/install", {"canonical": "pi"}))
        directory = self.home / "pi/extensions/magicmtn"
        for name in ("index.js", "workspace.js", "picker.js", "inference.js", "local.js", "package.json"):
            self.assertTrue((directory / name).is_file(), name)
        self.assertIn(self.binary, (directory / "index.js").read_text())
