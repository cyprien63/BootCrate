//! Process execution with live stdout/stderr forwarding and privilege
//! elevation (UAC on Windows, pkexec/sudo on Linux).

use crate::core::events::{Bus, LogLevel};
use crate::core::util::{is_root, which};
use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

#[derive(Clone, Debug, Default)]
pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub elevated: bool,
    pub cwd: Option<PathBuf>,
    pub env: Vec<(String, String)>,
}

impl CommandSpec {
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            ..Default::default()
        }
    }

    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    pub fn elevated(mut self, elevated: bool) -> Self {
        self.elevated = elevated;
        self
    }

    pub fn cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    pub fn display(&self) -> String {
        let mut out = quote_arg(&self.program);
        for arg in &self.args {
            out.push(' ');
            out.push_str(&quote_arg(arg));
        }
        if self.elevated {
            out.push_str("  [élévation]");
        }
        out
    }
}

fn quote_arg(arg: &str) -> String {
    if arg.is_empty() {
        return "\"\"".into();
    }
    if arg
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':' | '=' | '+'))
    {
        arg.to_string()
    } else {
        format!("\"{}\"", arg.replace('"', "\\\""))
    }
}

/// Build the real command line, wrapping it for elevation when requested.
fn build_command(spec: &CommandSpec) -> Result<Command> {
    #[cfg(target_os = "windows")]
    {
        if spec.elevated {
            let mut script =
                String::from("$ErrorActionPreference='Stop'; $p = Start-Process -FilePath ");
            script.push_str(&ps_quote(&spec.program));
            script.push_str(" -ArgumentList @(");
            for (i, arg) in spec.args.iter().enumerate() {
                if i > 0 {
                    script.push(',');
                }
                script.push_str(&ps_quote(arg));
            }
            script.push_str(") -Verb RunAs -Wait -PassThru");
            if let Some(cwd) = &spec.cwd {
                if !cwd.as_os_str().is_empty() {
                    script.push_str(" -WorkingDirectory ");
                    script.push_str(&ps_quote(&cwd.to_string_lossy()));
                }
            }
            script.push_str("; exit $p.ExitCode");
            let mut cmd = Command::new("powershell");
            cmd.args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ]);
            return Ok(cmd);
        }
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args);
        return Ok(cmd);
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if spec.elevated && !is_root() {
            if let Some(pkexec) = which("pkexec") {
                let mut cmd = Command::new(pkexec);
                cmd.arg(&spec.program).args(&spec.args);
                return Ok(cmd);
            }
            if let Some(sudo) = which("sudo") {
                let mut cmd = Command::new(sudo);
                cmd.arg("--").arg(&spec.program).args(&spec.args);
                return Ok(cmd);
            }
            bail!(
                "élévation demandée mais ni pkexec ni sudo n'est disponible. \
                 Installez policykit-1 ou lancez BootCrate avec les droits adaptés."
            );
        }
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args);
        return Ok(cmd);
    }

    #[allow(unreachable_code)]
    {
        let _ = spec;
        bail!("plateforme non supportée pour l'exécution de commandes")
    }
}

#[cfg(target_os = "windows")]
fn ps_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn pump<R: Read + Send + 'static>(
    reader: R,
    bus: Bus,
    source: String,
    level: LogLevel,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut reader = BufReader::new(reader);
        let mut line = Vec::new();
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) => break,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&line);
                    let text = text.trim_end_matches(['\r', '\n']);
                    if !text.trim().is_empty() {
                        bus.log(source.clone(), level, text.to_string());
                    }
                }
                Err(_) => break,
            }
        }
    })
}

/// Run a command and stream its output to the UI. Returns the exit code.
pub fn run(spec: &CommandSpec, bus: &Bus, source: &str) -> Result<i32> {
    bus.command(source, format!("$ {}", spec.display()));
    let mut cmd = build_command(spec)?;
    if let Some(cwd) = &spec.cwd {
        if !cwd.as_os_str().is_empty() {
            cmd.current_dir(cwd);
        }
    }
    for (key, value) in &spec.env {
        cmd.env(key, value);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW for helper processes. Installers launched through
        // UAC manage their own windows.
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd
        .spawn()
        .with_context(|| format!("lancement de {}", spec.program))?;
    let stdout = child
        .stdout
        .take()
        .context("stdout du processus indisponible")?;
    let stderr = child
        .stderr
        .take()
        .context("stderr du processus indisponible")?;
    let t_out = pump(stdout, bus.clone(), source.to_string(), LogLevel::Info);
    let t_err = pump(stderr, bus.clone(), source.to_string(), LogLevel::Warn);
    let status = child.wait().context("attente du processus")?;
    let _ = t_out.join();
    let _ = t_err.join();
    let code = status.code().unwrap_or(-1);
    if status.success() {
        bus.log(
            source,
            LogLevel::Success,
            format!("↳ {} terminé (code 0)", spec.program),
        );
    } else {
        bus.log(
            source,
            LogLevel::Error,
            format!("↳ {} a échoué (code {code})", spec.program),
        );
    }
    Ok(code)
}

pub fn run_checked(spec: &CommandSpec, bus: &Bus, source: &str) -> Result<()> {
    let code = run(spec, bus, source)?;
    if code != 0 {
        bail!("{} a échoué avec le code {code}", spec.program);
    }
    Ok(())
}
