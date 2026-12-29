# Changelog

[English](#english) | [Español](#español)

## English

All notable changes to this project will be documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and the project follows [Semantic Versioning](https://semver.org/).

## [Unreleased] - v0.3.0

### Added (v0.2.0)

- Simulated cancellation tests after a failed attempt and at the second prompt
  of a multi-step session. These tests do not start PAM.

### In Progress

- Real cancellation has been tested; PAM failure accounting after cancelling
  remains under investigation.

## [v0.2.0] - 2026-12-29

### Added

- Python/PyGObject GTK4 prompt with BlackHill branding and hidden password input
- Native Rust Polkit listener and session connected to Python/GTK4
- Official `PolkitAgentListener` and `PolkitAgentSession` integration,
  including cancellation and single completion of each request
- Private JSON pipes between the Rust agent and Python dialog
- Native backend queue: one active request and up to eight pending
  requests, with independent cancellation and explicit overflow rejection
- Up to three authentication attempts; cancelling a queued request does not
  start a PAM session
- SIGINT and SIGTERM shutdown for the native agent
- Development guide (DEVELOPMENT.md) for GTK4 integration
- Staged installation tests for file contents, permissions and destination paths
- The authentication input exposes the prompt as an accessibility label;
  keyboard cancellation is covered by a GTK integration test
- English and Spanish dialog text selected from system language preferences,
  with English fallback and unchanged Polkit messages
- GTK unit and integration tests for translation, keyboard input and responses
- Simulated tests for retries, cancellation, late results and queue behavior;
  private D-Bus tests for registration and shutdown

### Changed (v0.2.0)

- Rust handles the official Polkit connection and authentication sessions;
  Python/PyGObject implements the entire GTK4 graphical interface. This is the
  only execution path; package version is 0.2.0. Real Polkit/PAM authorization
  and cancellation testing was performed before release
- Keep the architecture simple, adding complexity only where reliable
  communication between Rust and Python requires it. Avoid modernization for its
  own sake while allowing necessary fixes and security updates
- The installer deploys the Rust binary, Python prompt and GTK4 assets
- Cargo and Python package versions updated to 0.2.0

### Removed (v0.2.0)

- Previous terminal, zbus and Python/PyQt6 execution paths

### Security (v0.2.0)

- Passwords are not written to logs; cancelling the dialog discards its input
- The agent does not modify Polkit or PAM policies

### In Progress (v0.2.0)

- A disposable-account test reported successful real authorization; helper
  activity was observed and its failure tally was empty before and after.
  Real cancellation was tested; wrong-password testing remains pending
- Safe cancellation remains unresolved: interrupting the helper in a real
  test recorded PAM failures and can trigger account lockout
- Upstream [polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
  reports a related cancellation failure; its proposed fix is still open and
  applicability to the local installation remains unverified
- Further real Polkit validation of the Python GTK4 prompt
- Desktop entry validation reports an unregistered `OnlyShowIn=Qtile` value;
  compatibility remains to be verified

### Planned (v0.2.0)

- Further accessibility testing with screen readers and keyboard navigation

### Proposed roadmap (v0.2.0)

- **0.3.0:** Investigate PAM cancellation and test failures and cancellation
  with a disposable account.
- **0.4.0:** Improve accessibility and validate with screen readers.
- **0.5.0:** Improve installation, uninstallation and desktop session integration.
- **0.6.0:** Expand tests for queues, unexpected shutdowns and communication errors.
- **0.7.0:** Improve translations and error messages.
- **0.8.0:** Test compatibility across distributions and desktop environments.
- **0.9.0:** Prepare a release candidate, fix issues and complete documentation.
- **1.0.0:** Release after authentication, cancellation, installation and
  recovery have been verified.

## [v0.1.0] - 2024-11-28 - Initial Release

### Added (v0.1.0)

- Initial Rust implementation of Polkit authentication agent
- Async runtime with Tokio for concurrent authentication handling
- D-Bus integration via zbus-polkit-agent
- Secure password input using rpassword (no echo, hidden input)
- Signal handling for graceful shutdown (Ctrl+C)
- Support for authentication retry (up to 3 attempts)
- Python implementation with PyQt6 UI
- SystemD service files for automatic startup
- Desktop file for Polkit integration

### Features (v0.1.0)

- Registers as Polkit authentication agent on D-Bus
- Receives and processes authentication requests
- Initiates secure Polkit sessions
- Handles multiple identity support
- Proper error handling and reporting
- Dialog cancellation (Polkit-initiated cancellation remains limited)

### Security (v0.1.0)

- Passwords are not logged or echoed to terminal

### Known Limitations (v0.1.0)

- The Rust agent used a terminal interface; a separate Python/PyQt6 interface
  was also available
- No configuration file support
- No authentication caching
- Single threaded Polkit response handling (async internally)

## [v0.0.1] - 2024-11-24 - Project Initialize

### Added (v0.0.1)

- Project structure setup
- Initial Cargo configuration
- Python prototype implementation
- Asset files (BlackHill.png, style.qss)
- Installation script

---

## Format Guide

### Added (format guide)

For new features.

### Changed (format guide)

For changes in existing functionality.

### Deprecated (format guide)

For functionality that will soon be removed.

### Removed (format guide)

For functionality that has been removed.

### Fixed (format guide)

For bug fixes.

### Security (format guide)

For security changes.

## Español

Todos los cambios notables en este proyecto serán documentados en este archivo.

El formato está basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.0.0/),
y este proyecto sigue [Semantic Versioning](https://semver.org/lang/es/).

### [Sin publicar] - v0.3.0

#### Añadido (v0.3.0)

- Pruebas simuladas de cancelación tras un intento fallido y en la segunda
  pregunta de una sesión de varios pasos. Estas pruebas no inician PAM.

#### En progreso (v0.3.0)

- La cancelación real ya se probó; el conteo de fallos PAM después de cancelar
  sigue bajo investigación.

### Lanzamiento [v0.2.0] - 2026-12-29

#### Añadido (v0.2.0)

- Diálogo GTK4 Python/PyGObject con estilo BlackHill y contraseña oculta.
- Listener y sesión Polkit nativos en Rust conectados a Python/GTK4.
- Integración de las API oficiales `PolkitAgentListener` y
  `PolkitAgentSession`, con cancelación y finalización única por solicitud.
- Comunicación JSON por tuberías privadas entre el agente Rust y el diálogo Python.
- Cola del backend nativo: una solicitud activa y hasta ocho
  pendientes, con cancelación independiente y rechazo explícito al llenarse.
- Hasta tres intentos de autenticación; cancelar una solicitud en cola no
  inicia una sesión PAM.
- Cierre del agente nativo con SIGINT y SIGTERM.
- Guía de desarrollo para la integración GTK4 (`DEVELOPMENT.md`).
- Pruebas de instalación preparada para contenidos, permisos y rutas de destino.
- El campo de autenticación expone la pregunta como etiqueta de accesibilidad;
  una prueba de integración GTK comprueba la cancelación con teclado.
- Textos del diálogo en español e inglés según el idioma del sistema, con
  inglés como alternativa y mensajes de Polkit sin modificar.
- Pruebas unitarias y de integración GTK para traducción, teclado y respuestas.
- Pruebas simuladas de reintentos, cancelación, resultados tardíos y cola;
  pruebas de registro y cierre con D-Bus privado.

#### Cambiado (v0.2.0)

- Rust gestiona la conexión con la API oficial de Polkit y las sesiones de
  autenticación; Python/PyGObject implementa toda la interfaz gráfica GTK4.
  Es la única ruta de ejecución; el paquete es 0.2.0. Antes de publicar se
  probaron la autorización y la cancelación reales de Polkit/PAM.
- Mantener sencilla la arquitectura y añadir complejidad solo donde sea
  necesaria para una comunicación fiable entre Rust y Python. Evitar
  modernizaciones innecesarias, sin impedir correcciones ni actualizaciones
  de seguridad.
- El instalador copia el binario Rust, el diálogo Python y los recursos GTK4.
- Versiones de Cargo y del paquete Python actualizadas a 0.2.0.

#### Eliminado (v0.2.0)

- Rutas anteriores de terminal, zbus y Python/PyQt6.

#### Seguridad (v0.2.0)

- Las contraseñas no se escriben en los registros; cancelar el diálogo descarta
  el texto introducido.
- El agente no modifica las políticas de Polkit ni PAM.

#### En progreso en la versión 0.2.0

- Una prueba con cuenta desechable informó de autorización real exitosa y se
  observó actividad del auxiliar; el contador de fallos estaba vacío antes y
  después. La cancelación real también se probó; falta probar la contraseña
  incorrecta.
- La cancelación segura sigue pendiente: interrumpir el auxiliar en una prueba
  real registró fallos PAM y puede provocar un bloqueo de la cuenta.
- [polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
  describe un fallo relacionado; su corrección propuesta sigue abierta y no se
  ha verificado si afecta a la instalación local.
- Más validación del diálogo GTK4 en Python frente a Polkit real.
- El validador del archivo de escritorio informa de que `OnlyShowIn=Qtile` no
  está registrado; queda por comprobar su compatibilidad.

#### Planeado (v0.2.0)

- Más pruebas de accesibilidad con teclado y lectores de pantalla.

#### Hoja de ruta propuesta (v0.2.0)

- **0.3.0:** Investigar la cancelación PAM y probar errores y cancelaciones con
  una cuenta desechable.
- **0.4.0:** Mejorar la accesibilidad y validar con lectores de pantalla.
- **0.5.0:** Mejorar la instalación, desinstalación e integración con sesiones gráficas.
- **0.6.0:** Ampliar las pruebas de colas, cierres inesperados y errores de comunicación.
- **0.7.0:** Mejorar las traducciones y los mensajes de error.
- **0.8.0:** Probar la compatibilidad con distintas distribuciones y escritorios.
- **0.9.0:** Preparar una versión candidata, corregir fallos y completar la documentación.
- **1.0.0:** Publicar tras verificar la autenticación, cancelación, instalación
  y recuperación.

### [v0.1.0] - 2024-11-28 - Lanzamiento inicial

#### Añadido (v0.1.0)

- Implementación inicial del agente Polkit en Rust.
- Runtime asíncrono Tokio para gestionar autenticaciones.
- Integración D-Bus mediante `zbus-polkit-agent`.
- Entrada de contraseña oculta mediante `rpassword`.
- Manejo de señales para cerrar con Ctrl+C.
- Hasta tres intentos de autenticación.
- Implementación Python con interfaz PyQt6.
- Archivos de servicio systemd y archivo de escritorio.

#### Funcionalidades (v0.1.0)

- Registro como agente de autenticación Polkit en D-Bus.
- Recepción y procesamiento de solicitudes de autenticación.
- Inicio de sesiones Polkit.
- Soporte para múltiples identidades.
- Gestión y notificación de errores.
- Cancelación desde el diálogo; la cancelación iniciada por Polkit sigue limitada.

#### Seguridad (v0.1.0)

- Las contraseñas no se registran ni se muestran en la terminal.

#### Limitaciones conocidas (v0.1.0)

- El agente Rust usaba una interfaz de terminal; también existía una interfaz
  separada en Python/PyQt6.
- Sin archivo de configuración ni caché de autenticación.
- Procesamiento de respuestas Polkit en un solo hilo, con funcionamiento interno asíncrono.

### [v0.0.1] - 2024-11-24 - Inicio del proyecto

#### Añadido (v0.0.1)

- Estructura del proyecto y configuración inicial de Cargo.
- Prototipo en Python.
- Recursos `BlackHill.png` y `style.qss`.
- Script de instalación.

### Guía del formato

- **Añadido (Added):** funcionalidades nuevas.
- **Cambiado (Changed):** cambios en funcionalidades existentes.
- **Obsoleto (Deprecated):** funcionalidades que se eliminarán próximamente.
- **Eliminado (Removed):** funcionalidades eliminadas.
- **Corregido (Fixed):** correcciones de errores.
- **Seguridad (Security):** cambios de seguridad.
