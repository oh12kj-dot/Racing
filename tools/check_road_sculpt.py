"""Repo-only check of the sculpted road-car bodies (RoadSculpt<Car>.inl). No UE needed.

Unpacks each generated file the way RoadSculpt.h does and checks that it is
intact: sizes and counts match the header line, indices are in range, normals
are valid, and the body has the size recorded in docs/car-references.
"""
from pathlib import Path
import re
import sys
import zlib
import numpy as np

UE = Path(__file__).resolve().parents[1]/'ue/Source/RaceSpectator'
ORDER = ['paint', 'black', 'gloss', 'carbon', 'satin', 'mesh', 'inlet', 'gap', 'smoke', 'steel', 'white', 'tail', 'amber', 'hide', 'red', 'glass', 'lens', 'redlens', 'stop', 'sky', 'blue', 'silver']
BODY = ('paint', 'black', 'gloss', 'carbon', 'satin')
# x min, x max, half width with the door mirrors, top (cm)
SIZE = {
    'Supra': (-212.3, 218.4, 94.3, 127.5),
    'Z': (-219.7, 219.6, 92.9, 130.5),
    'Mustang': (-244.1, 238.6, 99.7, 138.9),
    'M2': (-238.6, 220.7, 100.5, 143.3),
    'Cayman': (-213.3, 222.8, 94.6, 127.2),
    'R8': (-207.2, 230.7, 100.2, 124.1),
    'Gtr': (-233.2, 226.1, 96.0, 136.5),
    'Civic': (-228.7, 230.9, 101.5, 139.7),
    'Gr86': (-215.9, 210.5, 103.0, 128.2),
    'Zr1': (-248.3, 236.0, 102.6, 136.3),
    'Camaro': (-242.5, 240.6, 96.5, 133.0),
    'Db11': (-233.1, 242.3, 101.0, 128.3),
    'Mc20': (-227.1, 243.2, 104.6, 122.2),
}
# nominal length and height (cm; DB11 AMR, MC20 and the heights of GR86 and ZR1 are not traced to a document in this repo). The recorded sizes above are copied from an export, so they cannot show that the export itself was wrong; these can.
REAL = {'Supra': (438.1, 129.3), 'Z': (438.0, 131.6), 'Mustang': (481.1, 139.7), 'M2': (458.0, 140.3), 'Cayman': (440.5, 127.6), 'R8': (443.0, 124.0), 'Gtr': (471.0, 137.0),
        'Civic': (459.5, 140.5), 'Gr86': (426.5, 131.0), 'Zr1': (472.2, 123.5), 'Camaro': (483.1, 132.8), 'Db11': (475.0, 129.0), 'Mc20': (466.9, 122.1), 'F296': (456.5, 118.7),
        'Lt765': (460.0, 118.5),      # photographs solve to 118.5-119 cm against the published 115.7
        'Revuelto': (494.7, 116.0), 'Charger70': (529.6, 137.6)}  # Charger raised over its larger tyres; published 134.6
CARS = ('Supra', 'Z', 'Mustang', 'M2', 'Cayman', 'R8', 'Gtr', 'Civic', 'Gr86', 'Zr1', 'Camaro', 'Db11', 'Mc20', 'F296', 'Lt765', 'Revuelto', 'Charger70')


def unpack(raw):
    at = 0

    def take(n):
        nonlocal at
        assert at+n <= len(raw), 'data ends early'
        at += n
        return np.frombuffer(raw, np.uint8, n, at-n)

    def i16(n):
        b = take(2*n).astype(np.int64)
        z = b[:n] | b[n:] << 8
        d = z >> 1 ^ -(z & 1)
        return (np.cumsum(d)+32768) % 65536-32768

    def i32(n):
        b = take(4*n).astype(np.int64).reshape(4, n)
        z = b[0] | b[1] << 8 | b[2] << 16 | b[3] << 24
        return np.cumsum(z >> 1 ^ -(z & 1))

    parts = []
    for name in ORDER*2:
        nv, nt = np.frombuffer(take(8).tobytes(), '<i4')
        assert nv >= 0 and nt >= 0, 'negative count'
        if not nv and not nt:
            continue
        p = np.stack([i16(nv) for _ in range(3)], 1)/100
        n = np.stack([i16(nv) for _ in range(2)], 1)
        parts.append((name, p, n, i32(3*nt)))
    assert at == len(raw), 'bytes left over'
    return parts


def check(car):
    text = (UE/f'RoadSculpt{car}.inl').read_text(encoding='utf-8')
    want = tuple(map(int, re.search(r'(\d+) vertices, (\d+) triangles', text).groups()))
    words = re.search(r'%sPacked\[\]=\{(.*?)\};' % car, text, re.S)[1]
    packed = np.array([int(w, 16) for w in re.findall(r'(0x[0-9a-f]+)ull', words)], '<u8').tobytes()
    size, plain = map(int, re.search(r'FSculptBody %s=\{%sPacked,(\d+),(\d+),' % (car, car), text).groups())
    raw = zlib.decompress(packed[:size])
    assert len(raw) == plain, f'unpacked size {len(raw)}, header says {plain}'
    parts = unpack(raw)
    got = (sum(len(p) for _, p, _, _ in parts), sum(len(t)//3 for *_, t in parts))
    assert got == want, f'counts {got}, header says {want}'
    for name, p, n, t in parts:
        assert len(t) == 0 or (t.min() >= 0 and t.max() < len(p)), f'{name}: index out of range'
        assert np.abs(n).max(initial=0) <= 8191, f'{name}: bad normal'
    assert {'paint', 'glass', 'lens', 'tail', 'stop'} & {p[0] for p in parts} >= {'paint', 'glass', 'stop'}, 'a finish is missing'
    v = np.concatenate([p for name, p, _, _ in parts if name in BODY])
    box = (v[:, 0].min(), v[:, 0].max(), np.abs(v[:, 1]).max(), v[:, 2].max())
    long, high = box[1]-box[0], v[np.abs(v[:, 0]) < 60][:, 2].max()   # height at the cabin, without wings
    assert -.04 < long/REAL[car][0]-1 < .05 and abs(high/REAL[car][1]-1) < .04, f'length {long:.1f}, height {high:.1f}, published {REAL[car]}'
    if car in SIZE:
        assert np.allclose(box, SIZE[car], atol=.06), f'body {np.round(box, 1)}, recorded {SIZE[car]}'
    print(f'{car}: {got[0]} vertices, {got[1]} triangles, x {box[0]:.1f}..{box[1]:.1f}, half width {box[2]:.1f}, top {box[3]:.1f}: OK')


if __name__ == '__main__':
    bad = 0
    for car in CARS:
        try:
            check(car)
        except (AssertionError, TypeError, zlib.error) as e:
            bad += 1
            print(f'{car}: FAIL {e}')
    sys.exit(bad > 0)
