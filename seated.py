"""Lateral seated view. Use image pixels, never inferred depth for the angles."""
import math

from analysis import angle
from capture import Smooth


def back_outline(mask, shoulder, hip, facing):
    """Sample the posterior silhouette normal to the trunk, excluding its ends."""
    if mask is None:
        return None
    import numpy as np
    a, b = np.asarray(shoulder), np.asarray(hip)
    dx, dy = b-a
    size = math.hypot(dx, dy)
    if size < 85 or dy < .45*size:
        return None
    # Each row starts inside the torso and runs toward the back.
    centers = a + np.linspace(.10, .86, 25)[:, None]*(b-a)
    normal = np.array([-dy, dx])*facing
    samples = centers[:, None] + np.linspace(0, .55, 111)[None, :, None]*normal
    x, y = np.rint(samples).astype(int).transpose(2, 0, 1)
    valid = (x >= 0) & (x < mask.shape[1]) & (y >= 0) & (y < mask.shape[0])
    outside = np.zeros_like(valid)
    outside[valid] = mask[y[valid], x[valid]] < .5
    edge = outside.argmax(axis=1)
    # Reject gaps, clipping, arm-sized jumps and implausible widths.
    if edge.min() < 9 or edge.max() > 102 or np.max(np.abs(np.diff(edge))) > 11:
        return None
    if not np.all(outside[np.arange(len(edge)), edge+3]):
        return None
    width = np.convolve(edge*.005, [.25,.5,.25], mode='valid')
    arc = width-np.linspace(width[0], width[-1], len(width))
    # Central bow relative to chord, as a percentage of shoulder-to-hip length.
    bow = float(100*np.mean(arc[6:-6]))
    line = centers[1:-1]+width[:, None]*normal
    return bow, (line/[mask.shape[1], mask.shape[0]]).tolist()


class Profile:
    def __init__(self):
        self.side = None
        self.smooth = Smooth()

    def measure(self, result, uv, shape, t):
        h, w = shape[:2]
        side = None
        if result.pose_world_landmarks:
            p = result.pose_world_landmarks.landmark
            dx, dz = p[11].x-p[12].x, p[11].z-p[12].z
            # Only accept near-lateral views. Depth selects a side, never an angle.
            if abs(dz) > max(.12, 1.45*abs(dx)):
                side = 'r' if dz > 0 else 'l'
        if side and side != self.side:
            self.__init__()
            self.side = side
        facing = 1 if side == 'r' else -1
        def point(name):
            v = uv[name+'_'+side] if side else None
            return [v[0]*w, v[1]*h] if v else None
        s, e, b = map(point, ('shoulder','ear','hip'))
        def axis(start, end, minimum):
            if start and end and math.dist(start,end) >= minimum and start[1] > end[1]:
                return [0, start[1]-end[1], facing*(end[0]-start[0])]
        neck, trunk = axis(s,e,15), axis(b,s,55)
        outline = back_outline(result.segmentation_mask, s, b, facing) if trunk else None
        values = self.smooth.apply(dict(neck=neck, trunk=trunk,
                                        bow=[outline[0]] if outline else None), t)
        neck, trunk, bow = values.values()
        # Only unit directions are passed to the renderer. No synthetic far joint.
        def unit(v):
            return [d/math.hypot(*v) for d in v] if v else None
        nz = unit(neck)[2] if neck else None
        return dict(profile=dict(side=side, neck=unit(neck), trunk=unit(trunk),
                                 bow=bow[0] if bow else None,
                                 contour=outline[1] if outline else None),
                    analysis=dict(source='lateral', t_ms=t, neck_deg=angle(neck),
                                  trunk_deg=angle(trunk), relative_deg=angle(neck,trunk),
                                  state='ok' if neck and trunk else 'partial' if neck or trunk else 'lost',
                                  ratio=abs(nz) if neck else None,
                                  support_xz=[0,-math.copysign(1,nz)] if nz else None))
