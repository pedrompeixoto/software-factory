//! Starts programs with a list of arguments, never through a shell, and always with a time limit.

use crate::Result;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub struct Output {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn ok(&self) -> bool {
        self.code == 0
    }

    /// The first line of what went wrong.
    pub fn reason(&self) -> String {
        let line = [&self.stderr, &self.stdout].into_iter().flat_map(|t| t.lines()).map(str::trim).find(|l| !l.is_empty());
        crate::text::clean(line.unwrap_or("no reason given")).chars().take(300).collect()
    }
}

/// Runs a program. It fails only if the program can't start or takes too long: look at `code` for the rest.
pub fn run(program: &str, args: &[&str], dir: &Path, limit: u64, input: Option<&str>) -> Result<Output> {
    let name = format!("{program} {}", args.iter().find(|a| !a.starts_with('-')).unwrap_or(&""));
    let mut child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("LC_ALL", "C")
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => format!("`{program}` is missing. Install it first."),
            _ => format!("`{program}` didn't start: {e}"),
        })?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        let text = text.to_string();
        thread::spawn(move || stdin.write_all(text.as_bytes()));
    }
    let read = |mut from: Box<dyn Read + Send>| {
        let (send, receive) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = from.read_to_end(&mut bytes);
            let _ = send.send(String::from_utf8_lossy(&bytes).into_owned());
        });
        receive
    };
    let stdout = read(Box::new(child.stdout.take().expect("piped")));
    let stderr = read(Box::new(child.stderr.take().expect("piped")));
    let start = Instant::now();
    let mut pause = 1;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(limit) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("`{}` gave no answer within {limit} seconds.", name.trim()));
        }
        thread::sleep(Duration::from_millis(pause));
        pause = (pause * 2).min(20);
    };
    // A child that it left running may keep the pipes open, so don't wait for ever.
    let rest = Duration::from_secs(5);
    Ok(Output { code: status.code().unwrap_or(-1), stdout: stdout.recv_timeout(rest).unwrap_or_default(), stderr: stderr.recv_timeout(rest).unwrap_or_default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_a_time_limit() {
        let start = Instant::now();
        assert!(run("sleep", &["20"], Path::new("/"), 1, None).is_err());
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn uses_no_shell() {
        let out = run("echo", &["$(touch /nope)", "`id`"], Path::new("/"), 5, None).unwrap();
        assert_eq!(out.stdout, "$(touch /nope) `id`\n");
    }
}
