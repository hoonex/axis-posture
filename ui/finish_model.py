"""Resurface the cropped CC0 mesh into a closed, symmetric display bust."""
import base64
import json
from pathlib import Path
import cv2
import numpy as np
from scipy.ndimage import gaussian_filter
from skimage.measure import marching_cubes

src = json.loads(Path('test-artifacts/crop.json').read_text())
pts = np.frombuffer(base64.b64decode(src['positions']), '<i2').reshape(-1,3) / 50000
step = .010
field = np.zeros((82,51,75),np.float32)
for i in range(4,62):
    y = i * step - .55
    plane = field[i]
    stripe = pts[np.abs(pts[:,1]-y)<.019][:,[0,2]]
    if not len(stripe):
        continue
    def fill(p):
        if len(p)<3: return
        p = p.copy()
        p[:,1] -= .035 * np.clip((y+.04)/.12,0,1)
        hull = cv2.convexHull(np.rint(p/step+[37,25]).astype(np.int32))
        cv2.fillConvexPoly(plane,hull,1)
    if y < -.07:
        limit = .152 if y>-.31 else .178
        fill(stripe[np.abs(stripe[:,0]) < limit])
        if y>=-.165:
            for side in [-1,1]:
                fill(stripe[stripe[:,0]*side>=limit])
    else:
        fill(stripe)
    plane[:] = .5*(plane+plane[:,::-1])
    if y>=.0:
        # Roll the shoulder caps into the small collar opening.
        plane[:,np.abs(np.arange(75)-37) > (25-14*(y/.06)**1.45)] = 0
for i in range(52,75):
    h=i-55
    w=5.1+6*np.exp(-max(h,0)/3.8)
    d=5.2+3*np.exp(-max(h,0)/3.8)
    z,x=np.ogrid[-25:26,-37:38]
    field[i][(x/w)**2+((z+1)/d)**2<1]=1
field=gaussian_filter(field,(1.95,1.85,1.8))
v,f,_,_=marching_cubes(field,.48,allow_degenerate=False)
v=(v[:,[2,0,1]]-[37,55,25])*step
v[:,0]*=.94
v[:,2]*=.91
assert len(v)<65536 and np.max(abs(v))<.65
if np.einsum('ij,ij->',v[f[:,0]],np.cross(v[f[:,1]],v[f[:,2]]))<0:
    f=f[:,::-1]
def encode(x):
    return base64.b64encode(x.tobytes()).decode()
Path('assets/upper.json').write_text(json.dumps(dict(positions=encode(np.rint(v*50000).astype('<i2')),indices=encode(f.astype('<u2')))))
print(len(v),len(f))
