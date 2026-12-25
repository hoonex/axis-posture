"""Local camera worker. No file output. Only the optional depth path imports OpenNI."""
import base64
import math
import multiprocessing
import queue
import sys
import time
from pathlib import Path

from analysis import KEYS, midpoint

ASTRA = (0x2BC5, 0x0501)
STUDIO = Path.home() / "Documents" / "CameraStudio"


def devices():
    import cv2
    from cv2_enumerate_cameras import enumerate_cameras
    return [dict(index=d.index, name=d.name, astra=(d.vid, d.pid) == ASTRA)
            for d in enumerate_cameras(cv2.CAP_DSHOW)]


def extract(result):
    uv, world = dict.fromkeys(KEYS), dict.fromkeys(KEYS)
    if result.pose_landmarks and result.pose_world_landmarks:
        for key, i in zip(KEYS, (7, 8, 11, 12, 23, 24)):
            p = result.pose_landmarks.landmark[i]
            q = result.pose_world_landmarks.landmark[i]
            if (p.visibility >= .65 and .01 < p.x < .99 and .01 < p.y < .99
                    and all(math.isfinite(x) for x in (q.x, q.y, q.z))):
                uv[key] = [p.x, p.y]
                world[key] = [-q.x, -q.y, -q.z]
    return uv, world


def mesh_pitch(axis, forehead, chin, width, height):
    """Elevation of the forward face normal, in degrees. Positive is up."""
    # Mesh depth uses crop width units. Cross the eye and facial midline
    # axes in image coordinates (right, down, away), then reverse the normal.
    x,y,z = axis
    a,b,c = ((chin.x-forehead.x)*width, (chin.y-forehead.y)*height,
             (chin.z-forehead.z)*width)
    nx,ny,nz = y*c-z*b, z*a-x*c, x*b-y*a
    area = math.hypot(nx,ny,nz)
    if not math.isfinite(area) or area < .45*math.hypot(*axis)**2 or nz<=0:
        return None
    return math.degrees(math.atan2(ny, math.hypot(nx,nz)))


def nose_pitch(result, uv, world, shape, side=None):
    """Independent fallback from Pose. Use a visible ear in lateral mode."""
    if not result.pose_landmarks:
        return None
    p = result.pose_landmarks.landmark[0]
    if not (p.visibility>=.65 and .01<p.x<.99 and .01<p.y<.99):
        return None
    if side:
        ear = uv['ear_'+side]
        if not ear:
            return None
        h,w=shape[:2]
        forward=(p.x-ear[0])*w*(1 if side=='r' else -1)
        up=(ear[1]-p.y)*h
        if forward<0 or math.hypot(forward,up)<10:
            return None
    else:
        center=midpoint(world,'ear')
        if center is None:
            return None
        q=result.pose_world_landmarks.landmark[0]
        forward=math.hypot(-q.x-center[0],-q.z-center[2])
        up=-q.y-center[1]
        if not .035<math.hypot(forward,up)<.25:
            return None
    return math.degrees(math.atan2(up,forward))


def refine_head(face, rgb, uv, world):
    """Use a face-local axis for orientation only. Preserve Pose's ear centre."""
    center = midpoint(world, "ear")
    if center is None:
        return None
    h, w = rgb.shape[:2]
    left, right = ([x*w, y*h] for x, y in (uv["ear_l"], uv["ear_r"]))
    span = math.dist(left, right)
    if span < 24:
        return None
    x, y = [(a+b)/2 for a, b in zip(left, right)]
    x0, y0 = max(0, int(x-1.3*span)), max(0, int(y-1.3*span))
    roi = rgb[y0:int(y+1.3*span), x0:int(x+1.3*span)]
    if roi.size == 0:
        return None
    rh, rw = roi.shape[:2]
    # Downsample oversized face ROI to <=192px so FaceMesh runs ~3x faster on CPU with identical normalized axes
    proc_roi = roi
    if max(rh, rw) > 192:
        import cv2
        scale = 192.0 / max(rh, rw)
        proc_roi = cv2.resize(roi, (max(32, int(rw * scale)), max(32, int(rh * scale))), interpolation=cv2.INTER_AREA)
    faces = face.process(proc_roi).multi_face_landmarks
    if not faces:
        return None
    pts = faces[0].landmark
    # Image right/down/away map to the same signs as left eye minus right
    # eye when expressing the anatomical rightward axis in camera space.
    a, b = pts[33], pts[263]
    ox, oy = x0+rw*(a.x+b.x)/2, y0+rh*(a.y+b.y)/2
    axis = [(b.x-a.x)*rw, (b.y-a.y)*rh, (b.z-a.z)*rw]
    length = math.hypot(*axis)
    if not (.27*span < length < 1.4*span and math.hypot(ox-x, oy-y) < .68*span):
        return None
    radius = math.dist(world["ear_l"], world["ear_r"])/2
    for side, sign in (("l", -1), ("r", 1)):
        world["ear_"+side] = [c+sign*radius*d/length for c, d in zip(center, axis)]
    return mesh_pitch(axis,pts[10],pts[152],rw,rh)


