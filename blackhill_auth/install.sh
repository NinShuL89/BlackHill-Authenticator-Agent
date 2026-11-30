#!/usr/bin/env bash

set -euo pipefail

PROJECT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
DESTDIR="${DESTDIR:-}"
INSTALL_ROOT="${DESTDIR}/usr/share/blackhill-authenticator-agent"
BIN_PATH="${DESTDIR}/usr/bin/blackhill-authenticator-agent"
BIN_SOURCE="${PROJECT_DIR}/target/release/blackhill-authenticator-agent"

if [[ "${EUID}" -ne 0 && -z "${DESTDIR}" ]]; then
    echo "Build first with: cargo build --release"
    echo "Then run: sudo -A ./blackhill_auth/install.sh"
    exit 1
fi

if [[ ! -x "${BIN_SOURCE}" ]]; then
    echo "Release binary not found. Run cargo build --release first." >&2
    exit 1
fi

if [[ -n "${DESTDIR}" && "${DESTDIR}" != /* ]]; then
    echo "DESTDIR must be an absolute path." >&2
    exit 1
fi

install -d -m 755 "${DESTDIR}/usr/bin" "${INSTALL_ROOT}/assets" \
    "${DESTDIR}/usr/share/applications" "${DESTDIR}/usr/lib/systemd/user"
install -m 755 "${BIN_SOURCE}" "${BIN_PATH}"
install -m 644 "${PROJECT_DIR}/blackhill_auth/gtk_prompt.py" "${INSTALL_ROOT}/gtk_prompt.py"
install -m 644 "${PROJECT_DIR}/blackhill_auth/assets/style.css" \
    "${PROJECT_DIR}/blackhill_auth/assets/BlackHill.png" "${INSTALL_ROOT}/assets/"
install -m 644 "${PROJECT_DIR}/blackhill_auth/blackhill-auth.desktop" \
    "${DESTDIR}/usr/share/applications/blackhill-authenticator-agent.desktop"
install -m 644 "${PROJECT_DIR}/blackhill_auth/systemd/blackhill-auth.service" \
    "${DESTDIR}/usr/lib/systemd/user/blackhill-authenticator-agent.service"

if [[ -n "${DESTDIR}" ]]; then
    echo "Staged installation under ${DESTDIR}."
else
    echo "Installed. Start the agent as your desktop user, not as root."
    echo "To enable the user service:"
    echo "  systemctl --user daemon-reload"
    echo "  systemctl --user enable --now blackhill-authenticator-agent.service"
fi
