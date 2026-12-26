"""GT3 closure radii, wing landings and under-bumper tunnels.

Model metres. The cuts belong to the existing skins; these helpers don't add
actors or attach geometry to a single world-space photograph.
"""
from math import cos, sin, pi, exp


def ease(t):
    t = max(0., min(1., t))
    return t*t*(3.-2.*t)


# The longitudinal offset at the centre, outer corner and lamp-side return.
# Positive X is the front of the car. Keep each quarter's transverse joint
# aft of the radiator cutout, ahead of the lights, and clear of the stays.
BREAKS = {
    "crest": ((.116,.066,-.029), (-.087,-.054,.028)),
    "flare": ((.157,.122,-.022), (-.115,-.041,.045)),
    "ridge": ((.088,.108,.019), (-.059,-.082,.023)),
    "mesa":  ((.144,.074,-.012), (-.091,-.064,.039)),
    "ion":   ((.269,.174,-.018), (-.133,-.056,.016)),
}


def break_line(name, front, rear):
    """Move the panel intersection, not the surface height or width."""
    def route(x, u, v):
        joint = front if x>0. else rear
        if abs(x-joint) >= .426 or v < .52:
            return x
        root, mid, tip = BREAKS[name][int(x<0.)]
        t = abs(u)
        bend = root + (mid-root)*ease(t/.47) + (tip-mid)*ease((t-.47)/.39)
        return x + bend*ease(1.-abs(x-joint)/.426)*ease((v-.52)/.42)
    return route


def quarter_samples(well, step):
    """Concentrate X stations at the two nearly vertical arch tangencies."""
    radius = well.radius + (.044 if well.steer else .020)
    roll = .030 if well.steer else .023
    # Uneven arc-length sampling near the return causes a triangular hole
    # through the sidewall. Use the same longitudinal section for all rows.
    n = max(17, round(1.02/step))
    for k in range(n+1):
        yield well.x + radius*sin((k/n-.5)*pi)
    for side in (-1,1):
        for q in (.35,.72,1.):
            yield well.x + side*(radius+q*roll)


def wing_plinth(tree, vector, name, x, z, rear):
    """Flanged saddle riveted into the deck under each vertical wing plate."""
    half_width = {"crest":.047, "flare":.038, "ridge":.044,
                  "mesa":.059, "ion":.053}[name]
    half_length = (rear+.091)*.5
    cx = x - rear*.5
    n = 24
    verts, faces = [], []
    for scale,rise in ((1.,-.008),(.998,.002),(.936,.005),(.75,.006),(.58,.012)):
        for k in range(n):
            theta = k*2*pi/n
            dx, dz = cos(theta), sin(theta)
            dx = dx*abs(dx)**-.30 if dx else 0.
            dz = dz*abs(dz)**-.30 if dz else 0.
            xx, zz = cx+half_length*scale*dx, z+half_width*scale*dz*(.92+.08*dx)
            hit = tree.ray_cast(vector((xx,-zz,1.7)),vector((0.,0.,-1.)))[0]
            if hit is None or hit.z < .6:
                raise ValueError((name,"unsupported wing shoe",xx,zz))
            verts.append((xx,-zz,hit.z+rise))
    for i in range(4):
        faces.extend((i*n+k,i*n+(k+1)%n,(i+1)*n+(k+1)%n,(i+1)*n+k)
                     for k in range(n))
    faces.extend((tuple(range(n)),tuple(reversed(range(n*4,n*5)))))
    return verts, faces


# Height of diffuser exit at centre; outside rise; how far the two rails
# stand out from the rear fascia; lateral position of the inlet to the bend.
EXIT = {
    "crest": (.180,.059,.089,.045,.62),
    "flare": (.172,.034,.067,.048,.46),
    "ridge": (.276,.000,.045,-.060,.40),
    "mesa":  (.182,.083,.130,.072,.67),
    "ion":   (.148,.108,.125,.049,.53),
}


def exit_shape(name, body_point, tail, half):
    """Actual aft lip and upswept returns, relative to each bumper section."""
    height,rise,proud,span,breakpoint = EXIT[name]

    def shape(t):
        a = abs(t)
        upsweep = ease((a-breakpoint)/(1.-breakpoint))
        rx, ry, rz = body_point(tail,.858*t,.072+upsweep*.074)
        y = height + rise*(.25*a*a+.75*upsweep)
        x = rx - proud*(1.-upsweep) - span*upsweep
        if name == "ridge":
            # Flat tray edge, level across the car, running in under the
            # open bumper instead of being folded up to a closed apron.
            x = tail + .040 + .060*a**3
            return (x,y,t*half), (x+.20,y-.012,.985*t*half)
        return (x,y,t*half), (rx,ry,rz)
    return shape


def arch_press(name, t, x, v, axle, beam, z):
    # Blend the return into the fender rather than pinching all the
    # longitudinal highlights into the changing clearance envelope.
    active = ease((.475-abs(abs(x)-axle))/.107)*ease((t-.954)/.028)
    if not active:
        return z
    nose, tail, shoulder = {
        "GT Crest": (.007,.009,.27), "GT Flare": (.009,.011,.33),
        "GT Ridge": (.006,.008,.22), "GT Mesa": (.008,.010,.25),
        "GT Ion": (.004,.005,.18),
    }[name]
    rise = nose if x>0 else tail
    # Convex sheet over an inward-facing lip. Keep the stamped ledge
    # broad around the hub and terminate it before the opening's feet.
    wall = beam - .003 + rise*exp(-((v-shoulder)/.186)**2)
    wall -= .010*ease((.18-v)/.18) + .005*ease((v-.38)/.33)
    blend = active*ease((.825-v)/.325)
    return z*(1.-blend) + wall*blend*(1. if z>0. else -1.)
