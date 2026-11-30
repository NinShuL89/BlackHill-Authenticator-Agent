# BlackHill Authenticator Agent - Development Guide

[English](#english) | [Español](#español)

## English

## v0.2.0 Development: GTK4 Integration

### Overview

Version 0.2.0 introduces a modern GTK4-based graphical user interface for the authentication dialog, replacing the terminal-based password prompt of v0.1.0.

### Architecture

#### UI Module (`src/ui/`)

**Components:**

- **`mod.rs`**: Runs the GTK main loop and exchanges prompts and responses
  with the agent over Tokio channels.

- **`authentication_dialog.rs`**: AuthenticationDialog
  - Builds the authentication prompt dialog
  - Manages password entry field
  - Emits response signals
  - Embeds the logo and loads `style.css` into the GTK display

#### Integration with Agent

The agent runs on a Tokio runtime in a worker thread. GTK runs on the main
thread. Each Polkit prompt is sent to GTK and its response is returned to the
agent. Terminal input is used only if GTK initialization fails and stdin is a
terminal.

An experimental Rust-to-Python GTK4 prompt is available using PyGObject.
The Rust agent starts the Python prompt as a separate process and exchanges JSON
over private pipes. The older PyQt6 agent remains separate. The Python prompt
has not been validated with real Polkit authentication.

### Current State

- ✅ GTK4 UI module structure created
- ✅ AuthenticationDialog component implemented
- ✅ GTK prompt integrated with the Polkit agent
- ✅ Terminal fallback when GTK cannot initialize
- ✅ BlackHill GTK styling and embedded logo
- ⏳ End-to-end testing against Polkit in a real desktop session

On 2026-11-28, a real `pkcheck` request using
`org.freedesktop.policykit.exec` verified successful authorization and
cancellation from the Rust/GTK4 dialog without executing a privileged program.
A subsequent request succeeded after two failed attempts. A simulated session
verified that a third failure ends authentication without a fourth attempt,
and that success on the third attempt is accepted. Polkit-initiated
cancellation remains unverified and is currently limited as described below.
The Python integration was not tested against real Polkit.

Isolated tests confirm that dropping a Rust prompt future closes the Rust GTK4
or Python GTK4 window, and skips a Rust GTK4 prompt cancelled before display.
This does not test cancellation initiated by Polkit.

An isolated PAM test used temporary service configuration and a separate
failure tally: an otherwise permitted authentication was denied after three
simulated failures. The real account tally was unchanged. This test did not
exercise Polkit or its cancellation behavior.

Another check in an active X11 session confirmed that the Rust agent registers
and stops cleanly. A non-interactive `pkcheck` returned `auth_admin` without
starting authentication; it did not test the dialog or cancellation.

### Next Steps

1. **Create UI features**:
   - Implement proper dialog response handling
   - Add password validation feedback
   - Add attempt counter display

2. **Testing**:
   - Unit tests for UI components
   - Integration tests with Polkit
   - Manual testing with real Polkit requests

3. **Polish**:
   - Accessibility features
   - Internationalization (i18n)

4. **Integration**:
   - Validate the experimental Rust agent and Python GTK4 interface with Polkit

### Dependencies

```toml
gtk4 = "0.8"
glib = "0.19"
gio = "0.19"
polkit = "0.19"
polkit-agent = "0.19"
```

### System Requirements

For GTK4 support:
- GTK 4.0+
- GLib 2.68+
- Polkit development libraries, including `polkit-agent-1`
- Running X11 or Wayland

### Fallback Strategy

If GTK fails to initialize:
1. Log the error
2. Fall back to terminal-based authentication (v0.1.0 behavior)
3. Use terminal input if stdin is a terminal; otherwise exit with an error

### Design Notes

- **Dialog UI**: BlackHill styling based on the existing Python UI palette
- **Security**: Password field is marked as password input
- **Accessibility**: Proper labels and keyboard navigation
- **Responsiveness**: Non-blocking async GTK integration with Tokio

### Known Limitations

- Polkit cancellation cannot interrupt a running request in the default
  backend because the `zbus-polkit-agent` interface serializes its methods.
  The dialog's Cancel button does cancel the current request.
- In a real test, interrupting the Polkit helper recorded PAM failures. Repeated
  cancellation tests can lock an account, depending on system policy.
- [polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
  reports cancellation being counted as a failure with the socket-activated
  helper and `pam_faillock`. The [proposed upstream fix](https://github.com/polkit-org/polkit/pull/719)
  is open and does not cover every blocked PAM module. The local package's
  patch status and the native backend's behavior remain unverified; do not
  assume this report proves the cause of the earlier test.
- The experimental native backend accepts one active request and up to eight
  pending requests in FIFO order. Overflow is rejected; cancellation while
  queued does not start a session. Shutdown cancels active and queued requests.
  The default backend does not use this queue. Real Polkit validation remains
  outstanding.

### Experimental official Polkit integration

The target architecture keeps the Polkit listener and session in Rust and the
GTK4 interface in Python. `PolkitAgentListener` must handle its cancellable and
complete each request once; `PolkitAgentSession` handles the authentication
conversation and cancellation. PAM remains part of the system authentication
stack where configured; the agent must not change its policy.

The Rust listener binding must accept a null icon name and propagate asynchronous
errors. The existing `polkit-agent` 0.19 bindings do not provide listener
subclassing, and `polkit-agent-rs` 0.3.0's listener subclass implementation
does not handle these cases correctly. The experimental adapter in
`src/native_polkit.rs` is connected to `PolkitAgentSession` and the Python GTK4
prompt in `src/agent/native.rs`, selected with `BLACKHILL_POLKIT_BACKEND=native`
and `BLACKHILL_UI=python-gtk4`. Simulated tests cover cancellation and late
results; a private-bus test covers registration and rejection of an unsupported
identity. Real Polkit authentication and cancellation remain unverified. See the official
[listener](https://polkit.pages.freedesktop.org/polkit/PolkitAgentListener.html)
and [session](https://polkit.pages.freedesktop.org/polkit/PolkitAgentSession.html)
documentation.

Test cancellation, late callbacks, retries and errors with simulated sessions
first. Real PAM behavior requires a separate isolated environment and explicit
approval; using the official API alone does not guarantee that cancellation
will avoid PAM failure records. Retire the existing backend and legacy UI only
after the replacement and installation path have been verified.

### Testing Commands

```bash
# Check compilation
cargo check

# Build debug binary
cargo build

# Run with Polkit
./target/debug/blackhill-authenticator-agent

# Test the GTK dialog with a virtual display
xvfb-run -a cargo test ui::authentication_dialog::tests::prompt_visibility_and_response -- --ignored
xvfb-run -a cargo test ui::tests::python_gtk_prompt_returns_cancellation_to_rust -- --ignored
xvfb-run -a cargo test ui::tests::dropping_python_prompt_closes_its_window -- --ignored
xvfb-run -a cargo test ui::tests::cancellation_waits_for_python_window_to_close -- --ignored
xvfb-run -a cargo test agent::native::tests::polkit_cancellation_closes_python_dialog -- --ignored

# Test registration on a private D-Bus without real Polkit or PAM
cargo build
/usr/bin/python3 -m unittest discover -s tests -p test_native_registration.py -v

# Test the Python GTK4 prompt with a virtual display
xvfb-run -a /usr/bin/python3 -m unittest discover -s tests -p test_gtk_prompt.py -v

# Check for unused code warnings
cargo clippy --all-targets
```

## Español

### Desarrollo de v0.2.0: integración GTK4

#### Descripción general

La versión 0.2.0 incorpora una interfaz gráfica GTK4 para el diálogo de
autenticación, en lugar de la solicitud de contraseña por terminal de la v0.1.0.

#### Arquitectura

**Módulo de interfaz (`src/ui/`):**

- **`mod.rs`** ejecuta el bucle principal de GTK e intercambia solicitudes y
  respuestas con el agente mediante canales Tokio.
- **`authentication_dialog.rs`** construye el diálogo, gestiona la entrada de
  contraseña, emite señales de respuesta, incorpora el logotipo y carga
  `style.css` en la pantalla GTK.

**Integración con el agente:** el agente se ejecuta en un runtime Tokio en un
hilo de trabajo, mientras GTK se ejecuta en el hilo principal. Cada solicitud de
Polkit se envía a GTK y su respuesta se devuelve al agente. La terminal se usa
solo si GTK no puede iniciarse y la entrada estándar es una terminal.

Existe una opción experimental que conecta el agente Rust con un diálogo GTK4
en Python mediante PyGObject. El agente inicia un proceso Python e intercambia
JSON por tuberías privadas. El agente antiguo PyQt6 sigue separado. El diálogo
Python aún no se ha validado con una autenticación Polkit real.

#### Estado actual

- ✅ Estructura del módulo GTK4 creada
- ✅ Componente de diálogo de autenticación implementado
- ✅ Solicitud GTK integrada con el agente Polkit
- ✅ Alternativa de terminal cuando GTK no puede iniciarse
- ✅ Estilo GTK de BlackHill y logotipo incorporado
- ⏳ Prueba integral con Polkit en una sesión de escritorio real

El 2026-11-28 se verificaron la autorización exitosa y la cancelación desde el
diálogo Rust/GTK4 mediante una solicitud real `pkcheck` para
`org.freedesktop.policykit.exec`, sin ejecutar un programa privilegiado. Una
solicitud posterior tuvo éxito tras dos intentos fallidos. Una sesión simulada
verificó que el tercer fallo termina la autenticación sin un cuarto intento y
que el éxito en el tercero es aceptado. Queda sin verificar la cancelación
iniciada por Polkit, que tiene la limitación descrita más abajo. No se probó la
integración con Python frente a Polkit real.

Pruebas aisladas confirman que descartar la tarea Rust cierra la ventana GTK4
de Rust o Python, y omite la solicitud GTK4 de Rust si se canceló antes de
mostrarse. Esto no prueba la cancelación iniciada por Polkit.

Una prueba PAM aislada usó una configuración de servicio temporal y un contador
separado: después de tres fallos simulados se denegó una autenticación que
antes se permitía. El contador real de la cuenta no cambió. Esta prueba no
ejercitó Polkit ni su cancelación.

Otra comprobación en una sesión X11 activa confirmó que el agente Rust se
registra y se detiene correctamente. Un `pkcheck` sin interacción devolvió
`auth_admin` sin iniciar autenticación; no probó el diálogo ni la cancelación.

#### Próximos pasos

1. **Interfaz:** mejorar la gestión de respuestas e incorporar indicaciones de
   validación y un contador de intentos.
2. **Pruebas:** pruebas unitarias de la interfaz, pruebas de integración con
   Polkit y pruebas manuales con solicitudes reales.
3. **Pulido:** accesibilidad e internacionalización (i18n).
4. **Integración:** validar el agente Rust con la interfaz GTK4 en Python ante
   Polkit.

#### Dependencias

```toml
gtk4 = "0.8"
glib = "0.19"
gio = "0.19"
polkit = "0.19"
polkit-agent = "0.19"
```

#### Requisitos del sistema

Para GTK4 se necesita GTK 4.0 o posterior, GLib 2.68 o posterior y una sesión
X11 o Wayland. Para compilar el adaptador Polkit se necesitan las bibliotecas y
cabeceras de desarrollo de Polkit, incluido `polkit-agent-1`.

#### Alternativa de terminal

Si GTK no puede iniciarse, se registra el error y se usa la entrada de terminal
cuando la entrada estándar es una terminal. De lo contrario, el programa
termina con un error.

#### Notas de diseño

- **Interfaz:** estilo BlackHill basado en la paleta de la interfaz Python.
- **Seguridad:** el campo está configurado como entrada de contraseña.
- **Accesibilidad:** etiquetas y navegación mediante teclado.
- **Respuesta:** integración GTK asíncrona con Tokio.

#### Limitaciones conocidas

Una cancelación enviada por Polkit no puede interrumpir una solicitud en curso
en el backend predeterminado, porque `zbus-polkit-agent` serializa sus métodos. El botón
Cancelar del diálogo sí cancela la solicitud actual.
En una prueba real, interrumpir el auxiliar Polkit registró fallos PAM. Las
pruebas repetidas de cancelación pueden bloquear una cuenta según la política
del sistema.

- [polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
  describe cancelaciones registradas como fallos con el auxiliar activado por
  socket y `pam_faillock`. La [corrección propuesta](https://github.com/polkit-org/polkit/pull/719)
  está abierta y no cubre todos los módulos PAM bloqueados. No se ha verificado
  si el paquete local incluye un parche ni cómo se comporta el backend nativo;
  el informe no demuestra la causa de la prueba anterior.
- El backend nativo experimental admite una solicitud activa y hasta ocho
  pendientes en orden FIFO. Rechaza las adicionales; cancelar en la cola no
  inicia una sesión. Al cerrar, cancela las solicitudes activas y pendientes.
  El backend predeterminado no usa esta cola. Falta validarla con Polkit real.

#### Integración experimental con la API oficial de Polkit

La arquitectura prevista conserva el listener y la sesión Polkit en Rust y la
interfaz GTK4 en Python. `PolkitAgentListener` debe atender la cancelación y
completar cada solicitud una sola vez; `PolkitAgentSession` gestiona la
conversación de autenticación y su cancelación. PAM sigue formando parte del
sistema de autenticación cuando está configurado; el agente no debe modificar
su política.

El binding Rust del listener debe aceptar un icono nulo y propagar los errores
asíncronos. Los bindings `polkit-agent` 0.19 no permiten crear una subclase del
listener y la implementación de subclases de `polkit-agent-rs` 0.3.0 no maneja
correctamente esos casos. El adaptador experimental en `src/native_polkit.rs`
está conectado a `PolkitAgentSession` y al diálogo GTK4 de Python en
`src/agent/native.rs`; se selecciona con `BLACKHILL_POLKIT_BACKEND=native` y
`BLACKHILL_UI=python-gtk4`. Las pruebas simuladas cubren cancelación y resultados
tardíos; una prueba con un bus privado comprueba el registro y el rechazo de
una identidad no admitida. Falta validar la autenticación y cancelación ante
Polkit real. Véase la documentación oficial del
[listener](https://polkit.pages.freedesktop.org/polkit/PolkitAgentListener.html)
y de la [sesión](https://polkit.pages.freedesktop.org/polkit/PolkitAgentSession.html).

Primero deben probarse con sesiones simuladas la cancelación, las respuestas
tardías, los reintentos y los errores. Comprobar el comportamiento real de PAM
requiere un entorno aislado y autorización específica; la API oficial no
garantiza por sí sola que la cancelación evite registrar fallos PAM. El backend
actual y la interfaz anterior solo deben retirarse después de validar el
reemplazo y su instalación.

#### Comandos de prueba

```bash
# Comprobar compilación
cargo check

# Compilar binario de desarrollo
cargo build

# Ejecutar con Polkit
./target/debug/blackhill-authenticator-agent

# Probar el diálogo GTK con una pantalla virtual
xvfb-run -a cargo test ui::authentication_dialog::tests::prompt_visibility_and_response -- --ignored
xvfb-run -a cargo test ui::tests::python_gtk_prompt_returns_cancellation_to_rust -- --ignored
xvfb-run -a cargo test ui::tests::dropping_python_prompt_closes_its_window -- --ignored
xvfb-run -a cargo test ui::tests::cancellation_waits_for_python_window_to_close -- --ignored
xvfb-run -a cargo test agent::native::tests::polkit_cancellation_closes_python_dialog -- --ignored

# Probar el registro en un D-Bus privado sin Polkit ni PAM reales
cargo build
/usr/bin/python3 -m unittest discover -s tests -p test_native_registration.py -v

# Probar el diálogo GTK4 en Python con una pantalla virtual
xvfb-run -a /usr/bin/python3 -m unittest discover -s tests -p test_gtk_prompt.py -v

# Comprobar advertencias
cargo clippy --all-targets
```
