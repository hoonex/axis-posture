"""Local smoke test for the integrated webcam. Count signals without saving frames."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from app import Worker
from capture import devices

if __name__=='__main__':
    device=next(d for d in devices() if (d['astra'] if '--astra' in sys.argv else 'integrated' in d['name'].lower()))
    worker=Worker(device,False,False)
    try:
        mesh=nose=neck=dark=0
        for i in range(60):
            m=worker.output.get(timeout=25)
            assert 'error' not in m,m.get('error')
            assert not m['jpg'] and not m['depth']
            dark+=int(m['dark'])
            mesh+=int(m['pitch']['mesh'] is not None)
            nose+=int(m['pitch']['nose'] is not None)
            neck+=int(all(m['frame']['points'][k] for k in ['ear_l','ear_r','shoulder_l','shoulder_r']))
            if i==0:start=m['frame']['t_ms']
        print(device['name'],'60 frames, mesh',mesh,'nose',nose,'neck',neck,'dark',dark,'fps',round(59000/(m['frame']['t_ms']-start),1))
    finally:
        worker.close()
        assert not worker.proc.is_alive()
