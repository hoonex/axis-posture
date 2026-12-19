"""Explicit Astra smoke test. Only report counts, never save or print images."""
import sys
import time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from app import Worker
from capture import devices
from analysis import analyze


def check(d, depth):
    worker = Worker(d, depth, True)
    try:
        if depth:
            worker.targets[:]=[1,.5,.35,.5,.62]
        pairs = [0,0]
        start = time.monotonic()
        t = -1
        valid = 0
        for i in range(32):
            msg = worker.output.get(timeout=24)
            assert "error" not in msg, msg.get("error")
            if depth and i==16:
                worker.targets[:]=[2,.7,.35,.7,.62]
            if depth and msg['depth'].get('sequence'):
                pairs[msg['depth']['sequence']-1]+=int(all(msg['depth'].get(k) for k in ['upper','lower']))
            assert msg["frame"]["t_ms"] > t
            t = msg["frame"]["t_ms"]
            a = analyze(msg["frame"])
            valid += int(a["state"] == "ok")
            if i == 0:
                print("first frame", round(time.monotonic()-start, 2))
                assert msg["jpg"]
                worker.preview.clear()
                first = time.monotonic()
            if i > 10:
                assert not msg["jpg"]
        if depth:
            assert msg["depth"].get("size"), msg["depth"].get("error")
            assert msg['depth'].get('sequence')==2
            print('valid fixed surface pairs (center, off center)',pairs,'of 32 total')
        print("depth", depth, "fps", round(31/(time.monotonic()-first), 1), "complete", valid)
    finally:
        worker.close()
        print("exit", worker.proc.exitcode)
        assert not worker.proc.is_alive()


if __name__ == "__main__":
    astra = next(d for d in devices() if d["astra"])
    for use_depth in (True, False):
        check(astra, use_depth)
