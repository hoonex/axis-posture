import multiprocessing as mp
import queue
import capture
import json
import time
import sys
from analysis import Session, CASES, analyze

class Worker:
    def __init__(self, device, depth, preview, profile=False):
        self.output = mp.Queue(2)
        self.hz = mp.Value("i", 10)
        self.targets = mp.Array('d', 5)
        self.stop, self.reset, self.preview = mp.Event(), mp.Value("i", 0), mp.Event()
        if preview:
            self.preview.set()
        self.proc = mp.Process(target=capture.run, daemon=True,
                               args=(device, depth, self.output, self.stop, self.reset, self.preview, profile, self.targets, self.hz))
        self.proc.start()

    def close(self):
        self.stop.set()
        self.proc.join(1.5)
        if self.proc.is_alive():
            self.proc.terminate()
            self.proc.join(2)
        self.output.close()

    def latest(self):
        msg = None
        for _ in range(2):
            try:
                msg = self.output.get_nowait()
            except queue.Empty:
                break
        return msg


def send(**payload):
    print(json.dumps(payload, allow_nan=False, separators=(",", ":")), flush=True)


class Inbox:
    """Poll the Rust pipe on the main thread. A competing blocking ReadFile
    can stall native module loading and spawn on Windows."""
    def __init__(self):
        import ctypes as ct
        import msvcrt
        self.ct = ct
        self.handle = ct.c_void_p(msvcrt.get_osfhandle(sys.stdin.fileno()))
        self.pending = b""

    def read(self, running):
        import os
        size = self.ct.c_ulong()
        while b"\n" not in self.pending:
            if not self.ct.windll.kernel32.PeekNamedPipe(self.handle, None, 0, None,
                                                        self.ct.byref(size), None):
                return {"action": "quit"}
            if size.value:
                self.pending += os.read(sys.stdin.fileno(), size.value)
            else:
                time.sleep(.003 if running else .035)
                return {}
        line, self.pending = self.pending.split(b"\n", 1)
        return json.loads(line)


def main():
    inbox = Inbox()
    worker = None
    epoch = 0
    catalog = []
    try:
        while True:
            cmd = inbox.read(worker is not None)
            action = cmd.get("action")
            if action == "quit":
                break
            if action in ("init", "start", "stop"):
                if worker:
                    worker.close()
                    worker = None
                epoch = cmd.get("epoch", 0)
            if action == "init":
                send(cases=[dict(id=k, name=c["name"], frame=c["frame"],
                                 analysis=analyze(c["frame"])) for k,c in CASES.items()])
            elif action == "devices":
                try:
                    catalog = capture.devices()
                except (ImportError, RuntimeError, OSError):
                    catalog = []
                send(devices=catalog)
            elif action == "start":
                dev = next((d for d in catalog if d["index"] == cmd.get("index")), None)
                if not dev:
                    send(epoch=epoch, error="장치 목록을 새로 고치세요.")
                    continue
                worker = Worker(dev, cmd.get("depth"), cmd.get("preview"), cmd.get("profile", False))
                session = Session()
                deadline = time.monotonic()+22
            elif action == "stop":
                send(stopped=True, epoch=epoch)
            elif action == "rate" and worker and cmd.get("epoch") == epoch:
                if cmd.get("hz") in (2, 10, 30):
                    worker.hz.value = cmd["hz"]
            elif action == "preview" and worker:
                worker.preview.set() if cmd.get("show") else worker.preview.clear()
            elif action == "targets" and worker and cmd.get("epoch")==epoch:
                pins=cmd.get("pins", [])
                if len(pins)==4 and all(isinstance(x,(int,float)) and 0<=x<=1 for x in pins):
                    worker.targets[:]=[cmd["sequence"],*pins]
            elif action == "reset" and worker:
                worker.latest()
                worker.reset.value = int(cmd["revision"])
            if worker:
                msg = worker.latest()
                if msg and msg.get("preview_only"):
                    deadline = time.monotonic()+4
                    send(**msg, epoch=epoch)
                elif msg and "profile" in msg:
                    deadline = time.monotonic()+4
                    send(**msg, epoch=epoch)
                elif msg and "frame" in msg:
                    deadline = time.monotonic()+4
                    packet = session.push(msg.pop("frame"))
                    if packet:
                        send(**packet, **msg, epoch=epoch)
                elif msg or not worker.proc.is_alive() or time.monotonic() > deadline:
                    worker.close()
                    worker = None
                    send(epoch=epoch, error=msg["error"] if msg else "카메라 응답 없음 · 컬러로 다시 시작하세요.")
    finally:
        if worker:
            worker.close()


if __name__ == "__main__":
    mp.freeze_support()
    main()



