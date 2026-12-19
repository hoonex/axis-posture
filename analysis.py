"""Body-space v1. All labels are anatomical, independent of the viewer."""
import json
import math
from pathlib import Path

KEYS = tuple(f"{part}_{side}" for part in ("ear", "shoulder", "hip") for side in "lr")
CASES = {c["id"]: c for c in json.loads(
    (Path(__file__).parent / "contracts/pose-cases-v1.json").read_text("utf8"))}


def validate(f):
    if f.get("v") != 1 or f.get("space") != "body_m":
        raise ValueError("v1 · body_m 좌표가 필요합니다.")
    if f.get("source") not in ("mock", "webcam", "rgbd") or f.get("scale") not in (
            "synthetic", "estimated", "measured"):
        raise ValueError("입력 출처 또는 단위를 확인하세요.")
    if type(f.get("t_ms")) is not int or f["t_ms"] < 0:
        raise ValueError("세션 시간이 올바르지 않습니다.")
    p = f.get("points")
    if not isinstance(p, dict) or set(p) != set(KEYS):
        raise ValueError("여섯 점을 모두 지정하세요. 누락은 null입니다.")
    for v in p.values():
        if v is not None and not (isinstance(v, list) and len(v) == 3 and
                all(type(x) in (float, int) and math.isfinite(x) for x in v)):
            raise ValueError("좌표는 유한한 숫자 세 개여야 합니다.")
    s = midpoint(p, "shoulder")
    if s is not None and math.hypot(*s) > 1e-5:
        raise ValueError("어깨 중점을 원점에 맞추세요.")


def midpoint(points, part):
    a, b = (points[part + "_" + side] for side in "lr")
    if a is not None and b is not None:
        return [(x+y)/2 for x, y in zip(a, b)]


def segment(a, b):
    if a is not None and b is not None and math.dist(a, b) > 1e-9:
        return [y-x for x, y in zip(a, b)]


def angle(a, b=(0, 1, 0)):
    if a and b:
        cos = sum(x*y for x, y in zip(a, b)) / (math.hypot(*a)*math.hypot(*b))
        return math.degrees(math.acos(max(-1., min(1., cos))))


def analyze(f):
    validate(f)
    ear, shoulder, hip = (midpoint(f["points"], k) for k in ("ear", "shoulder", "hip"))
    neck, trunk = segment(shoulder, ear), segment(hip, shoulder)
    offset = math.hypot(neck[0], neck[2]) if neck else None
    return dict(v=1, source=f["source"], t_ms=f["t_ms"],
                state="ok" if neck and trunk else "partial" if neck or trunk else "lost",
                neck_deg=angle(neck), trunk_deg=angle(trunk), relative_deg=angle(neck, trunk),
                offset_m=offset, ratio=offset/math.hypot(*neck) if neck else None,
                support_xz=[-neck[0]/offset, -neck[2]/offset] if offset and offset > 1e-9 else None,
                torque_nm=None)


class Session:
    def __init__(self):
        self.last = -1

    def push(self, frame):
        result = analyze(frame)
        if frame["t_ms"] <= self.last:
            return None
        self.last = frame["t_ms"]
        if midpoint(frame["points"], "shoulder") is None:
            frame = {**frame, "points": dict.fromkeys(KEYS)}
        return dict(frame=frame, analysis=result)


if __name__ == "__main__":
    import sys
    session = Session()
    for key in sys.argv[1:] or CASES:
        print(key, json.dumps(session.push(CASES[key]["frame"])))
