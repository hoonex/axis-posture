"""Optional online smoke test. Downloads two public MediaPipe photos in memory."""
from pathlib import Path
import sys
from urllib.request import urlopen

import cv2
import mediapipe as mp
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from capture import extract, Basis
from analysis import analyze

with mp.solutions.pose.Pose(static_image_mode=True, model_complexity=1) as model:
    for name in ["pose.jpg","male_full_height_hands.jpg"]:
        with urlopen("https://storage.googleapis.com/mediapipe-assets/"+name, timeout=10) as response:
            buf = np.frombuffer(response.read(), np.uint8)
        image = cv2.imdecode(buf, cv2.IMREAD_COLOR)
        uv, world = extract(model.process(cv2.cvtColor(image,cv2.COLOR_BGR2RGB)))
        assert all(uv.values()), name
        basis = Basis()
        for t in range(12):
            frame = basis.apply(world, t)
        assert analyze(frame)["state"] == "ok", name
        print(name, "six landmarks, valid segments")

