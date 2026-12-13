# Changelog

[English](#english) | [Español](#español)

## English

All notable changes to this project will be documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and the project follows [Semantic Versioning](https://semver.org/).

## [Unreleased] - v0.2.0

### Added
- Python/PyGObject GTK4 prompt with BlackHill branding and hidden password input
- Native Rust Polkit listener and session connected to Python/GTK4
- Native backend queue: one active request and up to eight pending
  requests, with independent cancellation and explicit overflow rejection
- SIGINT and SIGTERM shutdown for the native agent
- Development guide (DEVELOPMENT.md) for GTK4 integration
- Staged installation tests for file contents, permissions and destination paths

### Changed
- Rust handles the official Polkit connection and authentication sessions;
  Python/PyGObject implements the entire GTK4 graphical interface. This is the
  only execution path; package version remains 0.1.0 and real Polkit/PAM
  validation is outstanding
- Future updates should preserve this simple architecture and avoid
  modernization for its own sake, while allowing necessary fixes and security
  updates
- The installer deploys the Rust binary, Python prompt and GTK4 assets

### Removed
- Previous terminal, zbus and Python/PyQt6 execution paths

### In Progress
- Real-session Polkit validation of the current architecture
- Polkit-initiated cancellation in the native backend tested with simulated sessions;
  real Polkit and PAM validation remains outstanding
- Safe cancellation remains unresolved: interrupting the helper in a real
  test recorded PAM failures and can trigger account lockout
- Upstream [polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
  reports a related cancellation failure; its proposed fix is still open and
  applicability to the local installation remains unverified
- Real Polkit validation of the Python GTK4 prompt
- Desktop entry validation reports an unregistered `OnlyShowIn=Qtile` value;
  compatibility remains to be verified

### Planned
- Accessibility features (keyboard navigation, screen readers)
- Internationalization (i18n) support
- UI unit and integration tests

## [v0.1.0] - 2024-11-28 - Initial Release

### Added
- Initial Rust implementation of Polkit authentication agent
- Async runtime with Tokio for concurrent authentication handling
- D-Bus integration via zbus-polkit-agent
- Secure password input using rpassword (no echo, hidden input)
- Signal handling for graceful shutdown (Ctrl+C)
- Support for authentication retry (up to 3 attempts)
- Python implementation with PyQt6 UI
- SystemD service files for automatic startup
- Desktop file for Polkit integration

### Features
- Registers as Polkit authentication agent on D-Bus
- Receives and processes authentication requests
- Initiates secure Polkit sessions
- Handles multiple identity support
- Proper error handling and reporting
- Dialog cancellation (Polkit-initiated cancellation remains limited)

### Security
- Passwords are not logged or echoed to terminal

### Known Limitations
- Terminal-based UI only (GTK4 coming in v0.2.0)
- No configuration file support
- No authentication caching
- Single threaded Polkit response handling (async internally)

## [v0.0.1] - 2024-11-24 - Project Initialize

### Added
- Project structure setup
- Initial Cargo configuration
- Python prototype implementation
- Asset files (BlackHill.png, style.qss)
- Installation script

---

## Format Guide

### Added
For new features.

### Changed
For changes in existing functionality.

### Deprecated
For functionality that will soon be removed.

### Removed
For functionality that has been removed.

### Fixed
For bug fixes.

### Security
For security changes.

## Español

Todos los cambios notables en este proyecto serán documentados en este archivo.

El formato está basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.0.0/),
y este proyecto sigue [Semantic Versioning](https://semver.org/lang/es/).

### [Sin publicar] - v0.2.0

#### Añadido
- Diálogo GTK4 Python/PyGObject con estilo BlackHill y contraseña oculta.
- Listener y sesión Polkit nativos en Rust conectados a Python/GTK4.
- Cola del backend nativo: una solicitud activa y hasta ocho
  pendientes, con cancelación independiente y rechazo explícito al llenarse.
- Cierre del agente nativo con SIGINT y SIGTERM.
- Guía de desarrollo para la integración GTK4 (`DEVELOPMENT.md`).
- Pruebas de instalación preparada para contenidos, permisos y rutas de destino.

#### Cambiado
- Rust gestiona la conexión con la API oficial de Polkit y las sesiones de
  autenticación; Python/PyGObject implementa toda la interfaz gráfica GTK4.
  Es la única ruta de ejecución; el paquete sigue en 0.1.0 y falta la
  validación real de Polkit/PAM.
- Las próximas actualizaciones deben conservar esta arquitectura sencilla y
  evitar modernizaciones innecesarias, sin impedir correcciones ni
  actualizaciones de seguridad necesarias.
- El instalador copia el binario Rust, el diálogo Python y los recursos GTK4.

#### Eliminado
- Rutas anteriores de terminal, zbus y Python/PyQt6.

#### En progreso
- Validación con Polkit en sesión real de la arquitectura actual.
- Cancelación iniciada por Polkit probada con sesiones simuladas en el backend
  nativo; falta validarla con Polkit y PAM reales.
- La cancelación segura sigue pendiente: interrumpir el auxiliar en una prueba
  real registró fallos PAM y puede provocar un bloqueo de la cuenta.
- [polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
  describe un fallo relacionado; su corrección propuesta sigue abierta y no se
  ha verificado si afecta a la instalación local.
- Validación del diálogo GTK4 en Python frente a Polkit real.
- El validador del archivo de escritorio informa de que `OnlyShowIn=Qtile` no
  está registrado; queda por comprobar su compatibilidad.

#### Planeado
- Accesibilidad: navegación por teclado y lectores de pantalla.
- Internacionalización (i18n).
- Pruebas unitarias y de integración de la interfaz.

### [v0.1.0] - 2024-11-28 - Lanzamiento inicial

#### Añadido
- Implementación inicial del agente Polkit en Rust.
- Runtime asíncrono Tokio para gestionar autenticaciones.
- Integración D-Bus mediante `zbus-polkit-agent`.
- Entrada de contraseña oculta mediante `rpassword`.
- Manejo de señales para cerrar con Ctrl+C.
- Hasta tres intentos de autenticación.
- Implementación Python con interfaz PyQt6.
- Archivos de servicio systemd y archivo de escritorio.

#### Funcionalidades
- Registro como agente de autenticación Polkit en D-Bus.
- Recepción y procesamiento de solicitudes de autenticación.
- Inicio de sesiones Polkit.
- Soporte para múltiples identidades.
- Gestión y notificación de errores.
- Cancelación desde el diálogo; la cancelación iniciada por Polkit sigue limitada.

#### Seguridad
- Las contraseñas no se registran ni se muestran en la terminal.

#### Limitaciones conocidas
- Interfaz solo de terminal en Rust (GTK4 en v0.2.0).
- Sin archivo de configuración ni caché de autenticación.
- Procesamiento de respuestas Polkit en un solo hilo, con funcionamiento interno asíncrono.

### [v0.0.1] - 2024-11-24 - Inicio del proyecto

#### Añadido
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
