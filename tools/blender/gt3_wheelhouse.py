"""The physical wheel envelope in the body-at-rest coordinate frame (metres)."""
from dataclasses import dataclass
from functools import cached_property
import math


@dataclass(frozen=True)
class Wheelhouse:
    x: float
    z: float
    radius: float
    width: float
    bump: float
    steer: float

    def hidden_roof_at(self, x, z, sill):
        # Swept radial tread and shoulder, including suspension bump. Seek the
        # highest point of the tyre intersection with this longitudinal station.
        dx, dz = abs(x-self.x), z-self.z
        tyre = self.radius + .026
        tread = self.width*.5 + .047
        if dx > tyre+tread*.5+.07 or abs(dz) > tread+tyre*.5+.07:
            return sill
        h = self.radius+self.bump+.010
        roof = sill
        # Use mirrored steering extremes for both sides. UV/mid-fender movement
        # stays conservative because the tested volume includes a rolled lip margin.
        for deg in range(-6,7):
            theta = self.steer*deg/6
            c,b = math.cos(theta),math.sin(theta)
            lon,lat = dx*c+dz*b,-dx*b+dz*c
            side = max(abs(lat)-tread,0.)
            radial = max(abs(lon)-tyre,0.)
            if side==0. and radial==0.:
                roof = max(roof,h + math.sqrt(max(0.,tyre*tyre-lon*lon)))
            elif side<.062 and radial<.057:
                # Soft return into bonnet/underbody. No discontinuous V-shaped
                # cap at the mathematically vertical outer edge of a cylinder.
                p = max(side/.062,radial/.057)
                edge_taper=(1.-p)*(1.-p)*(1.+2.*p)
                y=h+math.sqrt(max(0.,tyre*tyre-lon*lon))
                roof = max(roof,sill+edge_taper*(y-sill))
        return roof


    @cached_property
    def steering_samples(self):
        n=16 if self.steer else 1
        return tuple((math.cos(angle),math.sin(angle)) for angle in
                     (self.steer*k/n for k in range(-n,n+1) if self.steer or k==0))

    def skirt_at(self, x, sill):
        # The visible arch is one continuous elliptical curve and a rounded
        # return at the ends, not a silhouette of several boxy steering poses.
        # The inner panel is cut separately using the actual tyre shoulder.
        span=self.radius+(.044 if self.steer else .020)
        dx=abs(x-self.x)
        roll=.030 if self.steer else .023
        if dx>=span+roll:
            return sill
        hub=self.radius+.012
        rise=self.radius+.014+(self.bump-.037)
        if dx<span:
            return hub+rise*math.sqrt(1.-(dx/span)**2)
        q=(dx-span)/roll
        return sill+(hub-sill)*(1.-q)**2*(1.+2.*q)

    def roof_at(self, x, z, sill, outer=False):
        # Approximate the same rounded slick PROFILE used by the Blender tyre;
        # a cylinder wrongly treats the outer sidewall as tall as the tread.
        # A little more fitting allowance is kept on the hidden liner.
        dx, dz = abs(x-self.x), z-self.z
        width=self.width*.5
        extra_y=.006 if outer else .009
        extra_w=.004 if outer else .009
        tail=.018 if outer else .038
        if dx > self.radius+.12 or abs(dz)>width+self.radius*.5+.07:
            return sill
        h = self.radius+self.bump+.003
        radius=self.radius
        roof=sill
        for c,b in self.steering_samples:
            lx,ly=dx*c+dz*b,-dx*b+dz*c
            w=max(0.,abs(ly)-extra_w)/width
            # These linear sections bound the molded, rounded tread. Near
            # maximum width the radius declines quickly towards the sidewall.
            if w<=.47:r=radius
            elif w<=.79:r=radius*(.996-.016*(w-.47)/.32)
            elif w<=.96:r=radius*(.980-.025*(w-.79)/.17)
            elif w<=1.:r=radius*(.955-.038*(w-.96)/.04)
            else:r=radius*.917
            r+=extra_y
            over=max(abs(lx)-r,(w-1.)*width,0.)
            if over>=tail:continue
            q=over/tail
            rise=math.sqrt(max(0.,r*r-lx*lx))
            roof=max(roof,sill+(h+rise-sill)*(1.-q)**2*(1.+2.*q))
        return roof


def wheelhouses(spec):
    d,s,m = spec["dimensions"],spec["suspension"],spec["mass"]
    stop=s["travel_up"]
    progressive=s.get("progressive",.5)
    lock=spec.get("steering",{}).get("max_steer_angle",.5)
    wells=[]
    for axle,sign,dist in (("front",1,m["distribution_front"]),("rear",-1,1.-m["distribution_front"])):
        t=spec["tyre"][axle]
        rate=s["spring_rate_"+axle]
        load=m["total_kg"]*9.81*dist*.5
        a=progressive*rate/stop
        static=(2.*load/(rate+math.sqrt(rate*rate+4.*a*load))) if a>0. else load/rate
        wells.append(Wheelhouse(sign*d["wheelbase"]*.5,d["track_"+axle]*.5,
                                   t["radius"],t["width"],stop-static,lock if sign>0 else 0.))
    return tuple(wells)
