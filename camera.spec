# PyInstaller, Windows x64. Place the camera worker beside the native UI.
from pathlib import Path
from importlib.util import find_spec

studio = Path.home() / 'Documents' / 'CameraStudio'
modules = Path(find_spec('mediapipe').origin).parent / 'modules'
data = [('contracts/pose-cases-v1.json', 'contracts')]
for part in ('face_detection', 'face_landmark', 'pose_detection', 'pose_landmark'):
    for item in (modules / part).iterdir():
        if item.suffix in ('.tflite', '.binarypb'):
            data.append((str(item), 'mediapipe/modules/' + part))
paths = []
if (studio / 'vendor/openni2').is_dir():
    paths.append(str(studio))
    data.append((str(studio / 'vendor/openni2'), 'vendor/openni2'))
a = Analysis(['app.py'], pathex=paths, datas=data, binaries=[],
             hiddenimports=['mediapipe.python.solutions.face_mesh', 'mediapipe.python.solutions.pose'],
             excludes=['jax', 'jaxlib', 'scipy', 'skimage', 'IPython', 'playwright', 'tkinter', 'pytest'])
pyz = PYZ(a.pure)
exe = EXE(pyz, a.scripts, [], exclude_binaries=True, name='axis-camera',
          console=True, icon='assets/axis.ico', upx=False)
coll = COLLECT(exe, a.binaries, a.datas, name='engine', upx=False)

