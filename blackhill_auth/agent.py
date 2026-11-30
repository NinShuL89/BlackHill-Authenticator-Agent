from __future__ import annotations

import os
import pwd
import sys
from typing import Any

import gi

gi.require_version("Polkit", "1.0")
gi.require_version("PolkitAgent", "1.0")

from gi.repository import Gio, GLib, GObject, Polkit, PolkitAgent
from PyQt6.QtCore import QObject, pyqtSignal

from .dialog import AuthenticationDialog


class QtBridge(QObject):
    authentication_started = pyqtSignal(object)
    authentication_finished = pyqtSignal(bool)
    fatal_error = pyqtSignal(str)


class BlackHillPolkitAgent(PolkitAgent.Listener):
    """
    Polkit authentication listener.

    Polkit calls do_initiate_authentication() whenever an application
    requests privileged authorization.
    """

    __gtype_name__ = "BlackHillPolkitAgent"

    def __init__(self) -> None:
        super().__init__()

        self.bridge = QtBridge()

        self._registration_handle: Any | None = None
        self._dialog: AuthenticationDialog | None = None
        self._session: PolkitAgent.Session | None = None
        self._task: Gio.Task | None = None
        self._cancellable: Gio.Cancellable | None = None
        self._cancel_handler_id: int | None = None

        self._action_id = ""
        self._message = ""
        self._icon_name: str | None = None
        self._cookie = ""
        self._identity: Polkit.Identity | None = None

        self._request_completed = False
        self._authentication_succeeded = False

    def register(self) -> None:
        """
        Register this process as the graphical authentication agent
        for the current desktop/login session.
        """

        subject = Polkit.UnixSession.new_for_process_sync(
            os.getpid(),
            None,
        )

        if subject is None:
            raise RuntimeError(
                "Polkit could not determine the login session for BlackHill Auth."
            )

        self._registration_handle = PolkitAgent.Listener.register(
            self,
            PolkitAgent.RegisterFlags.NONE,
            subject,
            "/org/blackhill/PolicyKit1/AuthenticationAgent",
            None,
        )

        if self._registration_handle is None:
            raise RuntimeError("BlackHill Authenticator Agent could not register with Polkit.")

        print(
            "BlackHill Auth registered for session:",
            subject.get_session_id(),
            flush=True,
        )

    def unregister(self) -> None:
        self._cancel_current_authentication()

        if self._registration_handle is not None:
            PolkitAgent.Listener.unregister(self._registration_handle)
            self._registration_handle = None

    def do_initiate_authentication(
        self,
        action_id: str,
        message: str,
        icon_name: str | None,
        details: Polkit.Details,
        cookie: str,
        identities: list[Polkit.Identity],
        cancellable: Gio.Cancellable | None,
        callback: Any,
        user_data: Any,
    ) -> None:
        """
        Called by Polkit when authorization is requested.
        """

        task = Gio.Task.new(
            self,
            cancellable,
            callback,
            user_data,
        )

        if self._task is not None:
            task.return_new_error(
                Gio.io_error_quark(),
                Gio.IOErrorEnum.BUSY,
                "BlackHill Authenticator Agent is already processing another request.",
            )
            return

        if not identities:
            task.return_new_error(
                Gio.io_error_quark(),
                Gio.IOErrorEnum.FAILED,
                "Polkit did not provide an identity for authentication.",
            )
            return

        self._task = task
        self._cancellable = cancellable
        self._request_completed = False
        self._authentication_succeeded = False

        self._action_id = action_id
        self._message = self._sanitize_message(message)
        self._icon_name = icon_name
        self._cookie = cookie
        self._identity = self._select_identity(identities)

        if self._cancellable is not None:
            self._cancel_handler_id = self._cancellable.connect(
                self._on_request_cancelled
            )

        try:
            self._create_dialog()
            self._start_polkit_session()
        except Exception as error:
            self._complete_with_error(str(error))

    def do_initiate_authentication_finish(
        self,
        result: Gio.AsyncResult,
    ) -> bool:
        """
        Called after the Gio.Task created above completes.
        """

        if not isinstance(result, Gio.Task):
            raise GLib.Error(
                message="Invalid asynchronous authentication result."
            )

        return result.propagate_boolean()

    def _select_identity(
        self,
        identities: list[Polkit.Identity],
    ) -> Polkit.Identity:
        current_uid = os.getuid()

        for identity in identities:
            if isinstance(identity, Polkit.UnixUser):
                if identity.get_uid() == current_uid:
                    return identity

        return identities[0]

    def _identity_username(self, identity: Polkit.Identity) -> str:
        if isinstance(identity, Polkit.UnixUser):
            uid = identity.get_uid()

            try:
                return pwd.getpwuid(uid).pw_name
            except KeyError:
                return f"UID {uid}"

        return identity.to_string()

    def _create_dialog(self) -> None:
        if self._identity is None:
            raise RuntimeError("No Polkit identity was selected.")

        username = self._identity_username(self._identity)

        self._dialog = AuthenticationDialog(
            action_id=self._action_id,
            message=self._message,
            username=username,
            icon_name=self._icon_name,
        )

        self._dialog.authenticate_requested.connect(
            self._respond_to_session
        )
        self._dialog.cancel_requested.connect(
            self._cancel_current_authentication
        )

        self._dialog.show()
        self._dialog.raise_()
        self._dialog.activateWindow()

    def _start_polkit_session(self) -> None:
        if self._identity is None:
            raise RuntimeError("Cannot start authentication without an identity.")

        self._disconnect_session()

        self._session = PolkitAgent.Session.new(
            self._identity,
            self._cookie,
        )

        self._session.connect("request", self._on_session_request)
        self._session.connect("show-info", self._on_session_show_info)
        self._session.connect("show-error", self._on_session_show_error)
        self._session.connect("completed", self._on_session_completed)

        self._session.initiate()

    def _on_session_request(
        self,
        session: PolkitAgent.Session,
        request: str,
        echo_on: bool,
    ) -> None:
        if self._dialog is not None:
            self._dialog.set_prompt(
                self._sanitize_message(request),
                echo_on,
            )

    def _on_session_show_info(
        self,
        session: PolkitAgent.Session,
        message: str,
    ) -> None:
        if self._dialog is not None:
            self._dialog.show_information(
                self._sanitize_message(message)
            )

    def _on_session_show_error(
        self,
        session: PolkitAgent.Session,
        message: str,
    ) -> None:
        if self._dialog is not None:
            self._dialog.show_error(
                self._sanitize_message(message)
            )

    def _on_session_completed(
        self,
        session: PolkitAgent.Session,
        gained_authorization: bool,
    ) -> None:
        if self._request_completed:
            return

        self._authentication_succeeded = gained_authorization

        if gained_authorization:
            if self._dialog is not None:
                self._dialog.finish()

            self.bridge.authentication_finished.emit(True)
            self._complete_success()
            return

        if self._dialog is not None:
            self._dialog.authentication_failed()

        self.bridge.authentication_finished.emit(False)

        # Restart the PAM/Polkit session so the user can try again.
        try:
            self._start_polkit_session()
        except Exception as error:
            self._complete_with_error(str(error))

    def _respond_to_session(self, response: str) -> None:
        if self._session is None:
            if self._dialog is not None:
                self._dialog.show_error(
                    "The Polkit authentication session is not available."
                )
            return

        self._session.response(response)

    def _on_request_cancelled(
        self,
        cancellable: Gio.Cancellable,
    ) -> None:
        self._cancel_current_authentication()

    def _cancel_current_authentication(self) -> None:
        if self._request_completed:
            return

        self._request_completed = True

        if self._session is not None:
            try:
                self._session.cancel()
            except GLib.Error:
                pass

        if self._dialog is not None:
            self._dialog.cancel_dialog()

        task = self._task
        self._cleanup()

        if task is not None:
            task.return_new_error(
                Gio.io_error_quark(),
                Gio.IOErrorEnum.CANCELLED,
                "Authentication was cancelled.",
            )

    def _complete_success(self) -> None:
        if self._request_completed:
            return

        self._request_completed = True

        task = self._task
        self._cleanup()

        if task is not None:
            task.return_boolean(True)

    def _complete_with_error(self, message: str) -> None:
        if self._request_completed:
            return

        self._request_completed = True

        if self._dialog is not None:
            self._dialog.cancel_dialog()

        task = self._task
        self._cleanup()

        if task is not None:
            task.return_new_error(
                Gio.io_error_quark(),
                Gio.IOErrorEnum.FAILED,
                message,
            )

        self.bridge.fatal_error.emit(message)

    def _disconnect_session(self) -> None:
        if self._session is None:
            return

        try:
            self._session.disconnect_by_func(self._on_session_request)
        except TypeError:
            pass

        try:
            self._session.disconnect_by_func(self._on_session_show_info)
        except TypeError:
            pass

        try:
            self._session.disconnect_by_func(self._on_session_show_error)
        except TypeError:
            pass

        try:
            self._session.disconnect_by_func(self._on_session_completed)
        except TypeError:
            pass

        self._session = None

    def _cleanup(self) -> None:
        self._disconnect_session()

        if (
            self._cancellable is not None
            and self._cancel_handler_id is not None
        ):
            try:
                self._cancellable.disconnect(self._cancel_handler_id)
            except (TypeError, ValueError):
                pass

        self._dialog = None
        self._task = None
        self._cancellable = None
        self._cancel_handler_id = None
        self._identity = None

        self._action_id = ""
        self._message = ""
        self._icon_name = None
        self._cookie = ""

    @staticmethod
    def _sanitize_message(message: str | None) -> str:
        """
        Polkit messages may contain markup such as <br>.
        BlackHill Auth displays plain text, not HTML.
        """

        if not message:
            return ""

        replacements = {
            "<br>": "\n",
            "<br/>": "\n",
            "<br />": "\n",
            "&lt;": "<",
            "&gt;": ">",
            "&amp;": "&",
            "&quot;": '"',
            "&#39;": "'",
        }

        sanitized = message

        for source, replacement in replacements.items():
            sanitized = sanitized.replace(source, replacement)

        return sanitized.strip()
