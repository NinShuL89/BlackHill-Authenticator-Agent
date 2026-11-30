from __future__ import annotations

import signal
import sys
from pathlib import Path

import gi

gi.require_version("GLib", "2.0")

from gi.repository import GLib

from PyQt6.QtCore import QTimer
from PyQt6.QtWidgets import QApplication, QMessageBox

from .agent import BlackHillPolkitAgent


APPLICATION_NAME = "BlackHill Authenticator Agent"


def package_dir() -> Path:
    """
    Directory containing the blackhill_auth Python package.
    """

    return Path(__file__).resolve().parent


def assets_dir() -> Path:
    """
    BlackHill Authenticator Agent assets directory.
    """

    return package_dir() / "assets"


def find_stylesheet() -> Path | None:
    """
    Find BlackHill Authenticator Agent's Qt stylesheet.
    """

    possible_paths = [
        assets_dir() / "style.qss",
        Path("/usr/share/blackhill-authenticator-agent/style.qss"),
        Path.home()
        / ".local/share/blackhill-authenticator-agent/style.qss",
    ]

    for path in possible_paths:
        if path.is_file():
            return path

    return None


def load_stylesheet(
    application: QApplication,
) -> None:
    stylesheet_path = find_stylesheet()

    if stylesheet_path is None:
        print(
            "[BlackHill Authenticator Agent] Warning: "
            "style.qss was not found.",
            file=sys.stderr,
            flush=True,
        )
        return

    try:
        stylesheet = stylesheet_path.read_text(
            encoding="utf-8"
        )

    except OSError as error:
        print(
            "[BlackHill Authenticator Agent] Could not read "
            f"{stylesheet_path}: {error}",
            file=sys.stderr,
            flush=True,
        )
        return

    application.setStyleSheet(stylesheet)

    print(
        "[BlackHill Authenticator Agent] Loaded stylesheet:"
        f" {stylesheet_path}",
        flush=True,
    )


def process_glib_events() -> None:
    """
    Allow GLib/D-Bus/Polkit callbacks to run while Qt owns
    the application's primary event loop.
    """

    context = GLib.MainContext.default()

    while context.pending():
        context.iteration(False)


def show_fatal_error(
    message: str,
) -> None:
    """
    Display a fatal BlackHill Authenticator Agent error.
    """

    QMessageBox.critical(
        None,
        APPLICATION_NAME,
        message,
    )


def main() -> int:
    application = QApplication(sys.argv)

    application.setApplicationName(
        APPLICATION_NAME
    )

    application.setOrganizationName(
        "BlackHill"
    )

    # The authentication agent must remain alive even when
    # there is currently no authentication dialog.
    application.setQuitOnLastWindowClosed(
        False
    )

    load_stylesheet(application)

    # --------------------------------------------------------
    # GLib integration
    # --------------------------------------------------------

    glib_timer = QTimer()

    glib_timer.setInterval(10)

    glib_timer.timeout.connect(
        process_glib_events
    )

    glib_timer.start()

    # --------------------------------------------------------
    # Polkit agent
    # --------------------------------------------------------

    agent = BlackHillPolkitAgent()

    agent.signals.fatal_error.connect(
        show_fatal_error
    )

    agent.signals.authentication_finished.connect(
        lambda success: print(
            "[BlackHill Authenticator Agent] Authentication finished:"
            f" {success}",
            flush=True,
        )
    )

    try:
        agent.register_agent()

    except Exception as error:
        show_fatal_error(
            "BlackHill Authenticator Agent could not register "
            "with Polkit.\n\n"
            f"{error}"
        )

        return 1

    print(
        "[BlackHill Authenticator Agent] Ready",
        flush=True,
    )

    # --------------------------------------------------------
    # Shutdown
    # --------------------------------------------------------

    shutting_down = False

    def shutdown(
        *_arguments: object,
    ) -> None:
        nonlocal shutting_down

        if shutting_down:
            return

        shutting_down = True

        print(
            "[BlackHill Authenticator Agent] Shutting down",
            flush=True,
        )

        try:
            agent.unregister_agent()

        except Exception as error:
            print(
                "[BlackHill Authenticator Agent] Error while "
                f"unregistering: {error}",
                file=sys.stderr,
                flush=True,
            )

        application.quit()

    signal.signal(
        signal.SIGINT,
        shutdown,
    )

    signal.signal(
        signal.SIGTERM,
        shutdown,
    )

    # --------------------------------------------------------
    # Qt
    # --------------------------------------------------------

    exit_code = application.exec()

    if not shutting_down:
        try:
            agent.unregister_agent()

        except Exception as error:
            print(
                "[BlackHill Authenticator Agent] Error while "
                f"unregistering: {error}",
                file=sys.stderr,
                flush=True,
            )

    return exit_code


if __name__ == "__main__":
    raise SystemExit(main()) 
