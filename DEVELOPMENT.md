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

Rust has no GTK4 dependencies or graphical implementation; `src/ui/mod.rs` is
only the process and JSON protocol bridge to the Python interface. GLib and GIO
remain Rust dependencies for the official Polkit API.
Future updates should keep this architecture simple and avoid unnecessary
modernization while allowing necessary fixes and security updates.

The official API uses the system's authentication stack, including PAM when
configured. The agent does not change PAM policy. Rust uses `/usr/bin/python3
-I`; the installed prompt is
`/usr/share/blackhill-authenticator-agent/gtk_prompt.py`. Development can
override this with the absolute `BLACKHILL_GTK_PROMPT` path.

### Validation and limitations

Real cancellation and incorrect-password behavior have **not** been validated
with the current native backend and Python dialog. Simulated sessions cover retries,
cancellation, late results and queue behavior. A private D-Bus test covers
registration, unsupported identities and SIGINT/SIGTERM shutdown without
starting PAM. GTK tests use Xvfb.

Additional simulated cases check cancellation at the retry prompt after a
failed attempt and at the second prompt of a multi-step session. They verify
that no further answer or retry is sent, but do not test PAM failure accounting.

On 2026-12-13, a disposable account in a separate graphical session on the
host used the staged release agent and a temporary Polkit `auth_self` test
action. The user reported that the agent registered and authorization was
granted. The journal showed a helper instance for the test account's UID, and
its `faillock` tally was empty both before and after the test. This was not an
isolated system; no PAM policy was changed. The report and helper activity do
not validate cancellation, wrong passwords, or other PAM configurations.

Interrupting the helper in an earlier real test recorded PAM failures and can
lock an account. An isolated PAM test with temporary configuration and a
separate counter confirmed that three failures can cause a lockout; it did not
test Polkit.

[polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
reports cancellation counted as a failure with a socket-activated helper and
`pam_faillock`. Its [proposed fix](https://github.com/polkit-org/polkit/pull/719)
is open and does not cover every blocked PAM module. The local package's patch
status and the current backend's real cancellation behavior are unverified; the report does
not prove the cause of the earlier test.

Do not change PAM policy to work around this or repeatedly test against a real
account. Further real authentication and cancellation tests should use a
separately isolated environment and require explicit approval.

On 2026-11-30, the installed Arch Polkit 128-1 socket helper was exercised in
an isolated user and mount namespace, with a synthetic account, shadow file,
copied `system-auth` stack and separate `pam_faillock` tally. The tally options
were redirected to the isolated directory and enabled for the synthetic UID 0.
Closing the helper's input without answering recorded one failure with the
original PAM control; a wrong password also recorded one. With the isolated
`pam_unix` control changed to `[success=1 authtok_err=die default=bad]`, the
cancel recorded none and a wrong password still recorded one. A correct
synthetic password passed PAM and reached the unavailable isolated D-Bus
authority; it did not complete a Polkit authorization.

This is evidence for a possible local PAM workaround, not a validated system
fix: it has not been tested with the real account, full desktop agent or
multi-factor modules. In particular, treating every `PAM_AUTHTOK_ERR` as
cancelled may affect other authentication errors or failure accounting. No
system PAM files or real account counters were modified. The preferred
long-term fix is in the Polkit helper; upstream's proposed fix is still open.

The proposed helper change from
[polkit-org/polkit#719](https://github.com/polkit-org/polkit/pull/719)
was also applied to Polkit 128 source and built separately for an isolated
test. With the original copied PAM stack, the patched helper recorded zero
failures when the first prompt was cancelled and one for a wrong password.
A synthetic two-prompt PAM module also recorded one failure when a wrong
first answer was followed by cancellation. A correct synthetic password
passed PAM but could not authorize because the isolated D-Bus authority was
absent. The unpatched installed helper recorded one failure on first-prompt
cancellation. This did not test a real desktop, account, full Polkit
authorization or blocked fingerprint module; no system package was replaced.

### Checks

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build
cargo build --release
/usr/bin/python3 -m unittest discover -s tests -p test_install.py -v
/usr/bin/python3 -m unittest discover -s tests -p test_native_registration.py -v
xvfb-run -a /usr/bin/python3 -m unittest discover -s tests -p test_gtk_prompt.py -v
xvfb-run -a cargo test ui::tests:: -- --ignored --test-threads=1
xvfb-run -a cargo test agent::native::tests::polkit_cancellation_closes_python_dialog -- --ignored
```

For a staged installation without changing system paths, build a release and
run `DESTDIR=/absolute/staging/path ./blackhill_auth/install.sh`. The staged
binary still needs `BLACKHILL_GTK_PROMPT` pointed at the staged prompt. The
installation tests check installed contents, permissions and relative-path
rejection. To test the staged release binary on the private bus, set
`BLACKHILL_TEST_AGENT_BINARY` to its absolute path when running
`test_native_registration.py`. To test the staged prompt subprocess under
Xvfb, set `BLACKHILL_GTK_PROMPT` to its absolute path when running
`test_gtk_prompt.py`. These checks do not start a system service or real PAM.

`desktop-file-validate` reports that the desktop entry's `OnlyShowIn=Qtile`
value is not registered in the desktop-entry specification. The entry retains
its existing Qtile behavior pending a verified compatibility decision.
The staged service has not been validated by systemd as an installed user
service.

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

Rust no tiene dependencias GTK4 ni implementa la interfaz gráfica;
`src/ui/mod.rs` solo conecta el proceso y el protocolo JSON con la interfaz
Python. GLib y GIO siguen siendo dependencias de Rust para la API oficial de
Polkit.
Las próximas actualizaciones deben mantener esta arquitectura sencilla y evitar
modernizaciones innecesarias, sin impedir correcciones ni actualizaciones de
seguridad necesarias.

La API oficial usa el sistema de autenticación, incluido PAM cuando está
configurado. El agente no cambia la política PAM. Rust usa `/usr/bin/python3
-I`; el diálogo instalado está en
`/usr/share/blackhill-authenticator-agent/gtk_prompt.py`. En desarrollo se
puede indicar una ruta absoluta con `BLACKHILL_GTK_PROMPT`.

### Validación y limitaciones

La cancelación real y el comportamiento ante contraseñas incorrectas **no se
han validado** con el backend nativo y el diálogo Python actuales. Las sesiones
simuladas cubren reintentos,
cancelación, resultados tardíos y la cola. Una prueba con D-Bus privado cubre
registro, identidades no admitidas y cierre con SIGINT/SIGTERM sin iniciar PAM.
Las pruebas GTK usan Xvfb.

Otros casos simulados comprueban la cancelación en el diálogo de reintento tras
un fallo y en la segunda pregunta de una sesión de varios pasos. Verifican que
no se envíen más respuestas ni se inicie otro intento, pero no prueban el
conteo de fallos PAM.

El 2026-12-13 se usó una cuenta desechable en una sesión gráfica separada del
anfitrión, con el agente release preparado y una acción Polkit temporal
`auth_self`. El usuario informó que el agente se registró y la autorización fue
concedida. El registro del sistema mostró una instancia del auxiliar para el
UID de la cuenta de prueba y su contador `faillock` estaba vacío antes y
después. El sistema no estaba aislado; no se modificó la política PAM. El
resultado informado y la actividad del auxiliar no validan la cancelación, las
contraseñas incorrectas ni otras configuraciones PAM.

En una prueba real anterior, interrumpir el auxiliar registró fallos PAM y
puede bloquear una cuenta. Una prueba PAM aislada con configuración temporal
y contador separado confirmó que tres fallos pueden bloquear; no probó Polkit.

[polkit-org/polkit#713](https://github.com/polkit-org/polkit/issues/713)
describe cancelaciones contabilizadas como fallos con el auxiliar activado por
socket y `pam_faillock`. La [corrección propuesta](https://github.com/polkit-org/polkit/pull/719)
sigue abierta y no cubre todos los módulos PAM bloqueados. No se ha verificado
el parche del paquete local ni la cancelación real del backend actual; el
informe no demuestra la causa de la prueba anterior.

No cambies la política PAM para evitarlo ni hagas pruebas repetidas con una
cuenta real. Las siguientes pruebas reales de autenticación y cancelación
deben usar un entorno aislado separado y requieren autorización específica.

El 2026-11-30 se probó el auxiliar por socket de Arch Polkit 128-1 en un espacio
aislado de usuario y montajes, con cuenta y archivo shadow ficticios, una copia
de `system-auth` y un contador `pam_faillock` separado. Las opciones del
contador se redirigieron al directorio aislado y se habilitaron para el UID 0
ficticio. Cerrar la entrada del auxiliar sin responder registró un fallo con
el control PAM original; una contraseña incorrecta también registró uno. Al
cambiar solo en la copia aislada el control de `pam_unix` a
`[success=1 authtok_err=die default=bad]`, cancelar no registró fallos y una
contraseña incorrecta siguió registrando uno. Una contraseña ficticia correcta
pasó PAM y llegó a la autoridad D-Bus aislada, que no estaba disponible; no
completó una autorización Polkit.

Esto demuestra una posible alternativa local de PAM, no una solución validada
para el sistema: no se probó con la cuenta real, el agente gráfico completo ni
módulos multifactor. En particular, tratar cualquier `PAM_AUTHTOK_ERR` como
cancelación podría afectar otros errores o el conteo de fallos. No se modificaron
archivos PAM del sistema ni contadores de cuentas reales. La solución preferida
a largo plazo está en el auxiliar de Polkit; la propuesta upstream sigue abierta.

También se aplicó el cambio del auxiliar propuesto en
[polkit-org/polkit#719](https://github.com/polkit-org/polkit/pull/719) al código
de Polkit 128 y se compiló por separado para una prueba aislada. Con la copia
original de PAM, el auxiliar parcheado registró cero fallos al cancelar la
primera pregunta y uno ante una contraseña incorrecta. Un módulo PAM ficticio
de dos preguntas registró un fallo si se introducía una respuesta incorrecta y
se cancelaba la segunda. Una contraseña ficticia correcta pasó PAM, pero no
pudo autorizar porque la autoridad D-Bus aislada no estaba disponible. El
auxiliar instalado sin parche registró un fallo al cancelar la primera pregunta.
No se probaron una sesión gráfica o cuenta reales, una autorización Polkit
completa ni un módulo de huellas bloqueado; no se reemplazó ningún paquete del
sistema.

### Comprobaciones

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build
cargo build --release
/usr/bin/python3 -m unittest discover -s tests -p test_install.py -v
/usr/bin/python3 -m unittest discover -s tests -p test_native_registration.py -v
xvfb-run -a /usr/bin/python3 -m unittest discover -s tests -p test_gtk_prompt.py -v
xvfb-run -a cargo test ui::tests:: -- --ignored --test-threads=1
xvfb-run -a cargo test agent::native::tests::polkit_cancellation_closes_python_dialog -- --ignored
```

Para preparar una instalación aislada sin modificar rutas del sistema, compila
la versión release y ejecuta
`DESTDIR=/ruta/absoluta/de/prueba ./blackhill_auth/install.sh`. El binario
preparado necesita `BLACKHILL_GTK_PROMPT` apuntando al diálogo preparado. Las
pruebas de instalación comprueban contenidos, permisos y rechazo de rutas
relativas. Para probar el binario release preparado en D-Bus privado, indica
su ruta absoluta en `BLACKHILL_TEST_AGENT_BINARY` al ejecutar
`test_native_registration.py`. Para probar el subproceso del diálogo preparado
en Xvfb, indica su ruta absoluta en `BLACKHILL_GTK_PROMPT` al ejecutar
`test_gtk_prompt.py`. Estas comprobaciones no inician un servicio del sistema
ni PAM real.

`desktop-file-validate` indica que el valor `OnlyShowIn=Qtile` del archivo de
escritorio no está registrado en la especificación. Se conserva el
comportamiento existente de Qtile hasta verificar una alternativa compatible.
El servicio preparado no se ha validado con systemd como servicio de usuario
instalado.
