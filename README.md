# BlackHill Authenticator Agent

[Español](#español) | [English](#english)

## Español

BlackHill Authenticator Agent es un agente de autenticación Polkit para Linux.
Está en desarrollo; la versión del paquete es **0.2.0**.

### Arquitectura

- **Rust** registra el agente y gestiona las sesiones y la cancelación mediante
  las API oficiales `PolkitAgentListener` y `PolkitAgentSession`.
- **Python/PyGObject** implementa toda la interfaz gráfica GTK4, incluidos el
  estilo y el diálogo.
- Ambos procesos intercambian la solicitud y la respuesta mediante tuberías
  privadas. Las contraseñas no se escriben en los registros.

Las próximas actualizaciones mantendrán esta arquitectura sencilla, evitando
modernizaciones innecesarias sin impedir correcciones ni mejoras de seguridad.

El diálogo permite cancelar con Escape o con Tab y Espacio, y expone la
pregunta como etiqueta accesible del campo. Aún falta validarlo con un lector
de pantalla real.

Los textos propios del diálogo están disponibles en español e inglés según las
preferencias de idioma del sistema; se usa inglés si no hay un idioma
compatible. Los mensajes recibidos de Polkit se muestran sin modificarlos.

El agente no reemplaza `polkitd`, no cambia las políticas de Polkit ni PAM y no
autoriza operaciones por sí mismo. Atiende una solicitud a la vez, mantiene
hasta ocho en espera y permite hasta tres intentos por solicitud.

### Estado y advertencia

En una prueba real con una cuenta desechable se informó de una autorización
exitosa; se observó la ejecución del auxiliar Polkit para esa cuenta. **La
cancelación real y el comportamiento ante contraseñas incorrectas siguen sin
validar.** Usa el agente solo en un entorno aislado hasta completar esa
validación. Las pruebas simuladas y un D-Bus privado no demuestran el
comportamiento real de PAM.

Interrumpir un auxiliar de Polkit registró fallos PAM en una prueba anterior.
Las cancelaciones podrían bloquear temporalmente la
cuenta según la política del sistema. [polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
describe un problema relacionado y la [corrección propuesta](https://github.com/polkit-org/polkit/pull/719)
sigue abierta. No se ha comprobado si el paquete local está afectado o
parcheado. No modifiques PAM ni pruebes repetidamente sobre una cuenta real para
evitar el bloqueo.

### Requisitos y ejecución de desarrollo

Se necesitan Rust con edición 2024, Cargo, bibliotecas y cabeceras de desarrollo
de Polkit (`polkit-agent-1`), Python 3, PyGObject y GTK4 para `/usr/bin/python3`.
En Arch Linux, los paquetes de ejecución incluyen `polkit`, `python`,
`python-gobject` y `gtk4`.

Desde la raíz del proyecto:

```bash
cargo build
BLACKHILL_GTK_PROMPT="$PWD/blackhill_auth/gtk_prompt.py" cargo run
```

La ruta de desarrollo debe ser absoluta. La instalación usa por defecto
`/usr/share/blackhill-authenticator-agent/gtk_prompt.py`, sin variable adicional.
El agente debe ejecutarse como usuario de la sesión gráfica, no como root.

### Instalación

Compila primero como usuario y después ejecuta el instalador:

```bash
cargo build --release
sudo -A ./blackhill_auth/install.sh
```

El instalador copia el binario, el diálogo y sus recursos, el archivo de
escritorio y el servicio de usuario. No instala dependencias ni activa el
servicio automáticamente. Para activarlo, evita ejecutar otro agente Polkit en
la misma sesión:

```bash
systemctl --user daemon-reload
systemctl --user enable --now blackhill-authenticator-agent.service
```

### Desarrollo

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
xvfb-run -a /usr/bin/python3 -m unittest discover -s tests -p test_gtk_prompt.py -v
cargo build
/usr/bin/python3 -m unittest discover -s tests -p test_native_registration.py -v
```

Las pruebas anteriores no inician autenticación PAM real. Encontrarás más
detalles en [DEVELOPMENT.md](./DEVELOPMENT.md) y el historial de versiones en
[CHANGELOG.md](./CHANGELOG.md).

## English

BlackHill Authenticator Agent is a Linux Polkit authentication agent. It is
under development; the package version is **0.2.0**.

### Architecture

- **Rust** registers the agent and manages sessions and cancellation through
  the official `PolkitAgentListener` and `PolkitAgentSession` APIs.
- **Python/PyGObject** implements the entire GTK4 graphical interface,
  including the dialog and styling.
- The processes exchange prompts and responses through private pipes.
  Passwords are not written to logs.

Future updates will keep this architecture simple, avoiding unnecessary
modernization while allowing fixes and security improvements.

The dialog supports cancellation with Escape or Tab and Space, and exposes
the prompt as the input's accessible label. Testing with a real screen reader
is still pending.

The dialog's own text is available in English and Spanish according to the
system language preferences, falling back to English. Messages received from
Polkit are displayed unchanged.

The agent does not replace `polkitd`, change Polkit or PAM policy, or authorize
operations itself. It handles one request at a time, queues up to eight, and
allows up to three attempts per request.

### Status and warning

A real test with a disposable account reported successful authorization, and
the Polkit helper was observed running for that account. **Real cancellation
and incorrect-password behavior remain unvalidated.** Use the agent only in an
isolated environment until validation is complete. Simulated tests and a
private D-Bus do not demonstrate real PAM behavior.

Interrupting a Polkit helper recorded PAM failures in an earlier test.
Cancellation could temporarily lock an account,
depending on system policy. [polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
describes a related issue and its [proposed fix](https://github.com/polkit-org/polkit/pull/719)
is still open. Whether the local package is affected or patched has not been
verified. Do not change PAM policy or repeatedly test against a real account
to avoid lockout.

### Requirements and development

Rust with edition 2024, Cargo, Polkit development libraries and headers
(`polkit-agent-1`), Python 3, PyGObject and GTK4 for `/usr/bin/python3` are
required. On Arch Linux, runtime packages include `polkit`, `python`,
`python-gobject` and `gtk4`.

From the project root:

```bash
cargo build
BLACKHILL_GTK_PROMPT="$PWD/blackhill_auth/gtk_prompt.py" cargo run
```

The development path must be absolute. An installed agent defaults to
`/usr/share/blackhill-authenticator-agent/gtk_prompt.py` without an additional
variable. Run the agent as the graphical-session user, not as root.

### Installation

Build as your user, then run the installer:

```bash
cargo build --release
sudo -A ./blackhill_auth/install.sh
```

The installer copies the binary, prompt and assets, desktop file and user
service. It does not install dependencies or enable the service automatically.
Before enabling it, avoid running another Polkit agent in the same session:

```bash
systemctl --user daemon-reload
systemctl --user enable --now blackhill-authenticator-agent.service
```

### Development checks

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
xvfb-run -a /usr/bin/python3 -m unittest discover -s tests -p test_gtk_prompt.py -v
cargo build
/usr/bin/python3 -m unittest discover -s tests -p test_native_registration.py -v
```

These tests do not start real PAM authentication. See
[DEVELOPMENT.md](./DEVELOPMENT.md) for details and [CHANGELOG.md](./CHANGELOG.md)
for version history.
