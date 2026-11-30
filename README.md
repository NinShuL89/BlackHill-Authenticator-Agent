# BlackHill Authenticator Agent

[Español](#español) | [English](#english)

## Español

BlackHill Authenticator Agent es un agente de autenticación Polkit para:

- Nikanawe Desktop
- BlackHill Platform
- Arch Linux
- Qtile

## Estado Actual

**Versión:** 0.1.0  
**Estado:** Desarrollo activo  
**Implementaciones:** Rust (en desarrollo) y Python

El agente Rust ofrece una interfaz GTK4 en Python mediante PyGObject como opción
experimental; la interfaz GTK4 en Rust sigue siendo la predeterminada. La
implementación antigua en Python/PyQt6 permanece separada.

## Descripción General

BlackHill Authenticator Agent es un agente de autenticación Polkit escrito en Rust que se registra en el bus D-Bus de Polkit para manejar solicitudes de autenticación de forma segura y eficiente.

### Responsabilidades

**Realiza:**

- Se registra como agente de autenticación Polkit en el bus D-Bus
- Recibe solicitudes de autenticación desde Polkit
- Inicia sesiones Polkit autenticadas
- Solicita la contraseña de forma oculta y segura
- Devuelve la respuesta autenticada a Polkit
- Permite reintentar o cancelar desde el diálogo

**NO realiza:**

- No reemplaza `polkitd`
- No decide las políticas del sistema
- No modifica archivos `.policy`
- No utiliza `sudo` para evitar Polkit
- No escribe contraseñas en logs

## Cambios por Versión

### v0.2.0 (Desarrollo - Interfaz GTK4)

**Estado:** En desarrollo 🚀

#### Implementación en Rust - Mejoras
- **Módulo UI:**
  - `ui/mod.rs`: comunicación entre el agente y el bucle GTK
  - `ui/authentication_dialog.rs`: Componente de diálogo de autenticación

- **Características UI:**
  - Diálogo moderno GTK4 para solicitud de contraseña
  - Campo de contraseña seguro (oculto)
  - Botones Autenticar/Cancelar
  - Información de acción y usuario visible
  - Mensajes e indicaciones de Polkit
  - Estilo y logotipo BlackHill integrados en el ejecutable

- **Dependencias nuevas:**
  - `gtk4 = "0.8"`: Interfaz gráfica moderna
  - `glib = "0.19"`: Bindings de GLib

#### Cambios en main.rs
- Integra el bucle GTK con el agente Polkit mediante canales asíncronos.
- Si GTK no puede iniciarse y existe una terminal, usa la entrada de terminal.
- Si no hay pantalla ni terminal, informa del error y termina.

#### Próximos pasos para v0.2.0
- [x] Integración UI con agente
- [x] Diálogo GTK4 y alternativa de terminal cuando GTK no inicia
- [x] Styling personalizado BlackHill
- [ ] Prueba completa con Polkit en una sesión real
  - Verificados en Rust/GTK4: autorización exitosa, cancelación desde el diálogo
    y éxito tras dos intentos fallidos. El límite de tres intentos se verificó
    con una sesión simulada; falta la cancelación iniciada por Polkit.
- [ ] Soporte completo para múltiples solicitudes: el backend nativo
  experimental admite una activa y hasta ocho en espera, en orden de llegada;
  falta validarlo con Polkit real. El backend predeterminado no usa esta cola.
- [ ] Validar la integración experimental del agente Rust con Python/GTK4 en una sesión real

### v0.1.0 (Actual - Terminal)

**Estado:** implementación inicial de terminal

#### Implementación en Rust
- **Arquitectura principal:**
  - `main.rs`: Punto de entrada y lógica principal
  - `agent/mod.rs`: Módulo principal del agente
  - `agent/listener.rs`: Escuchador de solicitudes D-Bus
  - `agent/session.rs`: Gestor de sesiones Polkit

- **Características:**
  - Comunicación asincrónica con Tokio
  - Interfaz D-Bus con `zbus-polkit-agent`
  - Lectura segura de contraseña con `rpassword`
  - Soporte multi-thread
  - Manejo de señales del sistema

- **Dependencias principales:**
  - `tokio`: Runtime asincrónico
  - `zbus-polkit-agent`: Integración Polkit D-Bus
  - `rpassword`: Entrada segura de contraseña

#### Implementación en Python
- Versión anterior basada en:
  - `main.py`: Punto de entrada
  - `agent.py`: Lógica del agente Polkit
  - `dialog.py`: Interfaz gráfica con PyQt6
  - `install.sh`: Script de instalación

- **Características:**
  - Interfaz gráfica PyQt6
  - Integración con Polkit mediante D-Bus
  - Archivo `.desktop` para integración de escritorio
  - Servicio systemd

#### Compilación y Compilador
- **Rust Edition:** 2024
- **Versiones de dependencias:** Pinned (versions específicas)
  - `tokio = 1.52.1`
  - `zbus-polkit-agent = 0.4.3`
  - `rpassword = 7.5.2`

#### Configuración de Release
- Strip de símbolos (`strip = true`)
- Link Time Optimization (LTO)
- Una unidad de codegen para mejor optimización
- Panic abort en release

## Compilación

### Requisitos
- Rust compatible con la edición 2024 (1.85 o posterior; algunas dependencias pueden requerir una versión más reciente)
- Cargo
- GTK4 dev libraries (para v0.2.0+)
- Bibliotecas y cabeceras de desarrollo de Polkit (`polkit-agent-1`)

### Build Rust

```bash
# Verificar formato
cargo fmt

# Verificar tipos
cargo check

# Linting
cargo clippy --all-targets --all-features

# Compilar debug
cargo build

# Compilar optimizado para producción
cargo build --release
```

### Interfaz experimental Python/GTK4

Requiere Python 3, PyGObject y GTK4 instalados para `/usr/bin/python3`. Desde la
raíz del repositorio:

```bash
BLACKHILL_UI=python-gtk4 \
BLACKHILL_GTK_PROMPT="$PWD/blackhill_auth/gtk_prompt.py" \
cargo run
```

La ruta debe ser absoluta. Esta opción inicia Python en modo aislado y comunica
la solicitud y la respuesta a través de tuberías privadas. Todavía no se ha
validado con una autenticación Polkit real y no corrige la limitación de
cancelación descrita abajo.

Para probar el backend experimental que usa la API oficial de Polkit:

```bash
BLACKHILL_POLKIT_BACKEND=native \
BLACKHILL_UI=python-gtk4 \
BLACKHILL_GTK_PROMPT="$PWD/blackhill_auth/gtk_prompt.py" \
cargo run
```

Este backend no se ha validado con Polkit y PAM reales. Úsalo solo en un
entorno aislado: cancelar puede registrar fallos PAM. El backend anterior sigue
siendo el predeterminado.

El backend nativo procesa una solicitud a la vez y admite hasta ocho solicitudes
en espera; rechaza las adicionales. Las solicitudes canceladas en la cola no
inician una sesión PAM.

**Pendiente:** [polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
describe cancelaciones contabilizadas por `pam_faillock` con el auxiliar
activado por socket; la [corrección propuesta](https://github.com/polkit-org/polkit/pull/719)
sigue abierta. No se ha comprobado si la instalación local incluye un parche ni
si el backend nativo reproduce el problema. No cambies la política PAM para
probarlo.

### Instalación

```bash
# Compilar e instalar
cargo install --path .

# Desde la implementación Python
cd blackhill_auth
./install.sh
```

## Estructura del Proyecto

```
.
├── Cargo.toml              # Configuración del proyecto Rust
├── Cargo.lock              # Dependencias bloqueadas
├── README.md               # Este archivo
├── CHANGELOG.md            # Historial de cambios
├── CONTRIBUTING.md         # Guía para contribuidores
├── DEVELOPMENT.md          # Guía de desarrollo técnico
├── src/
│   ├── main.rs             # Punto de entrada
│   ├── agent/
│   │   ├── mod.rs          # Módulo principal del agente
│   │   ├── listener.rs     # Escuchador D-Bus
│   │   └── session.rs      # Gestión de sesiones
│   └── ui/                 # (v0.2.0+) Módulo de interfaz GTK4
│       ├── mod.rs          # Canal y bucle GTK
│       ├── authentication_dialog.rs  # Componente de diálogo
│       └── style.css       # Estilo BlackHill para GTK4
├── blackhill_auth/         # Implementación en Python
│   ├── main.py
│   ├── agent.py
│   ├── dialog.py
│   ├── install.sh
│   ├── systemd/
│   └── assets/
└── target/                 # Binarios compilados
```

## Documentación Adicional

- **[CHANGELOG.md](./CHANGELOG.md)** - Historial de versiones y cambios
- **[CONTRIBUTING.md](./CONTRIBUTING.md)** - Guía para contribuidores
- **[DEVELOPMENT.md](./DEVELOPMENT.md)** - Guía técnica de desarrollo

## Próximas Versiones Planeadas

### v0.2.0 (Desarrollo - GTK4 UI)
- [ ] Interfaz gráfica moderna con GTK4
- [x] Integración UI con agente
- [x] Styling personalizado BlackHill
- [x] Fallback a terminal si GTK no inicia y hay una terminal
- [ ] Tests de integración
- [ ] Mejor manejo de errores y logging
- [ ] Validación completa del agente Rust con GTK4/PyGObject en Python

**Limitación:** el backend predeterminado serializa las llamadas de autenticación
y cancelación. Una cancelación enviada por Polkit no interrumpe una solicitud en
curso; el botón Cancelar del diálogo sí cancela la solicitud actual.
En una prueba real, interrumpir el auxiliar durante la autenticación registró
fallos PAM; según la política del sistema, esto puede bloquear temporalmente la cuenta.

### v0.3.0+
- [ ] Caché seguro de sesiones
- [ ] Integración con gestores de contraseñas
- [ ] Métricas y monitoreo
- [ ] Soporte para múltiples idiomas (i18n)
- [ ] Accesibilidad mejorada

## English

BlackHill Authenticator Agent is a Polkit authentication agent for:

- Nikanawe Desktop
- BlackHill Platform
- Arch Linux
- Qtile

### Current status

- **Version:** 0.1.0
- **Status:** Active development
- **Implementations:** Rust (in development) and Python

The Rust agent offers a Python GTK4 interface using PyGObject as an experimental
option; the Rust GTK4 interface remains the default. The older Python/PyQt6
implementation remains separate.

### Overview

BlackHill Authenticator Agent is a Polkit authentication agent written in Rust.
It registers with Polkit over D-Bus to handle authentication requests.

#### Responsibilities

**It does:**

- Register as a Polkit authentication agent on D-Bus
- Receive authentication requests from Polkit
- Start Polkit authentication sessions
- Request passwords with hidden input
- Return responses to Polkit
- Allow retries and cancellation from the dialog

**It does not:**

- Replace `polkitd`
- Decide system policies
- Modify `.policy` files
- Use `sudo` to bypass Polkit
- Log passwords

### Changes by version

#### v0.2.0 (in development - GTK4 interface)

**Status:** In development

**Rust UI module:**

- `ui/mod.rs`: communication between the agent and the GTK loop
- `ui/authentication_dialog.rs`: authentication dialog component

**UI features:**

- GTK4 password dialog with hidden entry
- Authenticate and Cancel buttons
- Visible action and user information
- Polkit messages and prompts
- BlackHill styling and logo embedded in the executable

**New dependencies:**

- `gtk4 = "0.8"`: graphical interface
- `glib = "0.19"`: GLib bindings

**Changes in `main.rs`:**

- Connects the GTK loop to the Polkit agent through asynchronous channels.
- Falls back to terminal input when GTK cannot start and a terminal is available.
- Reports an error and exits if neither a display nor a terminal is available.

**Next steps for v0.2.0:**

- [x] Integrate the UI with the agent
- [x] GTK4 dialog and terminal fallback when GTK cannot start
- [x] Custom BlackHill styling
- [ ] Full Polkit test in a real session
  - Verified with Rust/GTK4: successful authorization, dialog cancellation,
    and success after two failed attempts. The three-attempt limit was tested
    with a simulated session; Polkit-initiated cancellation remains outstanding.
- [ ] Full support for multiple requests: the experimental native backend
  accepts one active request and up to eight queued requests in arrival order;
  real Polkit validation remains outstanding. The default backend has no queue.
- [ ] Validate the experimental Rust agent and Python/GTK4 integration in a real session

#### v0.1.0 (current - terminal)

**Status:** Initial terminal implementation

**Rust architecture:**

- `main.rs`: entry point and main logic
- `agent/mod.rs`: main agent module
- `agent/listener.rs`: D-Bus request listener
- `agent/session.rs`: Polkit session manager

**Features:** asynchronous Tokio communication, D-Bus integration through
`zbus-polkit-agent`, hidden password input with `rpassword`, multithreaded
runtime, and system signal handling.

**Python implementation:** `main.py` is the entry point, `agent.py` implements
the Polkit agent, `dialog.py` provides a PyQt6 interface, and `install.sh`
provides installation. It also includes a desktop file and a systemd service.

**Build configuration:** Rust edition 2024; pinned direct dependencies include
`tokio = 1.52.1`, `zbus-polkit-agent = 0.4.3`, and `rpassword = 7.5.2`.
Release builds strip symbols, enable LTO, use one codegen unit, and abort on
panic.

### Building

**Requirements:**

- Rust supporting edition 2024 (1.85 or later; some dependencies may require a newer version)
- Cargo
- GTK4 development libraries for v0.2.0+
- Polkit development libraries and headers (`polkit-agent-1`)

```bash
# Format code
cargo fmt

# Check types
cargo check

# Lint
cargo clippy --all-targets --all-features

# Build debug and release binaries
cargo build
cargo build --release
```

### Installation

```bash
# Build and install Rust
cargo install --path .

# Install the Python implementation
cd blackhill_auth
./install.sh
```

### Experimental Python/GTK4 interface

Requires Python 3, PyGObject and GTK4 installed for `/usr/bin/python3`. From the
repository root:

```bash
BLACKHILL_UI=python-gtk4 \
BLACKHILL_GTK_PROMPT="$PWD/blackhill_auth/gtk_prompt.py" \
cargo run
```

The path must be absolute. This option starts Python in isolated mode and sends
the prompt and response through private pipes. It has not yet been validated
with real Polkit authentication and does not fix the cancellation limitation
described below.

To try the experimental backend using the official Polkit API:

```bash
BLACKHILL_POLKIT_BACKEND=native \
BLACKHILL_UI=python-gtk4 \
BLACKHILL_GTK_PROMPT="$PWD/blackhill_auth/gtk_prompt.py" \
cargo run
```

This backend has not been validated with real Polkit and PAM. Use it only in an
isolated environment: cancellation can record PAM failures. The previous
backend remains the default.

The native backend processes one request at a time and queues up to eight
others; additional requests are rejected. Requests cancelled while queued do
not start a PAM session.

**Open issue:** [polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
describes cancellations counted by `pam_faillock` with the socket-activated
helper; the [proposed fix](https://github.com/polkit-org/polkit/pull/719) is
still open. Whether the local installation includes a patch or the native
backend reproduces the issue has not been verified. Do not change PAM policy
to test it.

### Project structure

```text
.
├── Cargo.toml              # Rust project configuration
├── Cargo.lock              # Locked dependencies
├── README.md               # This file
├── CHANGELOG.md            # Change history
├── CONTRIBUTING.md         # Contributor guide
├── DEVELOPMENT.md          # Technical development guide
├── src/
│   ├── main.rs             # Entry point
│   ├── agent/
│   │   ├── mod.rs          # Main agent module
│   │   ├── listener.rs     # D-Bus listener
│   │   └── session.rs      # Session management
│   └── ui/                 # GTK4 interface module
│       ├── mod.rs          # GTK channel and loop
│       ├── authentication_dialog.rs
│       └── style.css       # BlackHill GTK4 styling
├── blackhill_auth/         # Python implementation
│   ├── main.py
│   ├── agent.py
│   ├── dialog.py
│   ├── install.sh
│   ├── systemd/
│   └── assets/
└── target/                 # Build outputs
```

### Additional documentation

- [CHANGELOG.md](./CHANGELOG.md) - Version history and changes
- [CONTRIBUTING.md](./CONTRIBUTING.md) - Contributor guide
- [DEVELOPMENT.md](./DEVELOPMENT.md) - Technical development guide

### Planned versions

#### v0.2.0 (in development)

- [ ] Modern GTK4 interface
- [x] UI integration with the agent
- [x] Custom BlackHill styling
- [x] Terminal fallback if GTK cannot start and a terminal is available
- [ ] Integration tests
- [ ] Improved error handling and logging
- [ ] Full validation of the Rust agent with Python GTK4/PyGObject

**Limitation:** The default Polkit backend serializes authentication and
cancellation calls. A Polkit-initiated cancellation cannot interrupt a request
in progress; the dialog's Cancel button cancels the current request.
In a real test, interrupting the helper during authentication recorded PAM
failures; depending on system policy, this can temporarily lock the account.

#### v0.3.0+

- [ ] Secure session cache
- [ ] Password manager integration
- [ ] Metrics and monitoring
- [ ] Multiple languages (i18n)
- [ ] Improved accessibility