class Smooth:
    """Time-based low pass. A missing value immediately breaks its history."""
    def __init__(self):
        self.last = None
        self.values = {}

    def apply(self, values, t):
        dt = t-self.last if self.last is not None else 1000
        alpha = 1 if dt > 200 else 1-math.exp(-max(1, dt)/75)
        self.last = t
        out = {}
        for key, v in values.items():
            old = self.values.get(key)
            out[key] = ([a+alpha*(b-a) for a,b in zip(old,v)]
                        if old is not None and v is not None else v)
        self.values = out
        return out


class Basis:
    """Assumes an upright, level camera. Freeze heading from stable shoulders."""
    def __init__(self):
        self.samples = []
        self.yaw = None
        self.heading = None

    def apply(self, world, t):
        origin = midpoint(world, "shoulder")
        out = dict.fromkeys(KEYS)
        self.heading = None
        if origin is not None:
            x, _, z = [b-a for a, b in zip(world["shoulder_l"], world["shoulder_r"])]
            if math.hypot(x, z) > .12:
                self.heading = math.atan2(z, x)
        if self.yaw is None:
            if self.heading is None or (midpoint(world, "ear") is None and midpoint(world, "hip") is None):
                self.samples.clear()
            else:
                heading = self.heading
                if self.samples and abs(math.remainder(heading-self.samples[0], 2*math.pi)) > .15:
                    self.samples = [heading]
                else:
                    self.samples.append(heading)
                if len(self.samples) >= 12:
                    self.yaw = math.atan2(sum(map(math.sin,self.samples)), sum(map(math.cos,self.samples)))
        if self.yaw is not None and origin is not None:
            c, s = math.cos(self.yaw), math.sin(self.yaw)
            for key, v in world.items():
                if v is not None:
                    x, y, z = [a-b for a, b in zip(v, origin)]
                    out[key] = [c*x+s*z, y, -s*x+c*z]
        return dict(v=1, t_ms=t, points=out, source="webcam", scale="estimated",
                    space="body_m", imu=None)


def jpg(cv2, image):
    small = cv2.resize(image, (400, 300), interpolation=cv2.INTER_AREA)
    return base64.b64encode(cv2.imencode(".jpg", small, [cv2.IMWRITE_JPEG_QUALITY, 76])[1]).decode()


def surface_mm(mm, x, y):
    """Median of one fixed depth patch. Avoid holes and mixed-depth edges."""
    import numpy as np
    h, w = mm.shape
    u, v = round(x*w), round(y*h)
    r = max(3, round(w*.012))
    if not (r <= u < w-r and r <= v < h-r):
        return None
    patch = mm[v-r:v+r+1,u-r:u+r+1]
    values = patch[patch>0]
    if len(values)<patch.size*.7:
        return None
    low, middle, high = np.percentile(values,[10,50,90])
    if high-low>60:
        return None
    return int(round(middle))


def depth_view(cam, cv2, show, targets=None):
    import numpy as np
    pair = cam.read()
    if pair is None:
        return {"error": "깊이 신호 대기 중"}
    meta, raw = pair
    mm = raw.astype(np.float32) * {100: 1, 101: .1}[meta["pixel_format"]]
    valid = mm > 0
    result = dict(percent=round(float(valid.mean())*100), center=surface_mm(mm,.5,.5),
                  size=f"{raw.shape[1]} × {raw.shape[0]}")
    if targets is not None:
        seq,x,y,u,v = targets[:]
        if seq:
            result.update(sequence=int(seq), upper=surface_mm(mm,x,y),
                          lower=surface_mm(mm,u,v) if y<v else None)
    if show:
        colors = cv2.applyColorMap(np.clip(255-(mm-350)/8, 0, 255).astype("uint8"), cv2.COLORMAP_VIRIDIS)
        colors[~valid] = 0
        result["jpg"] = jpg(cv2, colors)
    return result


class InferenceClock:
    """Drop surplus camera images before conversion, pose inference and face refinement."""
    def __init__(self):
        self.next = self.count = self.rate = 0

    def accept(self, t, hz):
        if self.rate != hz:
            self.next, self.rate = t, hz
        if t + 0.5 < self.next:
            return False
        step = 1000 / hz
        self.next = max(self.next + step, t + step * .55)
        self.count += 1
        return True


