"""The physical wheel envelope in the body-at-rest coordinate frame (metres)."""
from dataclasses import dataclass
import math


@dataclass(frozen=True)
class Wheelhouse:
    x: float
    z: float
    radius: float
    width: float
    bump: float
    steer: float

    def roof_at(self, x, z, sill):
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
