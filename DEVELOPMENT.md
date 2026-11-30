# Development Guide / Guía de desarrollo

[English](#english) | [Español](#español)

## English

### Architecture

- `src/native_polkit.rs` adapts the official `PolkitAgentListener` API to Rust.
  It completes each request once and supports nullable icons and errors.
- `src/agent/native.rs` registers the agent and runs `PolkitAgentSession`.
  One request is active at a time; up to eight wait in FIFO order. Cancellation
  while queued does not start a PAM session. The agent allows three attempts.
- `src/ui/mod.rs` starts the Python prompt and exchanges JSON over private
  stdin/stdout pipes. It waits for the prompt process to stop on cancellation.
- `blackhill_auth/gtk_prompt.py` owns the GTK4 interface and loads its CSS and
  logo from `blackhill_auth/assets/`.

The official API uses the system's authentication stack, including PAM when
configured. The agent does not change PAM policy. Rust uses `/usr/bin/python3
-I`; the installed prompt is
`/usr/share/blackhill-authenticator-agent/gtk_prompt.py`. Development can
override this with the absolute `BLACKHILL_GTK_PROMPT` path.

### Validation and limitations

The native backend and Python dialog have **not** been validated with real
Polkit authentication or cancellation. Simulated sessions cover retries,
cancellation, late results and queue behavior. A private D-Bus test covers
registration, unsupported identities and SIGINT/SIGTERM shutdown without
starting PAM. GTK tests use Xvfb.

On 2026-11-28, the now-retired Rust/GTK4 backend was tested in a real session:
successful authorization, dialog cancellation and success after two failures
were observed. This does not validate the current implementation. Interrupting
the helper in another real test recorded PAM failures and can lock an account.
An isolated PAM test with temporary configuration and a separate counter
confirmed that three failures can cause a lockout; it did not test Polkit.

[polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
reports cancellation counted as a failure with a socket-activated helper and
`pam_faillock`. Its [proposed fix](https://github.com/polkit-org/polkit/pull/719)
is open and does not cover every blocked PAM module. The local package's patch
status and the current backend's real behavior are unverified; the report does
not prove the cause of the earlier test.

Do not change PAM policy to work around this or repeatedly test against a real
account. Real authentication and cancellation tests require a separately
isolated environment and explicit approval.

### Checks

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build
/usr/bin/python3 -m unittest discover -s tests -p test_native_registration.py -v
xvfb-run -a /usr/bin/python3 -m unittest discover -s tests -p test_gtk_prompt.py -v
xvfb-run -a cargo test ui::tests:: -- --ignored --test-threads=1
xvfb-run -a cargo test agent::native::tests::polkit_cancellation_closes_python_dialog -- --ignored
```

For a staged installation without changing system paths, build a release and
run `DESTDIR=/absolute/staging/path ./blackhill_auth/install.sh`. The staged
binary still needs `BLACKHILL_GTK_PROMPT` pointed at the staged prompt.

## Español

### Arquitectura

- `src/native_polkit.rs` adapta la API oficial `PolkitAgentListener` a Rust.
  Completa cada solicitud una sola vez y admite iconos nulos y errores.
- `src/agent/native.rs` registra el agente y ejecuta `PolkitAgentSession`.
  Atiende una solicitud a la vez y hasta ocho en espera FIFO. Cancelar en la
  cola no inicia una sesión PAM. El agente permite tres intentos.
- `src/ui/mod.rs` inicia el diálogo Python e intercambia JSON por tuberías
  privadas de entrada y salida. Al cancelar, espera a que el proceso termine.
- `blackhill_auth/gtk_prompt.py` implementa la interfaz GTK4 y carga el CSS y
  el logotipo desde `blackhill_auth/assets/`.

La API oficial usa el sistema de autenticación, incluido PAM cuando está
configurado. El agente no cambia la política PAM. Rust usa `/usr/bin/python3
-I`; el diálogo instalado está en
`/usr/share/blackhill-authenticator-agent/gtk_prompt.py`. En desarrollo se
puede indicar una ruta absoluta con `BLACKHILL_GTK_PROMPT`.

### Validación y limitaciones

El backend nativo y el diálogo Python **no se han validado con autenticación ni
cancelación reales de Polkit**. Las sesiones simuladas cubren reintentos,
cancelación, resultados tardíos y la cola. Una prueba con D-Bus privado cubre
registro, identidades no admitidas y cierre con SIGINT/SIGTERM sin iniciar PAM.
Las pruebas GTK usan Xvfb.

El 2026-11-28 se probó en una sesión real el backend Rust/GTK4 ya retirado:
se observaron autorización exitosa, cancelación desde el diálogo y éxito tras
dos fallos. Esto no valida la implementación actual. En otra prueba real,
interrumpir el auxiliar registró fallos PAM y puede bloquear una cuenta. Una
prueba PAM aislada con configuración temporal y contador separado confirmó que
tres fallos pueden bloquear; no probó Polkit.

[polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
describe cancelaciones contabilizadas como fallos con el auxiliar activado por
socket y `pam_faillock`. La [corrección propuesta](https://github.com/polkit-org/polkit/pull/719)
sigue abierta y no cubre todos los módulos PAM bloqueados. No se ha verificado
el parche del paquete local ni el comportamiento real del backend actual; el
informe no demuestra la causa de la prueba anterior.

No cambies la política PAM para evitarlo ni hagas pruebas repetidas con una
cuenta real. Las pruebas reales de autenticación y cancelación requieren un
entorno aislado separado y autorización específica.

### Comprobaciones

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build
/usr/bin/python3 -m unittest discover -s tests -p test_native_registration.py -v
xvfb-run -a /usr/bin/python3 -m unittest discover -s tests -p test_gtk_prompt.py -v
xvfb-run -a cargo test ui::tests:: -- --ignored --test-threads=1
xvfb-run -a cargo test agent::native::tests::polkit_cancellation_closes_python_dialog -- --ignored
```

Para preparar una instalación aislada sin modificar rutas del sistema, compila
la versión release y ejecuta
`DESTDIR=/ruta/absoluta/de/prueba ./blackhill_auth/install.sh`. El binario
preparado necesita `BLACKHILL_GTK_PROMPT` apuntando al diálogo preparado.
