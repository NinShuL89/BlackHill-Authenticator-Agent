use std::{path::PathBuf, process::Stdio};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::oneshot;

#[derive(serde::Serialize)]
pub struct Prompt {
    pub action: String,
    pub message: String,
    pub user: String,
    pub prompt: String,
    pub echo_on: bool,
    pub notice: String,
}

pub(crate) fn prompt_path() -> PathBuf {
    std::env::var_os("BLACKHILL_GTK_PROMPT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/share/blackhill-authenticator-agent/gtk_prompt.py"))
}

pub(crate) async fn python_prompt_cancellable(
    prompt: Prompt,
    cancellation: Option<oneshot::Receiver<()>>,
) -> Result<Option<String>, String> {
    let script = prompt_path();
    if !script.is_absolute() {
        return Err("BLACKHILL_GTK_PROMPT must be an absolute path".into());
    }
    python_prompt_at_with_cancellation(prompt, &script, cancellation).await
}

#[cfg(test)]
pub(crate) async fn python_prompt_at(
    prompt: Prompt,
    script: &std::path::Path,
) -> Result<Option<String>, String> {
    python_prompt_at_with_cancellation(prompt, script, None).await
}

pub(crate) async fn python_prompt_at_with_cancellation(
    prompt: Prompt,
    script: &std::path::Path,
    mut cancellation: Option<oneshot::Receiver<()>>,
) -> Result<Option<String>, String> {
    let payload = serde_json::to_vec(&prompt).map_err(|error| error.to_string())?;
    let mut child = tokio::process::Command::new("/usr/bin/python3")
        .arg("-I")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| format!("Failed to start Python GTK interface: {error}"))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or("Python interface stdin unavailable")?;
    let written = {
        let write = async {
            stdin.write_all(&payload).await?;
            stdin.shutdown().await
        };
        tokio::pin!(write);
        if let Some(cancellation) = cancellation.as_mut() {
            tokio::select! {
                result = &mut write => Some(result),
                _ = cancellation => None,
            }
        } else {
            Some(write.await)
        }
    };
    let Some(written) = written else {
        stop_python(&mut child).await?;
        return Ok(None);
    };
    written.map_err(|error| error.to_string())?;
    drop(stdin);
    let mut stdout = child
        .stdout
        .take()
        .ok_or("Python interface stdout unavailable")?;
    let mut output = Vec::new();
    let result = {
        let wait = async {
            tokio::try_join!(child.wait(), stdout.read_to_end(&mut output))
                .map(|(status, _)| status)
        };
        tokio::pin!(wait);
        if let Some(cancellation) = cancellation.as_mut() {
            tokio::select! {
                result = &mut wait => Some(result),
                _ = cancellation => None,
            }
        } else {
            Some(wait.await)
        }
    };
    let Some(status) = result else {
        stop_python(&mut child).await?;
        return Ok(None);
    };
    let status = status.map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(format!("Python GTK interface failed: {status}"));
    }
    serde_json::from_slice(&output)
        .map_err(|error| format!("Invalid response from Python GTK interface: {error}"))
}

