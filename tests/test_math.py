import copy
import math
import unittest
from types import SimpleNamespace as Obj

from analysis import CASES, KEYS, Session, analyze
from capture import Basis, extract


class PoseContract(unittest.TestCase):
    def test_notion(self):
        s = Session()
        self.assertEqual(len(CASES), 9)
        for key, case in CASES.items():
            with self.subTest(key=key):
                result = s.push(case['frame'])['analysis']
                self.assertEqual(set(result), set(case['expected']))
                for field, expected in case['expected'].items():
                    if isinstance(expected, list):
                        self.assertLess(math.dist(result[field], expected), .001)
                    elif isinstance(expected, (int, float)):
                        self.assertAlmostEqual(result[field], expected, delta=.01 if field.endswith('deg') else .001)
                    else:
                        self.assertEqual(result[field], expected)

    def test_invalid(self):
        for key, value in [('space', 'pixel'), ('scale', 'mm'), ('v', 2), ('source', 'invalid'), ('t_ms', -1)]:
            with self.assertRaises(ValueError):
                analyze({**CASES['forward']['frame'], key: value})
        f = copy.deepcopy(CASES['forward']['frame'])
        f['points']['ear_l'][1] = math.nan
        with self.assertRaises(ValueError):
            analyze(f)

    def test_loss(self):
        f = copy.deepcopy(CASES['forward']['frame'])
        for side in 'lr':
            f['points']['ear_'+side] = [0, 0, 0]
        a = analyze(f)
        self.assertEqual(a['state'], 'partial')
        self.assertIsNone(a['ratio'])
        f['points']['shoulder_r'] = None
        output = Session().push(f)
        self.assertEqual(output['analysis']['state'], 'lost')
        self.assertFalse(any(output['frame']['points'].values()))

    def test_time(self):
        s=Session()
        for key in ['forward','forward','vertical']:
            result=s.push(CASES[key]['frame'])
            if key=='forward' and result:
                self.assertEqual(result['analysis']['t_ms'],1000)
        self.assertIsNone(result)
        self.assertIsNone(s.push(CASES['forward']['frame']))

    def test_visibility(self):
        values = [Obj(x=.5,y=.5,z=0,visibility=.95) for _ in range(33)]
        values[23].x = 1.25
        values[8].visibility = .02
        pose=Obj(landmark=values)
        uv,w=extract(Obj(pose_landmarks=pose,pose_world_landmarks=pose))
        self.assertIsNone(uv['ear_r'])
        self.assertIsNone(w['hip_l'])
        self.assertEqual(sum(x is not None for x in uv.values()),4)

    def test_fixed_heading(self):
        for angle in [0, 15, -30, 30, 45, -45, 90, 135, 180, -170]:
            c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
            def transform(v):
                if v is None:
                    return None
                x, y, z = v
                return [c*x-s*z+.12, y+.45, s*x+c*z-.46]
            b=Basis()
            for i, case in enumerate(CASES.values()):
                p=case['frame']['points']
                w={k:transform(v) for k,v in p.items()}
                if i==0:
                    for t in range(11):
                        self.assertEqual(analyze(b.apply(w,t))['state'],'lost')
                packet=b.apply(w,11+i)
                for k in KEYS:
                    if p[k] is not None:
                        self.assertLess(math.dist(p[k],packet['points'][k]), 1e-6)
                    else:
                        self.assertIsNone(packet['points'][k])
                self.assertEqual(analyze(packet)['state'],case['expected']['state'])

if __name__ == '__main__':
    unittest.main()
