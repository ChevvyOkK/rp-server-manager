use crate::logs::LogBuffer;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

/// Splits a command-line string into arguments, keeping quoted parts together.
pub fn split_args(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut has_token = false;
    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    out.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            c => {
                cur.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        out.push(cur);
    }
    out
}

pub struct ServerProcess {
    child: Option<Child>,
    pub logs: Arc<Mutex<LogBuffer>>,
}

fn pump<R: Read + Send + 'static>(reader: R, logs: Arc<Mutex<LogBuffer>>) {
    thread::spawn(move || {
        for line in BufReader::new(reader).lines().map_while(Result::ok) {
            if let Ok(mut buf) = logs.lock() {
                buf.push(line);
            }
        }
    });
}

impl ServerProcess {
    pub fn new(log_capacity: usize) -> Self {
        Self { child: None, logs: Arc::new(Mutex::new(LogBuffer::new(log_capacity))) }
    }

    /// Reaps the child if it already exited, so `pid()` never reports a dead process.
    pub fn is_running(&mut self) -> bool {
        match self.child.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                self.child = None;
                false
            }
            None => false,
        }
    }

    pub fn pid(&mut self) -> Option<u32> {
        if self.is_running() {
            self.child.as_ref().map(Child::id)
        } else {
            None
        }
    }

    pub fn start(&mut self, exe: &str, cwd: &str, args: &str) -> Result<u32, String> {
        if self.is_running() {
            return Err("server is already running".into());
        }
        let mut cmd = Command::new(exe);
        cmd.args(split_args(args))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if !cwd.is_empty() {
            if !Path::new(cwd).is_dir() {
                return Err(format!("working directory '{cwd}' does not exist"));
            }
            cmd.current_dir(cwd);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = cmd.spawn().map_err(|e| format!("cannot start '{exe}': {e}"))?;
        if let Some(out) = child.stdout.take() {
            pump(out, Arc::clone(&self.logs));
        }
        if let Some(err) = child.stderr.take() {
            pump(err, Arc::clone(&self.logs));
        }
        let pid = child.id();
        self.child = Some(child);
        Ok(pid)
    }

    pub fn stop(&mut self) -> Result<(), String> {
        match self.child.take() {
            None => Err("server is not running".into()),
            Some(mut child) => {
                // Ignore "already exited": the goal state is reached either way.
                let _ = child.kill();
                child.wait().map(|_| ()).map_err(|e| e.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn split_args_keeps_quoted_groups() {
        assert_eq!(
            split_args("+exec server.cfg \"+set sv_hostname My RP\""),
            vec!["+exec", "server.cfg", "+set sv_hostname My RP"]
        );
        assert!(split_args("   ").is_empty());
    }

    #[test]
    fn start_reports_missing_executable() {
        let mut p = ServerProcess::new(10);
        let err = p.start("definitely-not-a-real-binary", "", "").unwrap_err();
        assert!(err.contains("cannot start"));
        assert!(!p.is_running());
    }

    #[test]
    fn start_rejects_missing_working_dir() {
        let mut p = ServerProcess::new(10);
        let exe = std::env::current_exe().unwrap();
        let err = p.start(exe.to_str().unwrap(), "no-such-dir-xyz", "").unwrap_err();
        assert!(err.contains("working directory"));
    }

    #[test]
    fn stop_without_start_is_error() {
        assert!(ServerProcess::new(10).stop().is_err());
    }

    #[test]
    fn captures_output_and_detects_exit() {
        // The test binary itself is a portable child that prints and exits.
        let exe = std::env::current_exe().unwrap();
        let mut p = ServerProcess::new(1000);
        p.start(exe.to_str().unwrap(), "", "--list").unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while p.is_running() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(!p.is_running());
        assert!(p.pid().is_none());
        // The reader threads may lag slightly behind process exit.
        let mut got = 0;
        while got == 0 && Instant::now() < deadline {
            got = p.logs.lock().unwrap().query("test", 0, 10).len();
            thread::sleep(Duration::from_millis(50));
        }
        assert!(got > 0, "expected the child's stdout in the log buffer");
    }
}