async fn stop_python(child: &mut tokio::process::Child) -> Result<(), String> {
    if child
        .try_wait()
        .map_err(|error| error.to_string())?
        .is_none()
    {
        child
            .kill()
            .await
            .map_err(|error| format!("Failed to stop Python GTK interface: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires an X11 display, xwininfo and libXtst"]
    async fn python_gtk_prompt_returns_cancellation_to_rust() {
        let controller = r#"
import ctypes, ctypes.util, os, re, subprocess, time
x = ctypes.CDLL(ctypes.util.find_library("X11"))
t = ctypes.CDLL(ctypes.util.find_library("Xtst"))
x.XOpenDisplay.argtypes = [ctypes.c_char_p]
x.XOpenDisplay.restype = ctypes.c_void_p
x.XSetInputFocus.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_ulong]
x.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
x.XKeysymToKeycode.restype = ctypes.c_ubyte
x.XFlush.argtypes = [ctypes.c_void_p]
t.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
d = x.XOpenDisplay(os.environ["DISPLAY"].encode())
assert d
for _ in range(100):
    s = subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
    m = re.search(r'(0x[0-9a-f]+) "(?:BlackHill Authentication|Autenticación de BlackHill)"', s)
    if m:
        info = subprocess.check_output(["xwininfo", "-id", m.group(1)], text=True)
        if "Map State: IsViewable" not in info:
            time.sleep(0.05)
            continue
        x.XSetInputFocus(d, int(m.group(1), 16), 1, 0)
        k = x.XKeysymToKeycode(d, 0xff1b)
        t.XTestFakeKeyEvent(d, k, 1, 0)
        t.XTestFakeKeyEvent(d, k, 0, 0)
        x.XFlush(d)
        break
    time.sleep(0.05)
else:
    raise SystemExit("GTK dialog not found")
"#;
        let mut driver = tokio::process::Command::new("/usr/bin/python3")
            .args(["-I", "-c", controller])
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let prompt = Prompt {
            action: "test.action".into(),
            message: "Test authentication".into(),
            user: "test-user".into(),
            prompt: "Password:".into(),
            echo_on: false,
            notice: String::new(),
        };
        let script =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("blackhill_auth/gtk_prompt.py");
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            python_prompt_at(prompt, &script),
        )
        .await
        .expect("Python GTK prompt timed out");
        assert!(driver.wait().await.unwrap().success());
        assert_eq!(result, Ok(None));
    }

    #[tokio::test]
    #[ignore = "requires an X11 display and xwininfo"]
    async fn dropping_python_prompt_closes_its_window() {
        async fn window_visible() -> bool {
            let output = tokio::process::Command::new("xwininfo")
                .args(["-root", "-tree"])
                .output()
                .await
                .expect("could not run xwininfo");
            assert!(output.status.success(), "xwininfo failed");
            let windows = String::from_utf8_lossy(&output.stdout);
            windows.contains("\"BlackHill Authentication\"")
                || windows.contains("\"Autenticación de BlackHill\"")
        }

        let script =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("blackhill_auth/gtk_prompt.py");
        let prompt = Prompt {
            action: "test.action".into(),
            message: "Test authentication".into(),
            user: "test-user".into(),
            prompt: "Password:".into(),
            echo_on: false,
            notice: String::new(),
        };
        let task = tokio::spawn(async move { python_prompt_at(prompt, &script).await });
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            while !window_visible().await {
                assert!(
                    !task.is_finished(),
                    "Python prompt exited before displaying a window"
                );
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("Python prompt did not display a window");

        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            while window_visible().await {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("Python prompt window remained after cancellation");
    }

    #[tokio::test]
    #[ignore = "requires an X11 display and xwininfo"]
    async fn cancellation_waits_for_python_window_to_close() {
        let script =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("blackhill_auth/gtk_prompt.py");
        let prompt = Prompt {
            action: "test.action".into(),
            message: "Test authentication".into(),
            user: "test-user".into(),
            prompt: "Password:".into(),
            echo_on: false,
            notice: String::new(),
        };
        let (cancel, cancellation) = oneshot::channel();
        let task = tokio::spawn(async move {
            python_prompt_at_with_cancellation(prompt, &script, Some(cancellation)).await
        });
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            loop {
                let output = tokio::process::Command::new("xwininfo")
                    .args(["-root", "-tree"])
                    .output()
                    .await
                    .expect("could not run xwininfo");
                assert!(output.status.success());
                let windows = String::from_utf8_lossy(&output.stdout);
                if windows.contains("\"BlackHill Authentication\"")
                    || windows.contains("\"Autenticación de BlackHill\"")
                {
                    break;
                }
                assert!(!task.is_finished(), "Python prompt exited before display");
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("Python prompt did not display a window");
        cancel.send(()).unwrap();
        assert_eq!(
            tokio::time::timeout(std::time::Duration::from_secs(10), task)
                .await
                .expect("Python prompt did not terminate")
                .unwrap(),
            Ok(None)
        );
        let output = tokio::process::Command::new("xwininfo")
            .args(["-root", "-tree"])
            .output()
            .await
            .expect("could not run xwininfo");
        assert!(output.status.success());
        let windows = String::from_utf8_lossy(&output.stdout);
        assert!(!windows.contains("\"BlackHill Authentication\""));
        assert!(!windows.contains("\"Autenticación de BlackHill\""));
    }
}
