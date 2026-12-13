import os
from pathlib import Path
import stat
import subprocess
import tempfile
import unittest


PROJECT = Path(__file__).resolve().parents[1]
INSTALLER = PROJECT / "blackhill_auth/install.sh"


class InstallationTest(unittest.TestCase):
    def test_staged_installation_has_expected_files_and_permissions(self):
        files = {
            "usr/bin/blackhill-authenticator-agent":
                ("target/release/blackhill-authenticator-agent", 0o755),
            "usr/share/blackhill-authenticator-agent/gtk_prompt.py":
                ("blackhill_auth/gtk_prompt.py", 0o644),
            "usr/share/blackhill-authenticator-agent/assets/style.css":
                ("blackhill_auth/assets/style.css", 0o644),
            "usr/share/blackhill-authenticator-agent/assets/BlackHill.png":
                ("blackhill_auth/assets/BlackHill.png", 0o644),
            "usr/share/applications/blackhill-authenticator-agent.desktop":
                ("blackhill_auth/blackhill-auth.desktop", 0o644),
            "usr/lib/systemd/user/blackhill-authenticator-agent.service":
                ("blackhill_auth/systemd/blackhill-auth.service", 0o644),
        }
        with tempfile.TemporaryDirectory(prefix="blackhill-install-") as directory:
            root = Path(directory)
            result = subprocess.run(
                [str(INSTALLER)],
                env={**os.environ, "DESTDIR": directory},
                capture_output=True,
                text=True,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            for destination, (source, mode) in files.items():
                with self.subTest(destination=destination):
                    installed = root / destination
                    self.assertTrue(installed.is_file())
                    self.assertEqual(stat.S_IMODE(installed.stat().st_mode), mode)
                    self.assertEqual(installed.read_bytes(), (PROJECT / source).read_bytes())
            self.assertFalse((root / "etc/systemd/user").exists())

    def test_rejects_relative_destination(self):
        with tempfile.TemporaryDirectory(prefix="blackhill-install-") as directory:
            result = subprocess.run(
                [str(INSTALLER)],
                cwd=directory,
                env={**os.environ, "DESTDIR": "relative"},
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("DESTDIR must be an absolute path", result.stderr)
            self.assertFalse((Path(directory) / "relative").exists())


if __name__ == "__main__":
    unittest.main()
