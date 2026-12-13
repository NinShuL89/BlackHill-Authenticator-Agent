import ctypes
import ctypes.util
import json
import os
from pathlib import Path
import re
import subprocess
import time
import unittest
from unittest.mock import patch

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk

from blackhill_auth.gtk_prompt import create_dialog, interface_text


class GtkPromptTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not Gtk.init_check():
            raise RuntimeError("GTK display required")

    def prompt(self, echo_on=False):
        return {
            "action": "test.action",
            "message": "Test authentication",
            "user": "test-user",
            "notice": "",
            "prompt": "Password:",
            "echo_on": echo_on,
        }

    def test_submit_clears_entry_and_returns_answer_once(self):
        answers = []
        dialog, entry = create_dialog(self.prompt(), answers.append)
        self.assertFalse(entry.get_visibility())
        entry.set_text("test response")
        dialog.response(Gtk.ResponseType.OK)
        self.assertEqual(answers, ["test response"])
        self.assertEqual(entry.get_text(), "")

    def test_cancel_does_not_return_entered_text(self):
        answers = []
        dialog, entry = create_dialog(self.prompt(True), answers.append)
        self.assertTrue(entry.get_visibility())
        entry.set_text("discarded")
        dialog.response(Gtk.ResponseType.CANCEL)
        self.assertEqual(answers, [None])
        self.assertEqual(entry.get_text(), "")

    def test_close_cancels(self):
        answers = []
        dialog, entry = create_dialog(self.prompt(), answers.append)
        entry.set_text("discarded")
        dialog.present()
        dialog.close()
        self.assertEqual(answers, [None])
        self.assertEqual(entry.get_text(), "")

    def test_entry_has_accessible_prompt_label(self):
        dialog, entry = create_dialog(self.prompt(), lambda _answer: None)
        try:
            self.assertTrue(Gtk.test_accessible_has_property(entry, Gtk.AccessibleProperty.LABEL))
        finally:
            dialog.destroy()

    def test_language_selection_and_fallback(self):
        self.assertEqual(interface_text(["es_MX.UTF-8", "C"])["cancel"], "_Cancelar")
        self.assertEqual(interface_text(["fr_FR", "en_US", "es"])["cancel"], "_Cancel")
        self.assertEqual(interface_text(["fr_FR", "C"])["cancel"], "_Cancel")
        self.assertEqual(interface_text(["C", "es"])["cancel"], "_Cancel")

    def test_spanish_dialog_preserves_polkit_messages(self):
        prompt = self.prompt()
        prompt["message"] = "Message from Polkit"
        prompt["notice"] = "Notice from Polkit"
        prompt["prompt"] = "Polkit prompt:"
        with patch("blackhill_auth.gtk_prompt.GLib.get_language_names", return_value=["es_ES", "C"]):
            dialog, entry = create_dialog(prompt, lambda _answer: None)
        try:
            self.assertEqual(dialog.get_title(), "Autenticación de BlackHill")
            self.assertEqual(
                dialog.get_widget_for_response(Gtk.ResponseType.CANCEL).get_label(), "_Cancelar"
            )
            self.assertEqual(
                dialog.get_widget_for_response(Gtk.ResponseType.OK).get_label(), "_Autenticar"
            )
            children = []
            child = dialog.get_content_area().get_first_child()
            while child is not None:
                if isinstance(child, Gtk.Label):
                    children.append(child.get_label())
                child = child.get_next_sibling()
            self.assertIn("Autenticación requerida", children)
            self.assertIn("Acción: test.action", children)
            self.assertIn("Usuario: test-user", children)
            for key in ("message", "notice", "prompt"):
                self.assertIn(prompt[key], children)
            self.assertFalse(entry.get_visibility())
        finally:
            dialog.destroy()

    def test_subprocess_protocol_on_cancel(self):
        self.check_subprocess_keys([0xFF1B])

    def test_tab_to_cancel_button_and_activate_with_space(self):
        self.check_subprocess_keys([0xFF09, 0x20])

    def test_spanish_subprocess_submit_with_enter(self):
        self.check_subprocess_keys([0xFF0D], language="es", answer="")

    def check_subprocess_keys(self, keys, language="en", answer=None):
        x11 = ctypes.CDLL(ctypes.util.find_library("X11"))
        xtst = ctypes.CDLL(ctypes.util.find_library("Xtst"))
        x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
        x11.XOpenDisplay.restype = ctypes.c_void_p
        x11.XSetInputFocus.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_ulong]
        x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
        x11.XKeysymToKeycode.restype = ctypes.c_ubyte
        x11.XFlush.argtypes = [ctypes.c_void_p]
        x11.XCloseDisplay.argtypes = [ctypes.c_void_p]
        xtst.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
        display = x11.XOpenDisplay(os.environ["DISPLAY"].encode())
        self.assertTrue(display)
        script = Path(os.environ.get(
            "BLACKHILL_GTK_PROMPT",
            Path(__file__).resolve().parents[1] / "blackhill_auth" / "gtk_prompt.py",
        ))
        child = subprocess.Popen(
            ["/usr/bin/python3", "-I", str(script)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            text=True,
            env={**os.environ, "LANGUAGE": language},
        )
        try:
            child.stdin.write(json.dumps(self.prompt()))
            child.stdin.close()
            deadline = time.monotonic() + 10
            window = None
            while time.monotonic() < deadline and child.poll() is None:
                listing = subprocess.run(
                    ["xwininfo", "-root", "-tree"], check=True, capture_output=True, text=True
                ).stdout
                title = (
                    "Autenticación de BlackHill" if language == "es" else "BlackHill Authentication"
                )
                match = re.search(r'(0x[0-9a-f]+) "' + re.escape(title) + r'"', listing)
                if match:
                    info = subprocess.run(
                        ["xwininfo", "-id", match.group(1)],
                        check=True, capture_output=True, text=True,
                    ).stdout
                    if "Map State: IsViewable" in info:
                        window = int(match.group(1), 16)
                        break
                time.sleep(0.05)
            self.assertIsNotNone(window, "GTK subprocess did not show a window")
            x11.XSetInputFocus(display, window, 1, 0)
            for keysym in keys:
                key = x11.XKeysymToKeycode(display, keysym)
                xtst.XTestFakeKeyEvent(display, key, 1, 0)
                xtst.XTestFakeKeyEvent(display, key, 0, 0)
            x11.XFlush(display)
            child.wait(timeout=10)
            error_output = child.stderr.read()
            self.assertEqual(child.returncode, 0, error_output)
            self.assertNotIn("Failed to parse", error_output)
            self.assertEqual(json.loads(child.stdout.read()), answer)
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
            child.stdout.close()
            child.stderr.close()
            x11.XCloseDisplay(display)


if __name__ == "__main__":
    unittest.main()
