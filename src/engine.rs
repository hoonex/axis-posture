use eframe::egui;
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};
pub struct Engine {
    child: Child,
    pub rx: Receiver<(Instant, Value)>,
}
impl Engine {
    pub fn open(root: &Path, ctx: egui::Context) -> std::io::Result<Self> {
        let standalone = root.join("engine/axis-camera.exe");
        let mut cmd = if standalone.is_file() {
            Command::new(standalone)
        } else {
            let mut py = Command::new(root.join(".venv/Scripts/python.exe"));
            py.args(["-I","-X","utf8","-c","import sys,runpy;sys.path.insert(0,'.');runpy.run_path('app.py',run_name='__main__')"]);
            py
        };
        let mut child = cmd
            .current_dir(root)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let output = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::sync_channel(4);
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if let Ok(m) = serde_json::from_str::<Value>(&line) {
                    if m.get("analysis").is_some() {
                        // Never let a minimized window fill the pipe with old camera frames.
                        if tx.try_send((Instant::now(), m)).is_err() {
                            continue;
                        }
                    } else if tx.send((Instant::now(), m)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            }
            let _ =
                tx.send((Instant::now(),json!({"disconnected":true,"error":"카메라 연결이 끊어졌습니다. 새로 고침을 눌러 주세요."})));
            ctx.request_repaint();
        });
        Ok(Self { child, rx })
    }
    pub fn send(&mut self, value: Value) {
        if let Some(pipe) = self.child.stdin.as_mut() {
            let _ = writeln!(pipe, "{value}");
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.child.stdin.take();
        let end = Instant::now() + Duration::from_secs(4);
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < end {
            thread::sleep(Duration::from_millis(30))
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
