"""Bake a seamless, original (not photo-extracted) dry track aggregate map.

R: bias-free albedo/roughness noise. G/B: signed local height slopes. RGB are
linear data sampled with hardware mip/anisotropic filtering. The same small
resource is reused at two world-space scales.
"""
import argparse
from pathlib import Path
import numpy as np
from PIL import Image


def noise_grid(rng, size, count):
    grid = rng.random((count, count), dtype=np.float32)
    i = np.arange(size, dtype=np.float32) * count / size
    a = i.astype(int)
    b = (a + 1) % count
    t = i-a
    t *= t * (3-2*t)
    blend_x = grid[:, a]*(1-t)+grid[:, b]*t
    return blend_x[a]*(1-t[:,None])+blend_x[b]*t[:,None]


def bake(size=1024):
    rng=np.random.default_rng(120261211)
    broad=noise_grid(rng,size,17)
    medium=noise_grid(rng,size,61)
    grain=noise_grid(rng,size,167)
    grit=noise_grid(rng,size,381)
    micro=rng.random((size,size),dtype=np.float32)
    # Comparatively dark binder between uneven, rounded light grit. The
    # mixture does not rely on synthetic world-space checker grids.
    aggregate=np.clip((grain-.29)*1.50,0,1)
    exposed=np.clip((grit-.56)*2.36,0,1)
    albedo=.50+.27*(broad-.5)+.26*(medium-.5)+.36*(aggregate-.5)+.17*(exposed-.36)+.07*(micro-.5)
    h=.24*medium+.50*aggregate+.31*grit+.11*micro
    gx=(np.roll(h,1,axis=1)-np.roll(h,-1,axis=1))*.96
    gy=(np.roll(h,1,axis=0)-np.roll(h,-1,axis=0))*.96
    return np.round(np.clip(np.stack([albedo,.5+gx,.5+gy],2),0,1)*255).astype(np.uint8)


if __name__=="__main__":
    ap=argparse.ArgumentParser()
    ap.add_argument("output", type=Path)
    ap.add_argument("--size", type=int, default=1024)
    a=ap.parse_args()
    if a.size<512 or a.size&(a.size-1):
        ap.error("size must be a power of 2 and at least 512")
    b=bake(a.size)
    a.output.parent.mkdir(parents=True,exist_ok=True)
    Image.fromarray(b).save(a.output)
    print(a.output,a.size,"albedo mean",round(float(b[:,:,0].mean())/255,4))
