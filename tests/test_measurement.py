import math
import unittest
from types import SimpleNamespace as Obj
import numpy as np
from analysis import KEYS, midpoint
from capture import InferenceClock, Smooth, refine_head, surface_mm, mesh_pitch, nose_pitch
from seated import Profile, back_outline


class Measurement(unittest.TestCase):
    def test_depth(self):
        mm=np.full((480,640),940.)
        mm[95:145,300:340]=815
        self.assertEqual(surface_mm(mm,.5,.25),815)
        self.assertEqual(surface_mm(mm,.5,.5),940)
        self.assertIsNone(surface_mm(mm,.5,145/480))
        self.assertIsNone(surface_mm(mm,0,.5))
        mm[228:253,305:335]=0
        self.assertIsNone(surface_mm(mm,.5,.5))

    def test_left_and_right(self):
        for side, sign in [('l', -1), ('r', 1)]:
            z = sign*.16
            result = Obj(pose_world_landmarks=Obj(landmark=[None]*11+[Obj(x=0,z=z), Obj(x=0,z=-z)]),
                         segmentation_mask=None)
            uv = dict.fromkeys(KEYS)
            uv['shoulder_'+side]=[.5+sign*.15,.3]
            uv['hip_'+side]=[.5,.7]
            s=Profile()
            m=s.measure(result,uv,(480,640),0)
            self.assertAlmostEqual(m['analysis']['trunk_deg'],math.degrees(math.atan(.5)))
            self.assertGreater(m['profile']['trunk'][2],0)
            self.assertIsNone(m['analysis']['neck_deg'])
            uv['hip_'+side]=None
            self.assertIsNone(s.measure(result,uv,(480,640),34)['analysis']['trunk_deg'])

    def test_outline(self):
        mask=np.zeros((480,640))
        mask[:,260:400]=1
        def bow():return back_outline(mask,[320,100],[320,350],1)
        self.assertAlmostEqual(bow()[0],0)
        for row in range(100,351):
            mask[row,260-round(20*math.sin((row-100)*math.pi/250)):260]=1
        self.assertGreater(bow()[0],2)
        mask[:,:300]=1
        self.assertIsNone(bow())

    def test_face_axis_keeps_center(self):
        rgb=np.zeros((480,640,3),dtype=np.uint8)
        world={'ear_l':[-.05,.21,-.03],'ear_r':[.05,.19,.03]}
        uv={'ear_l':[.6,.4],'ear_r':[.4,.4]}
        center=midpoint(world,'ear')
        points=[None]*264
        points[33]=Obj(x=.39,y=.48,z=.1)
        points[263]=Obj(x=.61,y=.48,z=.1)
        points[10]=Obj(x=.5,y=.25,z=.1)
        points[152]=Obj(x=.5,y=.75,z=.1)
        face=Obj(process=lambda roi:Obj(multi_face_landmarks=[Obj(landmark=points)]))
        self.assertEqual(refine_head(face,rgb,uv,world),0)
        self.assertEqual(midpoint(world,'ear'),center)
        self.assertEqual(world['ear_l'][1:],world['ear_r'][1:])

    def test_head_pitch_with_turn(self):
        for pitch in [-60,-25,0,20,65]:
            for turn in [-40,0,35]:
                t,p=math.radians(turn),math.radians(pitch)
                c,s=math.cos(t),math.sin(t)
                axis=[80*c,0,-80*s]
                top=Obj(x=.5,y=.1,z=.1)
                bottom=Obj(x=.5-.4*math.sin(p)*s,y=.1+.5*math.cos(p),z=.1-.4*math.sin(p)*c)
                self.assertAlmostEqual(mesh_pitch(axis,top,bottom,400,320),pitch)
        self.assertIsNone(mesh_pitch([80,0,0],top,top,400,320))

    def test_nose_fallback(self):
        nose=Obj(x=.575,y=.4,visibility=.99)
        result=Obj(pose_landmarks=Obj(landmark=[nose]),
                   pose_world_landmarks=Obj(landmark=[Obj(x=0,y=-.1,z=-.1)]))
        world={'ear_l':[-.07,0,0],'ear_r':[.07,0,0]}
        self.assertAlmostEqual(nose_pitch(result,{},world,(480,640)),45)
        for side, x in [('r',.575),('l',.425)]:
            nose.x=x
            uv={'ear_'+side:[.5,.5]}
            self.assertAlmostEqual(nose_pitch(result,uv,world,(480,640),side),45)
        nose.visibility=.1
        self.assertIsNone(nose_pitch(result,{},world,(480,640)))

    def test_no_stale_coordinates(self):
        s=Smooth()
        s.apply({'x':[2]},0)
        self.assertTrue(0<s.apply({'x':[0]},30)['x'][0]<2)
        self.assertIsNone(s.apply({'x':None},50)['x'])
        self.assertEqual(s.apply({'x':[4]},60)['x'],[4])

    def test_inference_clock_throttling(self):
        clock = InferenceClock()
        accepted_2hz = [t for t in range(0, 2000, 33) if clock.accept(t, 2)]
        self.assertEqual(len(accepted_2hz), 4)
        accepted_10hz = [t for t in range(2000, 3000, 33) if clock.accept(t, 10)]
        self.assertTrue(9 <= len(accepted_10hz) <= 11)
