"""Model serving labels never derive from the sandbox provider."""
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
from agent import atomic_json
from harnesses.opencode import OpenCodeHarness


class ModelLabelsTests(unittest.TestCase):
    def test_inference_provider_labels(self):
        for provider, label in [("gcp", "Vertex"), ("fireworks", "Fireworks"), ("baseten", "Baseten")]:
            with self.subTest(provider=provider), tempfile.TemporaryDirectory() as directory:
                harness = OpenCodeHarness(pathlib.Path(directory), {
                    "origin": "https://example.test", "token": "scoped",
                    "model": {"id": "registration-uuid", "name": "Model"},
                    "workspace_info": {"id": "workspace-id", "provider": "e2b", "inference_provider": provider},
                }, "session-id", atomic_json)
                config = json.loads((harness.config_home / "opencode/opencode.json").read_text())
                self.assertEqual(config["providers"]["magicmtn"]["models"]["registration-uuid"]["name"], f"Model ({label})")
                self.assertEqual(config["model"], "magicmtn/registration-uuid")
                self.assertNotIn("e2b", json.dumps(config))


if __name__ == "__main__":
    unittest.main()
