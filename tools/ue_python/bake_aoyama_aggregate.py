"""Bake a seamless, original (not photo-extracted) dry track aggregate map.

R: bias-free albedo/roughness noise. G/B: signed local height slopes. RGB are
linear data sampled with hardware mip/anisotropic filtering. The same small
resource is reused at two world-space scales.
"""
import argparse
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw


def noise_grid(rng, size, count):
    grid = rng.random((count, count), dtype=np.float32)
    i = np.arange(size, dtype=np.float32) * count / size
    a = i.astype(int)
    b = (a + 1) % count
    t = i-a
    t *= t * (3-2*t)
    blend_x = grid[:, a]*(1-t)+grid[:, b]*t
    return blend_x[a]*(1-t[:,None])+blend_x[b]*t[:,None]


def chips(rng, size, count):
    """Periodic cleaved grains with dark narrow gaps at the binder."""
    axis=np.arange(size,dtype=np.float32)*count/size
    base=axis.astype(np.int32)
    local=axis-base.astype(np.float32)
    seeds=.1+.8*rng.random((count,count,3),dtype=np.float32)
    nearest=np.full((size,size),8,dtype=np.float32)
    second=nearest.copy()
    shade=nearest.copy()
    for j in (-1,0,1):
        for i in (-1,0,1):
            cells=seeds[((base+j)%count)[:,None],(base+i)%count]
            dx=local-i-cells[:,:,0]
            dy=local[:,None]-j-cells[:,:,1]
            d=dx*dx+dy*dy
            second=np.minimum(second,np.maximum(nearest,d))
            shade=np.where(d<nearest,cells[:,:,2],shade)
            nearest=np.minimum(nearest,d)
    edge=np.clip((np.sqrt(second)-np.sqrt(nearest))*6.,0.,1.)
    return edge*(.58+.45*shade)*np.clip(1.08-.48*nearest,0,1)


def gravel_bed(size):
    """Loose particles have individual sizes, faces and spacing, not shared cell edges."""
    rng=np.random.default_rng(342779)
    stones=Image.new("L",(size,size),99)
    draw=ImageDraw.Draw(stones)
    for _ in range(33500):
        x,y=rng.uniform(0,size,2)
        angle=rng.uniform(0,np.pi)
        scale=size*rng.uniform(.0013,.0067)
        u=scale*np.array([np.cos(angle),np.sin(angle)])
        v=u[::-1]*[-1,1]*rng.uniform(.48,.99)
        theta=np.arange(6)*np.pi/3+rng.uniform(-.26,.26,6)
        radius=rng.uniform(.77,1.14,6)
        hull=np.outer(radius*np.cos(theta),u)+np.outer(radius*np.sin(theta),v)
        luma=rng.uniform(84,195)
        for cx in ([x,x+size] if x<10 else [x,x-size] if x>=size-10 else [x]):
            for cy in ([y,y+size] if y<10 else [y,y-size] if y>=size-10 else [y]):
                a=(hull+[cx,cy]).round().astype(int)
                draw.polygon([tuple(pt) for pt in a],fill=int(luma))
                draw.polygon([tuple(pt) for pt in a[:3]],fill=int(luma*.80))
    return np.asarray(stones)/255.+(rng.random((size,size))-.5)*.18


def detail(size=1024):
    """R: patches and seals over 43 m. G: gravel over 2.4 m. B: cut grass over 2.7 m."""
    rng=np.random.default_rng(121378)
    repairs=Image.new('L',(size,size),128)
    pen=ImageDraw.Draw(repairs)
    for _ in range(27):
        x,y=rng.uniform(.095,.905,2)
        w,h=rng.uniform(.006,.053),rng.uniform(.009,.074)
        tilt=rng.uniform(-.3,.3)
        points=[(int(size*(x+a*w+b*tilt*h)),int(size*(y+b*h)))
                for a,b in [(-1,-.97),(.94,-1),(1,.97),(-.98,1)]]
        pen.polygon(points,fill=int(rng.choice([56,74,81,184,190])),outline=20,width=max(1,size//600))
    # Hairline cracks and sealed seams: dark thin lines with occasional branches.
    for _ in range(72):
        path=rng.uniform(.10,.90,2)
        angle=rng.uniform(0,6.28)
        points=[tuple((path*size).astype(int))]
        for k in range(int(rng.integers(8,24))):
            a=angle+rng.normal(0,.34)
            path+=np.array([np.cos(a),np.sin(a)])*rng.uniform(.001,.008)
            points.append(tuple((path*size).astype(int)))
            if k==5 and rng.random()<.55:
                side=angle+rng.choice([-1,1])*rng.uniform(.7,1.2)
                b=path.copy()
                branch=[tuple((b*size).astype(int))]
                for _ in range(int(rng.integers(3,9))):
                    b+=np.array([np.cos(side),np.sin(side)])*rng.uniform(.001,.005)
                    branch.append(tuple((b*size).astype(int)))
                pen.line(branch,fill=16,width=max(1,size//640))
        pen.line(points,fill=14,width=max(2,size//512))
    gravel=gravel_bed(size)
    blades=Image.new('L',(size,size),125)
    pen=ImageDraw.Draw(blades)
    for x,y,r,a in rng.random((29000,4)):
        dx=int((a-.46)*size*.022)
        dy=int((.002+r*.011)*size)
        px,py=int(x*size),int(y*size)
        for u in ([px,px+size] if px<abs(dx) else [px,px-size] if px+abs(dx)>=size else [px]):
            for v in ([py,py-size] if py+dy>=size else [py]):
                pen.line([(u,v),(u+dx,v+dy)],fill=int(21+r*213),width=max(1,size//512))
    tufts=np.asarray(blades)/255.+.48*(noise_grid(rng,size,86)-.5)
    return np.rint(np.clip(np.stack((np.asarray(repairs)/255.,gravel,tufts),2),0,1)*255).astype(np.uint8)


def bake(size=1024, seed=120261211):
    rng=np.random.default_rng(seed)
    broad=noise_grid(rng,size,17)
    medium=noise_grid(rng,size,61)
    grain=noise_grid(rng,size,167)
    grit=noise_grid(rng,size,381)
    micro=rng.random((size,size),dtype=np.float32)
    # Comparatively dark binder between uneven, rounded light grit. The
    # mixture does not rely on synthetic world-space checker grids.
    aggregate=.64*chips(rng,size,149)+.36*np.clip((grain-.29)*1.50,0,1)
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
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "worktree"))
    import content_lock
    content_lock.require(a.output.parent)  # build/distribution is one for all work folders (docs/worktrees.md)
    a.output.parent.mkdir(parents=True,exist_ok=True)
    Image.fromarray(b).save(a.output)
    Image.fromarray(bake(a.size, seed=120261215)).save(a.output.with_name("T_AoyamaServiceAggregate.png"))
    surfaces=detail(a.size)
    Image.fromarray(surfaces).save(a.output.with_name("T_AoyamaDetail.png"))
    # Grass has its own filtered albedo and relief rather than reusing asphalt.
    leaf=surfaces[:,:,2].astype(np.float32)/255.
    gx=(np.roll(leaf,1,1)-np.roll(leaf,-1,1))*.55
    gy=(np.roll(leaf,1,0)-np.roll(leaf,-1,0))*.55
    grass=np.rint(np.clip(np.stack((leaf,.5+gx,.5+gy),axis=2),0,1)*255).astype(np.uint8)
    Image.fromarray(grass).save(a.output.with_name("T_AoyamaGrass.png"))
    print(a.output,a.size,"albedo mean",round(float(b[:,:,0].mean())/255,4))
