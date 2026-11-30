#!/usr/bin/env bash

set -euo pipefail

PROJECT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
INSTALL_ROOT="/usr/share/blackhill-authenticator-agent"
BIN_PATH="/usr/bin/blackhill-authenticator-agent"
APPLICATIONS_PATH="/usr/share/applications"
SYSTEMD_USER_PATH="/usr/lib/systemd/user"

if [[ "${EUID}" -ne 0 ]]; then
    echo "Run the installer with:"
    echo "  sudo ./install.sh"
    exit 1
fi

echo "Installing required Arch Linux packages..."

pacman -S --needed \
    polkit \
    python \
    python-gobject \
    python-pyqt6

echo "Installing BlackHill Authenticator Agent..."

install -d -m 755 "${INSTALL_ROOT}"
install -d -m 755 "${INSTALL_ROOT}/blackhill_auth"
install -d -m 755 "${APPLICATIONS_PATH}"
install -d -m 755 "${SYSTEMD_USER_PATH}"

install -m 644 \
    "${PROJECT_DIR}/blackhill_auth/__init__.py" \
    "${INSTALL_ROOT}/blackhill_auth/__init__.py"

install -m 644 \
    "${PROJECT_DIR}/blackhill_auth/agent.py" \
    "${INSTALL_ROOT}/blackhill_auth/agent.py"

install -m 644 \
    "${PROJECT_DIR}/blackhill_auth/dialog.py" \
    "${INSTALL_ROOT}/blackhill_auth/dialog.py"

install -m 644 \
    "${PROJECT_DIR}/blackhill_auth/main.py" \
    "${INSTALL_ROOT}/blackhill_auth/main.py"

install -m 644 \
    "${PROJECT_DIR}/assets/style.qss" \
    "${INSTALL_ROOT}/style.qss"

install -m 644 \
    "${PROJECT_DIR}/blackhill-auth.desktop" \
    "${APPLICATIONS_PATH}/blackhill-authenticator-agent.desktop"

install -m 644 \
    "${PROJECT_DIR}/systemd/blackhill-auth.service" \
    "${SYSTEMD_USER_PATH}/blackhill-authenticator-agent.service"

cat > "${BIN_PATH}" <<'EOF'
#!/usr/bin/env bash

set -euo pipefail

export PYTHONPATH="/usr/share/blackhill-authenticator-agent${PYTHONPATH:+:${PYTHONPATH}}"

exec /usr/bin/python \
    -m blackhill_auth.main \
    "$@"
EOF

chmod 755 "${BIN_PATH}"

echo
echo "BlackHill Authenticator Agent was installed successfully."
echo
echo "Do not start it with sudo."
echo
echo "To start it now:"
echo "  blackhill-authenticator-agent"
echo
echo "To enable its user service:"
echo "  systemctl --user daemon-reload"
echo "  systemctl --user enable --now blackhill-authenticator-agent.service"
