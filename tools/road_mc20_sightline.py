"""Static sightline witness for the MC20 driver display, not a native image test.

Run with Python 3. All values are in body-space cm. Only three fixed eye
positions, three straightish steering rolls, and the specified screen
strokes are simulated. A passenger is expected to have partial natural
left-rim occlusion; the gear and right rev ruler must remain visible.
"""
import math
import re
from itertools import product
from pathlib import Path

P = Path(__file__).resolve().parents[1] / 'ue/Source/RaceSpectator'
CABIN = (P / 'RoadDb11Mc20Cabin.h').read_text(encoding='utf-8')
HOOD = (P / 'RoadMc20InstrumentBrow.h').read_text(encoding='utf-8')

def point(pattern, source):
    return tuple(map(float, re.search(pattern, source).groups()))

X, Y, Z = point(r'Gauge\(bool Mc\) \{ return Mc\?FVector\(([-.\d]+),([-.\d]+),([-.\d]+)\)', CABIN)
SLOPE, FACE = point(r'McLcdSlope=([.\d]+);\s*inline constexpr double McLcdDepth=([.\d]+);', HOOD)
SCREEN, BROW = point(r'FMath::Lerp\(([.\d]+),([.\d]+),Sat\(\(R-1\.\)/\.39\)\)', HOOD)
RADIUS = 15.65


def dot(a, b):
    return sum(x*y for x, y in zip(a, b))


def sub(a, b):
    return tuple(x-y for x, y in zip(a, b))


def dist_to_ray(p, eye, target):
    d = sub(target, eye)
    ap = sub(p, eye)
    t = min(1., max(0., dot(ap, d) / dot(d, d)))
    v = tuple(x-t*y for x, y in zip(ap, d))
    return math.sqrt(dot(v, v))


def wheel_frame(p, roll):
    x, y, z = p
    a = math.radians(roll)
    b = math.radians(-14.)
    y, z = math.cos(a)*y-math.sin(a)*z, math.sin(a)*y+math.cos(a)*z
    return (23.+math.cos(b)*x-math.sin(b)*z, -37.+y,
            74.+math.sin(b)*x+math.cos(b)*z)


def rim(roll):
    for deg in range(360):
        a = math.radians(deg)
        c, s = math.cos(a), math.sin(a)
        z = RADIUS * (c if c >= -.64 else -.64 + (c+.64)*.50)
        yield wheel_frame((.41*s, RADIUS*s, z), roll), 1.46*1.18


def spokes(roll):
    for side, n in product((-1., 1.), range(40)):
        f = n/39.
        yield wheel_frame((.32-.10*f, side*(4.8+(RADIUS-1.-4.8)*f), 1.+1.3*f), roll), 2.0*1.68


def lcd_point(v, h):
    return X+FACE+SLOPE*h-.78, Y+v, Z+h


def dash_z(x, y):
    """Invert the shallow station iteratively, matching the production Buck."""
    t, u = 0., y/66.
    for _ in range(10):
        t = (x-36.-6.25*u*u)/32.
        u = y/(66.+2.*max(0., min(1., t)))
    if t < 0. or t > 1.:
        return None
    bell = lambda v: math.exp(-v*v)
    press = 72.23+8.18*min(1.,1.6*t)+3.65*bell((u+.53)/.28)-6.03*u*u
    return press-1.75*bell((t-.145)/.161)*bell((u+.55)/.158)


def camera_checks(name, eye):
    gear = [lcd_point(y, z) for y, z in product((-.97, 0., .97), (-2.67, -.8, 1.07))]
    revs = []
    for k in range(18):
        u = -6.39+12.78*k/17.
        h = 1.66+1.11*(1.-(u/6.48)**2)
        for z in (h-1.12, h-(0. if k%3 == 0 else .25)):
            revs.append((u, lcd_point(u, z)))
    shelf_samples = []
    g, r, l = [], [], []
    for roll in (-5., 0., 5.):
        obstacles = list(rim(roll))+list(spokes(roll))
        def gap(p):
            return min(dist_to_ray(q, eye, p)-radius for q, radius in obstacles)
        g.extend(gap(p) for p in gear)
        for u, p in revs:
            (r if u >= 0 else l).append(gap(p))
    for p in gear+[p for u, p in revs if name!='passenger' or u>=0.]:
        for n in range(201):
            t = .81+.19*n/200.
            x,y,z = tuple(e+t*(a-e) for e, a in zip(eye,p))
            top = dash_z(x, y)
            if top is not None:
                shelf_samples.append(z-top)
    go, ro, lo, sh = min(g), min(r), min(l), min(shelf_samples)
    print(name, 'gear, right ruler, left ruler, dashboard ray cm:',
          *(round(v, 3) for v in (go, ro, lo, sh)))
    assert go > .32 and ro > .70 and sh > 1.2
    if name != 'passenger':
        assert lo > .70


if __name__ == '__main__':
    close = (-9., -37., 92.)
    geometric = (23.-close[0])/(X-close[0])
    new_face, new_brow = (v/RADIUS*geometric for v in (SCREEN,BROW))
    print('Near-axis width estimates', round(new_face,3), round(new_brow,3))
    assert abs(new_face-.458)<.035 and abs(new_brow-.581)<.035
    for name, p in {'driver_eye':(-20.,-37.,101.), 'driver_near':close,
                    'passenger':(-31.8,37.,102.36)}.items():
        camera_checks(name,p)
