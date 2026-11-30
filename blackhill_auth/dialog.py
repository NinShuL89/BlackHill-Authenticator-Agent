from pathlib import Path

from PyQt6.QtCore import Qt, pyqtSignal
from PyQt6.QtGui import QCloseEvent, QIcon, QKeyEvent, QPixmap
from PyQt6.QtWidgets import (
    QDialog,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QPushButton,
    QSizePolicy,
    QVBoxLayout,
    QWidget,
)


ASSETS_DIR = Path(__file__).resolve().parent / "assets"
BLACKHILL_LOGO = ASSETS_DIR / "blackhill.png"


class AuthenticationDialog(QDialog):
    authenticate_requested = pyqtSignal(str)
    cancel_requested = pyqtSignal()

    def __init__(
        self,
        action_id: str,
        message: str,
        username: str,
        icon_name: str | None = None,
        parent: QWidget | None = None,
    ):
        super().__init__(parent)

        self._allow_close = False
        self._password_visible = False

        self.setObjectName("authenticationDialog")
        self.setWindowTitle("BlackHill Authenticator Agent")

        self.setModal(True)
        self.setMinimumWidth(560)
        self.setMaximumWidth(620)

        self.setWindowFlags(
            Qt.WindowType.Dialog
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.WindowTitleHint
            | Qt.WindowType.WindowCloseButtonHint
        )

        if BLACKHILL_LOGO.exists():
            self.setWindowIcon(QIcon(str(BLACKHILL_LOGO)))

        self._build_ui(
            action_id=action_id,
            message=message,
            username=username,
        )

    def _build_ui(
        self,
        action_id: str,
        message: str,
        username: str,
    ):
        layout = QVBoxLayout(self)

        layout.setContentsMargins(
            26,
            28,
            26,
            24,
        )

        layout.setSpacing(12)

        # -------------------------------------------------
        # BlackHill logo
        # -------------------------------------------------

        self.logo = QLabel()
        self.logo.setObjectName("blackhillLogo")

        self.logo.setAlignment(
            Qt.AlignmentFlag.AlignCenter
        )

        self.logo.setFixedHeight(100)

        if BLACKHILL_LOGO.exists():

            pixmap = QPixmap(str(BLACKHILL_LOGO))

            if not pixmap.isNull():

                self.logo.setPixmap(
                    pixmap.scaled(
                        90,
                        90,
                        Qt.AspectRatioMode.KeepAspectRatio,
                        Qt.TransformationMode.SmoothTransformation,
                    )
                )

        else:
            # Temporary fallback until blackhill.png exists
            self.logo.setText("◆")
            self.logo.setStyleSheet(
                "font-size: 52px; color: #4fa9ef;"
            )

        layout.addWidget(self.logo)

        # -------------------------------------------------
        # Title
        # -------------------------------------------------

        self.title_label = QLabel(
            "Authentication Required"
        )

        self.title_label.setObjectName(
            "titleLabel"
        )

        layout.addWidget(self.title_label)

        # -------------------------------------------------
        # Polkit description
        # -------------------------------------------------

        clean_message = self._clean_message(message)

        self.subtitle_label = QLabel(
            clean_message
            or
            "Authentication is required to perform this action."
        )

        self.subtitle_label.setObjectName(
            "subtitleLabel"
        )

        self.subtitle_label.setWordWrap(True)

        self.subtitle_label.setTextFormat(
            Qt.TextFormat.PlainText
        )

        layout.addWidget(self.subtitle_label)

        # Give some space before password
        layout.addSpacing(24)

        # -------------------------------------------------
        # User
        # -------------------------------------------------

        self.user_label = QLabel(
            f"Authenticate as {username}"
        )

        self.user_label.setObjectName(
            "usernameLabel"
        )

        layout.addWidget(self.user_label)

        layout.addSpacing(4)

        # -------------------------------------------------
        # Password
        # -------------------------------------------------

        self.password_input = QLineEdit()

        self.password_input.setObjectName(
            "passwordInput"
        )

        self.password_input.setEchoMode(
            QLineEdit.EchoMode.Password
        )

        self.password_input.setPlaceholderText(
            "Password"
        )

        self.password_input.setMinimumHeight(48)

        self.password_input.setClearButtonEnabled(
            False
        )

        # Eye icon
        reveal_icon = QIcon.fromTheme(
            "view-reveal-symbolic"
        )

        if reveal_icon.isNull():
            reveal_icon = QIcon.fromTheme(
                "view-visible"
            )

        self.reveal_action = (
            self.password_input.addAction(
                reveal_icon,
                QLineEdit.ActionPosition.TrailingPosition,
            )
        )

        self.reveal_action.setCheckable(True)

        self.reveal_action.toggled.connect(
            self._toggle_password_visibility
        )

        self.password_input.returnPressed.connect(
            self._authenticate
        )

        layout.addWidget(self.password_input)

        # -------------------------------------------------
        # Status / PAM feedback
        # -------------------------------------------------

        self.status_label = QLabel()

        self.status_label.setObjectName(
            "statusLabel"
        )

        self.status_label.setWordWrap(True)

        self.status_label.setMinimumHeight(24)

        self.status_label.setSizePolicy(
            QSizePolicy.Policy.Expanding,
            QSizePolicy.Policy.Preferred,
        )

        layout.addWidget(self.status_label)

        layout.addSpacing(16)

        # -------------------------------------------------
        # Buttons
        # -------------------------------------------------

        buttons = QHBoxLayout()

        buttons.setSpacing(12)

        self.cancel_button = QPushButton(
            "Cancel"
        )

        self.cancel_button.setObjectName(
            "cancelButton"
        )

        self.cancel_button.setMinimumHeight(46)

        self.cancel_button.clicked.connect(
            self._cancel
        )

        self.authenticate_button = QPushButton(
            "Authenticate"
        )

        self.authenticate_button.setObjectName(
            "authenticateButton"
        )

        self.authenticate_button.setMinimumHeight(46)

        self.authenticate_button.setDefault(True)

        self.authenticate_button.clicked.connect(
            self._authenticate
        )

        buttons.addWidget(
            self.cancel_button,
            1,
        )

        buttons.addWidget(
            self.authenticate_button,
            1,
        )

        layout.addLayout(buttons)

        # -------------------------------------------------
        # Debug information
        # -------------------------------------------------

        # Keep the Polkit action internally.
        # We don't show it in the normal UI.
        self.action_id = action_id

        self.password_input.setFocus()

    # =====================================================
    # Password visibility
    # =====================================================

    def _toggle_password_visibility(
        self,
        visible: bool,
    ):
        self._password_visible = visible

        if visible:
            self.password_input.setEchoMode(
                QLineEdit.EchoMode.Normal
            )

        else:
            self.password_input.setEchoMode(
                QLineEdit.EchoMode.Password
            )

    # =====================================================
    # Polkit / PAM request
    # =====================================================

    def set_prompt(
        self,
        prompt: str,
        echo_enabled: bool = False,
    ):
        prompt = self._clean_message(prompt)

        if prompt:
            self.password_input.setPlaceholderText(
                prompt
            )

        if echo_enabled:

            self.password_input.setEchoMode(
                QLineEdit.EchoMode.Normal
            )

        else:

            self.password_input.setEchoMode(
                QLineEdit.EchoMode.Password
            )

        self.password_input.clear()

        self.password_input.setEnabled(True)

        self.authenticate_button.setEnabled(True)

        self.cancel_button.setEnabled(True)

        self.status_label.clear()

        self.show()

        self.raise_()

        self.activateWindow()

        self.password_input.setFocus()

    # =====================================================
    # Information from Polkit/PAM
    # =====================================================

    def show_information(
        self,
        message: str,
    ):
        self.status_label.setProperty(
            "state",
            "information",
        )

        self._refresh_status_style()

        self.status_label.setText(
            self._clean_message(message)
        )

    def show_error(
        self,
        message: str,
    ):
        self.status_label.setProperty(
            "state",
            "error",
        )

        self._refresh_status_style()

        self.status_label.setText(
            self._clean_message(message)
        )

        self.password_input.clear()

        self.password_input.setEnabled(True)

        self.authenticate_button.setEnabled(True)

        self.cancel_button.setEnabled(True)

        self.password_input.setFocus()

    def show_authenticating(self):

        self.status_label.setProperty(
            "state",
            "information",
        )

        self._refresh_status_style()

        self.status_label.setText(
            "Authenticating…"
        )

        self.password_input.setEnabled(False)

        self.authenticate_button.setEnabled(False)

    def authentication_failed(self):

        self.show_error(
            "Authentication failed. "
            "Please check your password and try again."
        )

    # =====================================================
    # Authenticate
    # =====================================================

    def _authenticate(self):

        password = self.password_input.text()

        if not password:

            self.show_error(
                "Enter your password to continue."
            )

            return

        self.show_authenticating()

        # agent.py receives this and calls
        # PolkitAgent.Session.response()
        self.authenticate_requested.emit(
            password
        )

        # Don't leave the password sitting in the widget
        self.password_input.clear()

        password = ""

    # =====================================================
    # Cancel
    # =====================================================

    def _cancel(self):

        self.cancel_requested.emit()

    # =====================================================
    # Finish from agent.py
    # =====================================================

    def finish(self):

        self._allow_close = True

        self.password_input.clear()

        self.accept()

    def cancel_dialog(self):

        self._allow_close = True

        self.password_input.clear()

        self.reject()

    # =====================================================
    # Window events
    # =====================================================

    def closeEvent(
        self,
        event: QCloseEvent,
    ):

        if self._allow_close:

            event.accept()

            return

        event.ignore()

        self.cancel_requested.emit()

    def keyPressEvent(
        self,
        event: QKeyEvent,
    ):

        if event.key() == Qt.Key.Key_Escape:

            self.cancel_requested.emit()

            return

        super().keyPressEvent(event)

    # =====================================================
    # Helpers
    # =====================================================

    def _refresh_status_style(self):

        self.status_label.style().unpolish(
            self.status_label
        )

        self.status_label.style().polish(
            self.status_label
        )

    @staticmethod
    def _clean_message(
        message: str | None,
    ) -> str:

        if not message:
            return ""

        text = str(message)

        # Messages should be rendered as plain text.
        # These handle the markup artifacts we've seen.
        replacements = {
            "<br>": "\n",
            "<br/>": "\n",
            "<br />": "\n",
            "<br aria-hidden=\"true\">": "\n",
            "<br aria-hidden='true'>": "\n",
            "&lt;": "<",
            "&gt;": ">",
            "&amp;": "&",
            "&quot;": '"',
            "&#39;": "'",
        }

        for old, new in replacements.items():
            text = text.replace(
                old,
                new,
            )

        return text.strip()