def run(device, depth, output, stop, reset, preview, profile=False, targets=None, hz=None):
    from contextlib import ExitStack
    from seated import Profile
    import cv2
    import mediapipe as mp
    cap = cam = None
    warning = None
    try:
        if device not in devices():
            raise RuntimeError("장치가 변경됐습니다. 카메라 목록을 새로 고치세요.")
        cap = cv2.VideoCapture(device["index"], cv2.CAP_DSHOW)
        if not cap.isOpened():
            raise RuntimeError("카메라를 열 수 없습니다. 다른 앱과 Windows 권한을 확인하세요.")
        cap.set(cv2.CAP_PROP_FRAME_WIDTH, 640)
        cap.set(cv2.CAP_PROP_FRAME_HEIGHT, 480)
        if depth and device["astra"]:
            try:
                if not getattr(sys, "frozen", False):
                    sys.path.insert(0, str(STUDIO))
                from camera_studio.adapters.openni import Camera
                cam = Camera()
                cam.start()
            except Exception:
                warning = "OpenNI 연결 실패 · 컬러 분석만 사용 중"
                if cam:
                    cam.close()
                    cam = None
        with ExitStack() as stack:
            model = stack.enter_context(mp.solutions.pose.Pose(
                model_complexity=1, enable_segmentation=profile,
                min_detection_confidence=.55, min_tracking_confidence=.55))
            if not profile:
                face = stack.enter_context(mp.solutions.face_mesh.FaceMesh(static_image_mode=True))
            basis, smooth, seated, nod = Basis(), Smooth(), Profile(), Smooth()
            revision = 0
            dark_since = None
            clock = InferenceClock()
            last_preview = -100
            start = time.monotonic()
            while not stop.is_set() and multiprocessing.parent_process().is_alive():
                ok, image = cap.read()
                if not ok:
                    raise RuntimeError("영상이 끊겼습니다. 연결을 확인한 뒤 다시 시작하세요.")
                t = int((time.monotonic()-start)*1000)
                if reset.value != revision:
                    revision = reset.value
                    basis, smooth, seated, nod = Basis(), Smooth(), Profile(), Smooth()
                    clock.rate = 0
                rate = hz.value if hz is not None else 10
                if not clock.accept(t, rate):
                    # Decouple smooth ~30fps webcam preview video from MediaPipe inference rate!
                    if preview.is_set() and t - last_preview >= 32:
                        last_preview = t
                        try:
                            output.put_nowait(dict(preview_only=True, revision=revision, jpg=jpg(cv2, image)))
                        except queue.Full:
                            pass
                    continue
                rgb = cv2.cvtColor(image, cv2.COLOR_BGR2RGB)
                if image[::8, ::8].max()<16:
                    if dark_since is None:
                        dark_since=t
                else:
                    dark_since=None
                result = model.process(rgb)
                uv, world = extract(result)
                mesh = None
                if profile:
                    last_side=seated.side
                    packet = seated.measure(result, uv, image.shape, t)
                    side=packet['profile']['side']
                    if side!=last_side:
                        nod=Smooth()
                    nose=nose_pitch(result,uv,world,image.shape,side) if side else None
                else:
                    mesh = refine_head(face, rgb, uv, world)
                    nose = nose_pitch(result,uv,world,image.shape)
                    frame = basis.apply(world, t)
                    frame["points"] = smooth.apply(frame["points"], t)
                    packet = dict(frame=frame, refined=mesh is not None, progress=len(basis.samples),
                                  heading=round(math.degrees(basis.heading)) if basis.heading is not None else None)
                filtered=nod.apply({k:[v] if v is not None else None
                                    for k,v in (('mesh',mesh),('nose',nose))},t)
                packet['pitch']={k:v[0] if v else None for k,v in filtered.items()}
                show = preview.is_set()
                info = {"error": warning} if warning else None
                if cam:
                    try:
                        info = depth_view(cam, cv2, show, targets)
                    except Exception:
                        warning = "깊이 신호 없음 · 컬러 분석만 사용 중"
                        info = {"error": warning}
                        cam.close()
                        cam = None
                if show:
                    last_preview = t
                msg = dict(**packet, revision=revision, uv=uv, depth=info,
                           target_hz=rate, inference_count=clock.count,
                           dark=dark_since is not None and t-dark_since>1200,
                           jpg=jpg(cv2, image) if show else None)
                try:
                    output.put_nowait(msg)
                except queue.Full:
                    pass
    except Exception as exc:
        safe = (str(exc) if type(exc) is RuntimeError
                and str(exc).startswith(("장치가", "카메라를", "영상이"))
                else "카메라 처리 실패 · 모델과 장치를 확인하세요.")
        output.put(dict(error=safe), timeout=1)
    finally:
        if stop.is_set():
            # A queued JPEG must never hold the device process open on Stop.
            output.cancel_join_thread()
        if cap is not None:
            cap.release()
        if cam:
            cam.close()
