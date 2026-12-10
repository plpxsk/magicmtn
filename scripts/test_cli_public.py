"""Public smoke checks must never send installation analytics."""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import unittest
from unittest import mock


spec = importlib.util.spec_from_file_location("public_cli", Path(__file__).with_name("check-cli-public.py"))
public = importlib.util.module_from_spec(spec)
spec.loader.exec_module(public)


class PublicInstallTest(unittest.TestCase):
    def test_sanitized_install_and_update_environment_disables_analytics(self):
        binary = b"fixture executable"
        digest = hashlib.sha256(binary).hexdigest()
        latest = {"release": "1.5.0", "platforms": {"darwin-arm64": digest}}
        old = {"platforms": {"darwin-arm64": digest}}
        responses = {
            public.DOWNLOADS + "/latest.json": json.dumps(latest).encode(),
            "https://magicmtn.ai/install.sh": b"fixture installer",
            public.DOWNLOADS + "/releases/1.4.0/release.json": json.dumps(old).encode(),
            public.DOWNLOADS + "/releases/1.4.0/magic-darwin-arm64": binary,
        }
        versions = iter(["1.5.0", "1.4.0", "1.5.0"])
        installer_calls = []

        def run(executable, *arguments, environment):
            self.assertEqual(environment["MAGIC_NO_INSTALL_ANALYTICS"], "1")
            if executable == "sh":
                installer_calls.append(arguments)
                install = Path(environment["MAGIC_INSTALL_DIR"])
                install.mkdir()
                (install / "magic").write_bytes(binary)
            if arguments == ("--version",):
                return "magic " + next(versions)
            return ""

        with mock.patch.dict(os.environ, {"MAGIC_NO_INSTALL_ANALYTICS": "0"}), \
                mock.patch("sys.argv", ["check-cli-public.py", "--upgrade-from", "1.4.0"]), \
                mock.patch.object(public.platform, "system", return_value="Darwin"), \
                mock.patch.object(public.platform, "machine", return_value="arm64"), \
                mock.patch.object(public, "download", side_effect=responses.__getitem__), \
                mock.patch.object(public, "run", side_effect=run), \
                mock.patch("builtins.print"):
            public.main()
        self.assertEqual(len(installer_calls), 1)
        self.assertEqual(installer_calls[0][1], "--no-modify-shell")


if __name__ == "__main__":
    unittest.main()
