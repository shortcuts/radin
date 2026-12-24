use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// Ends each frame the TUI draws; `BEGIN` opens it.
pub const FRAME_END: &str = "\x1b[?2026l";
const FRAME_BEGIN: &str = "\x1b[?2026h";

/// How long a wait lasts before it fails. A wait returns as soon as its condition holds, so only a broken app or a starved machine reaches it.
const DEADLINE: Duration = Duration::from_secs(60);

pub struct Term {
    child: Box<dyn Child + Send + Sync>,
    _master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    rx: Receiver<Vec<u8>>,
    parser: vt100::Parser,
    raw: Vec<u8>,
    cols: u16,
}

impl Term {
    /// Spawns radin in `proj` with an isolated HOME; `env` adds or, with an empty value, removes variables.
    pub fn spawn(proj: &Path, size: (u16, u16), env: &[(&str, &str)]) -> Term {
        Term::spawn_args(proj, size, env, &[])
    }

    /// Like `spawn`, with command-line arguments.
    pub fn spawn_args(proj: &Path, size: (u16, u16), env: &[(&str, &str)], args: &[&str]) -> Term {
        let mut cmd = CommandBuilder::new(env!("CARGO_BIN_EXE_radin"));
        cmd.args(args);
        Term::start(proj, size, env, cmd)
    }

    /// Runs `sh -c script` in `proj` on a pty, for cases the app itself must reject.
    pub fn spawn_cmd(proj: &Path, script: &str) -> Term {
        let mut cmd = CommandBuilder::new("sh");
        cmd.args(["-c", script]);
        Term::start(proj, (80, 24), &[], cmd)
    }

    fn start(proj: &Path, size: (u16, u16), env: &[(&str, &str)], mut cmd: CommandBuilder) -> Term {
        let (cols, rows) = size;
        let pair = native_pty_system()
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        let home = proj.parent().unwrap().join("home");
        cmd.cwd(proj);
        cmd.env("HOME", &home);
        cmd.env("XDG_CONFIG_HOME", home.join(".config"));
        cmd.env("CODEX_HOME", home.join(".codex"));
        cmd.env("TERM", "xterm");
        for v in [
            "COLORTERM",
            "NO_COLOR",
            "CLAUDE_CONFIG_DIR",
            "OPENCODE_CONFIG",
            "OPENCODE",
            "EDITOR",
            "PAGER",
        ] {
            cmd.env_remove(v);
        }
        for (k, v) in env {
            if v.is_empty() {
                cmd.env_remove(k);
            } else {
                cmd.env(k, v);
            }
        }
        let child = pair.slave.spawn_command(cmd).unwrap();
        let mut reader = pair.master.try_clone_reader().unwrap();
        let writer = pair.master.take_writer().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            while let Ok(n @ 1..) = reader.read(&mut buf) {
                if tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        Term {
            child,
            _master: pair.master,
            writer,
            rx,
            parser: vt100::Parser::new(
                NonZeroU16::new(rows).unwrap(),
                NonZeroU16::new(cols).unwrap(),
                0,
            ),
            raw: Vec::new(),
            cols,
        }
    }

    fn feed(&mut self, chunk: &[u8]) {
        self.raw.extend_from_slice(chunk);
        self.parser.process(chunk);
    }

    fn mid_frame(&self) -> bool {
        let last = |mark: &str| {
            self.raw
                .windows(mark.len())
                .rposition(|w| w == mark.as_bytes())
        };
        last(FRAME_BEGIN) > last(FRAME_END)
    }

    /// Reads what the app wrote so far, and the rest of a frame it has begun, so no caller sees half a frame.
    fn pump(&mut self) {
        while let Ok(chunk) = self.rx.try_recv() {
            self.feed(&chunk);
        }
        while self.mid_frame() {
            let Ok(chunk) = self.rx.recv_timeout(DEADLINE) else {
                return;
            };
            self.feed(&chunk);
        }
    }

    /// One `write`, so a key string reaches the app in one read.
    pub fn send(&mut self, bytes: &str) {
        self.writer.write_all(bytes.as_bytes()).unwrap();
        self.writer.flush().unwrap();
    }

    /// Sends keys, then waits until the screen shows their effect. `text` must not be on the screen before.
    pub fn keys(&mut self, bytes: &str, text: &str) {
        let before = self.screen();
        assert!(
            !before.contains(text),
            "{text:?} is already shown\n{before}"
        );
        self.send(bytes);
        self.wait_for(text);
    }

    pub fn wait(&mut self, what: &str, done: impl Fn(&mut Term) -> bool) {
        let end = Instant::now() + DEADLINE;
        while !done(self) {
            match self
                .rx
                .recv_timeout(end.saturating_duration_since(Instant::now()))
            {
                Ok(chunk) => self.feed(&chunk),
                Err(e) => panic!("no {what:?}: {e}\n{}", self.screen()),
            }
        }
    }

    pub fn wait_for(&mut self, text: &str) {
        self.wait(text, |t| t.screen().contains(text));
    }

    /// Waits for text in the byte stream, for output a later frame erases.
    pub fn wait_for_raw(&mut self, text: &str) {
        self.wait(text, |t| t.raw().contains(text));
    }

    pub fn screen(&mut self) -> String {
        self.pump();
        let mut rows: Vec<String> = self
            .parser
            .screen()
            .rows(0, self.cols)
            .map(|r| r.trim_end().to_string())
            .collect();
        while rows.last().is_some_and(String::is_empty) {
            rows.pop();
        }
        rows.join("\n")
    }

    /// Every byte the app wrote so far, for text a pager prints on the normal screen.
    pub fn raw(&mut self) -> String {
        self.pump();
        String::from_utf8_lossy(&self.raw).into_owned()
    }

    /// Milliseconds from writing `bytes` to the end of the next synchronized frame.
    #[allow(dead_code)] // each test crate compiles the harness alone; only the bench calls this
    pub fn time_to_frame(&mut self, bytes: &str) -> f64 {
        self.pump();
        let mark = self.raw.len();
        let start = Instant::now();
        self.send(bytes);
        while !self.raw[mark..]
            .windows(8)
            .any(|w| w == FRAME_END.as_bytes())
        {
            let chunk = self.rx.recv_timeout(DEADLINE);
            self.feed(&chunk.unwrap_or_else(|e| panic!("no frame after {bytes:?}: {e}")));
        }
        start.elapsed().as_secs_f64() * 1000.0
    }

    pub fn cells(&mut self) -> Vec<vt100::Color> {
        self.pump();
        let (rows, cols) = self.parser.screen().size();
        let (rows, cols) = (rows.get(), cols.get());
        (0..rows)
            .flat_map(|r| (0..cols).map(move |c| (r, c)))
            .map(|(r, c)| self.parser.screen().cell(r, c).unwrap().fgcolor())
            .collect()
    }

    /// The exit code once the app ends, with all its output read: the reader thread hangs up at the end of the stream.
    pub fn exit_code(&mut self) -> u32 {
        let end = Instant::now() + DEADLINE;
        loop {
            match self
                .rx
                .recv_timeout(end.saturating_duration_since(Instant::now()))
            {
                Ok(chunk) => self.feed(&chunk),
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => panic!("app did not exit\n{}", self.screen()),
            }
        }
        self.child.wait().unwrap().exit_code()
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}
