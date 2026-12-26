"""Original photo-informed lamp assemblies for the five race bodies.

All drawing coordinates are millimetres: lateral distance from centre, height
above the road, and stand-off from the local shell.  Positive depth is out.
All outputs join existing mesh/material batches; no actors per chip.
"""
from functools import lru_cache
import math

# Each front boundary is also the cutting die for the painted fascia.
# Coordinates lie in the lamp aperture plane, not in bonnet UV space.
FRONTS = {
    "crest": [(464,509),(476,544),(542,589),(674,619),(793,627),
              (844,606),(826,568),(773,526),(664,494),(531,480),(482,491)],
    "ridge": [(402,540),(431,564),(490,582),(593,604),(709,627),(851,646),(928,655),
              (930,622),(905,602),(884,560),(829,520),(734,507),(640,494),(548,492),
              (491,499),(434,518)],
    "mesa":  [(551,559),(571,587),(663,606),(831,631),(893,626),
              (877,556),(802,523),(643,508),(568,524)],
    "ion":   [(457,391),(498,421),(636,478),(768,513),(863,518),
              (843,486),(797,443),(698,407),(555,373),(480,373)],
}


def head_die(name):
    if name == "flare":
        return [(708+114*math.cos(i*math.tau/48),508+117*math.sin(i*math.tau/48))
                for i in range(48)]
    # Monotone hull followed by small quadratic corner rolls. Convexity here
    # matters: the actual shell is cut with oriented half-planes.
    points = sorted(FRONTS[name])
    def chain(seq):
        out=[]
        for x,y in seq:
            while len(out)>1:
                a,b=out[-2]; c,d=out[-1]
                if (c-a)*(y-b)>(d-b)*(x-a):
                    break
                out.pop()
            out.append((x,y))
        return out[:-1]
    corners=chain(points)+chain(reversed(points))
    die=[]
    for i,b in enumerate(corners):
        a,c=corners[i-1],corners[(i+1)%len(corners)]
        for t in (0.,.5,1.):
            die.append(tuple(q+.20*((p-q)*(1.-t)**2+(r-q)*t*t) for p,q,r in zip(a,b,c)))
    return die


def cut_headlamps(mesh,name,nose,cut):
    for side in (-1,1):
        points=[(.001*x*side,.001*y) for x,y in head_die(name)]
        if side<0:
            points.reverse()
        cut(mesh,points,0,1,nose-.47)


def project_on(tree,station,side,forward):
    """Ray-fit the whole optical stack, including the edge that meets paint."""
    from mathutils import Vector
    origin=station+forward*.70
    direction=Vector((-forward,0.,0.))
    @lru_cache(maxsize=None)
    def surface(x,y):
        hit=tree.ray_cast(Vector((origin,-side*x*.001,y*.001)),direction,1.72)[0]
        if hit is None:
            raise ValueError(f"Unsupported lamp seat: station={station} z={x} mm y={y} mm")
        return hit.x
    def pos(x,y,d):
        return surface(round(x,4),round(y,4))+forward*d*.001,-side*x*.001,y*.001
    return pos


def loft(rows,closed=True,cap=False):
    n=len(rows[0])
    verts=[p for row in rows for p in row]
    faces=[(i*n+j,i*n+(j+1)%n,(i+1)*n+(j+1)%n,(i+1)*n+j)
           for i in range(len(rows)-1) for j in range(n if closed else n-1)]
    if cap:
        k=len(verts)-n
        center=tuple(sum(p[d] for p in rows[-1])/n for d in range(3))
        verts.append(center)
        faces.extend((k+j,k+(j+1)%n,len(verts)-1) for j in range(n))
    return verts,faces


def guide(path,project,width,bottom,top,step=11.):
    """Sweep a rolled light pipe following the face (no screen-space glow)."""
    rows=[]
    for i,(a,b) in enumerate(zip(path,path[1:])):
        dx,dy=b[0]-a[0],b[1]-a[1]
        span=math.hypot(dx,dy)
        nx,ny=-dy/span*width*.5,dx/span*width*.5
        n=math.ceil(span/step)
        for j in range(int(i>0),n+1):
            x=a[0]+dx*j/n
            y=a[1]+dy*j/n
            rows.append([project(x+nx*t,y+ny*t,d) for t,d in
                         ((-1.,bottom),(-.92,top-.65),(-.53,top),
                          (.53,top),(.92,top-.65),(1.,bottom))])
    v,f=loft(rows,False)
    f.extend([tuple(reversed(range(6))),tuple(range(len(v)-6,len(v)))])
    return v,f


def front(name,side,nose,tree,add,parts):
    mask,metal,optic,light,glass=parts
    p=project_on(tree,nose,side,1)
    die=head_die(name)
    cx,cy=tuple(sum(q[i] for q in die)/len(die) for i in (0,1))
    # Sample long edges so curved fascia highlights do not jump over the lip.
    outline=[]
    for a,b in zip(die,die[1:]+die[:1]):
        n=math.ceil(math.dist(a,b)/16.)
        outline.extend(tuple(x+(y-x)*i/n for x,y in zip(a,b)) for i in range(n))
    def wrap(rows,cap=False):
        return loft([[p(cx+(x-cx)*s,cy+(y-cy)*s,d) for x,y in outline]
                     for s,d in rows],cap=cap)
    # A rubber seal overlaps the cut by ~3 mm; an actual cavity follows.
    # A die-scaled ring makes the wide end of a blade look like thick
    # marker pen. Roll a physical, tapered reveal along the contour normal.
    inboard, outboard, brow = {"crest":(3.4,4.5,1.15), "flare":(3.7,3.7,.35),
                              "ridge":(2.9,4.1,1.6), "mesa":(4.1,3.3,1.65),
                              "ion":(2.6,3.6,.85)}[name]
    reveal=[]
    for k,(x,y) in enumerate(outline):
        a,b=outline[k-1],outline[(k+1)%len(outline)]
        length=max(.0001, math.dist(a,b))
        nx,ny=(b[1]-a[1])/length,(a[0]-b[0])/length
        width=inboard+(outboard-inboard)*min(1.,max(0.,.5+(x-cx)/330.))
        width+=brow*max(0.,ny)
        reveal.append([p(x+nx*d,y+ny*d,h) for d,h in
                       ((width,-6.),(width,.3),(.65*width,1.45),(.1,2.35),
                        (-1.75,1.95),(-2.6,-.4),(-3.8,-8.))])
    add(*mask,loft(list(zip(*reveal))))
    depth={"crest":49.,"flare":59.,"ridge":46.,"mesa":45.,"ion":39.}[name]
    add(*optic,wrap([(.991,1.),(.958,-5.),(.917,-17.),(.875,-depth+5.),
                     (.831,-depth),(.650,-depth-2.),(.44,-depth-3.),(.20,-depth-5.)],True))
    add(*metal,wrap([(.956,-6.),(.944,-4.),(.927,-7.)]))
    # The clear cover has a returned edge, crown, and smooth normal field.
    crown={"crest":9., "flare":13.,"ridge":7.5,"mesa":7.,"ion":8.}[name]
    rows=[(.979,-3.),(.992,1.9)]
    rows.extend((.986*i/9,2.9+crown*(1.-(i/9)**2)) for i in range(9,0,-1))
    add(*glass,wrap(rows,True))
    def module(x,y,rx,ry,count=20):
        """Faceted nickel bowl, black separator, convex lit projector."""
        def stack(bands,cap=False):
            return loft([[p(x+rx*scale*math.cos(math.tau*i/count),
                            y+ry*scale*math.sin(math.tau*i/count),d)
                          for i in range(count)] for scale,d in bands],cap=cap)
        add(*optic,stack([(1.10,-depth),(1.10,-16.),(1.03,-12.),(.99,-13.)]))
        add(*metal,stack([(1.05,-13.),(.97,-11.),(.85,-12.),(.68,-20.),(.48,-26.)]))
        add(*light,stack([(.61,-23.),(.605,-14.),(.52,-10.),(.36,-8.),(.18,-6.8)],True))
    def blade(path,w):
        add(*metal,guide(path,p,w+4.5,-23.,-10.))
        add(*light,guide(path,p,w,-12.,-5.5))
    if name=="crest":
        blade([(572,501),(509,509),(494,522),(506,543),(557,572),
               (675,604),(788,613),(817,603)],9.)
        for k,(x,y) in enumerate(((578,538),(638,545),(700,557),(757,571))):
            module(x,y,22.,19.)
            add(*metal,guide([(x+19,y-19),(x+27,y+19)],p,4.,-30.,-12.))
    elif name=="flare":
        # MY26 four emitters, not the road model's single centre projector.
        for x in (666.,750.):
            for y in (465.,551.):
                module(x,y,32.,26.,24)
        add("front_lamp_recesses","M_GridLens",optic[2],wrap([(.856,-24.),(.848,-8.)]))
        add("front_lamp_recesses_bezels","M_Carbon",mask[2],wrap([(.920,-13.),(.847,-8.)]))
    elif name=="ridge":
        # Two boomerang running lights, each hooked over its own projector.
        for x,y in ((505,541),(711,549)):
            module(x,y,22.,18.)
        blade([(666,576),(638,574),(622,510)],13.)
        blade([(836,588),(808,586),(793,522)],13.)
    elif name=="mesa":
        for x,y in ((611,554),(670,560),(728,568),(784,574),(839,584)):
            for offset in (-14.,14.):
                module(x,y+offset,17.,11.,14)
    else:
        module(621,432,20.,14.)
        module(711,468,19.,14.)
        blade([(510,391),(616,406),(711,433),(794,492)],9.)
        blade([(711,433),(788,461),(821,489)],8.)


# Rear profiles are ruled through measured image landmarks; unlike the front,
# even narrow, concave returns have to keep the source skin uninterrupted.
# x (lateral), lower edge, upper edge, all mm.
TAIL_RAILS={
    "crest": [(289,683,698),(310,660,712),(358,643,718),(493,637,713),
              (620,639,707),(723,653,706),(792,672,717),(838,701,733),
              (850,717,729)],
    "flare": [(-853,743,757),(-810,711,777),(-693,710,771),(-494,718,769),
              (0,718,767),(494,718,769),(693,710,771),(810,711,777),(853,743,757)],
    "ridge": [(266,777,783),(323,747,786),(375,733,794),(453,728,805),(519,726,813),
              (613,721,820),(668,707,823),(724,686,825),(765,676,820),
              (795,682,818),(895,692,815),(985,720,810),(1050,742,790),(1112,757,767)],
    "mesa":  [(437,737,790),(453,703,818),(496,692,825),(752,699,830),
              (842,708,829),(877,730,809),(888,751,791)],
    "ion":   [(434,694,710),(490,679,723),(648,661,729),(733,636,736),
              (781,607,746),(840,611,737),(867,649,720),(870,660,685)],
}


def rear(name,side,tail,tree,add,parts):
    if name=="flare" and side<0:
        return  # one continuous, unsplit light pipe across the whole vehicle
    mask,shell,light,glass=parts
    p=project_on(tree,tail,side,-1)
    if name=="ridge":
        # The lamp runs forward along the side of the car, nearly parallel to
        # the projection. Beyond TURN millimetres across, x is unrolled: it
        # counts millimetres along the car from the corner. Depth is measured
        # along the skin normal on both faces.
        TURN=760.
        fit=p
        def station(x,y):
            for inboard in (0.,1.,2.,4.,7.):
                try:
                    return fit(x-inboard,y,0.)[0]
                except ValueError:  # deck edge or panel gap
                    pass
            raise ValueError(f"Unsupported tail lamp seat: z={x} mm y={y} mm")
        @lru_cache(maxsize=None)
        def seat(x,y):
            if x<=TURN:
                return station(x,y),-side*x*.001,y*.001
            goal=min(station(TURN,y)+(x-TURN)*.001,-1.880)
            lo,hi=TURN,850.
            for _ in range(22):
                mid=.5*(lo+hi)
                try:
                    ahead=station(mid,y) >= goal
                except ValueError:
                    ahead=True
                lo,hi=(lo,mid) if ahead else (mid,hi)
            return goal,-side*lo*.001,y*.001
        @lru_cache(maxsize=None)
        def normal(x,y):
            def near(dx,dy):
                try:
                    return seat(round(x+dx,3),round(y+dy,3))
                except ValueError:
                    return seat(x,y)
            a,b,c,d=near(-9.,0.),near(9.,0.),near(0.,-9.),near(0.,9.)
            u,v=[p-q for p,q in zip(b,a)],[p-q for p,q in zip(d,c)]
            n=(u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0])
            k=math.copysign(math.sqrt(sum(q*q for q in n)),-side*n[1] if x>TURN else -n[0])
            return tuple(q/k for q in n)
        def p(x,y,d):
            x,y=round(x,3),round(y,3)
            if d>0. and x>740.:
                # The coarse paint facets stand proud of the hollow under the
                # corner; carry the lower half of the lamp clear of them.
                f=max(0.,min(1.,(758.-y)/25.))*min(1.,(x-740.)/25.)*min(1.,max(0.,(1112.-x)/60.))
                d+=2.3*f
            return tuple(q+w*d*.001 for q,w in zip(seat(x,y),normal(x,y)))
    stations=TAIL_RAILS[name]
    # All rails touch the scanned triangulated surface, including the
    # inner seal below the paint. The lens ends at the upper return.
    sections=[]
    for i,(a,b) in enumerate(zip(stations,stations[1:])):
        count=math.ceil((b[0]-a[0])/(4. if name=="ridge" and 720.<a[0]<790. else 9.))
        for j in range(int(i>0),count+1):
            sections.append(tuple(u+(v-u)*j/count for u,v in zip(a,b)))

    def strip(profile):
        return loft([[p(x,lo+(hi-lo)*t+offset,depth)
                      for t,offset,depth in profile]
                     for x,lo,hi in sections],False)

    for t,sign in ((0.,1.),(1.,-1.)):
        ends = {"crest":(2.9,4.6), "flare":(2.7,3.6), "ridge":(3.7,4.8),
                "mesa":(4.5,3.4), "ion":(3.8,5.0)}[name]
        def edge(x,lo,hi):
            f = abs(x-stations[0][0])/(stations[-1][0]-stations[0][0])
            w = ends[0]+(ends[1]-ends[0])*f + .6*t
            return [p(x,lo+(hi-lo)*t+sign*offset,d) for offset,d in
                    ((-w,-9.),(-w,-1.5),(-.68*w,2.2),(.3,4.4),(2.1,4.),(4.3,.8))]
        add(*mask,loft([edge(*s) for s in sections],False))
    for x,lo,hi in (sections[0],sections[-1]):
        end=1. if x>stations[0][0] else -1.
        add(*mask,loft([[p(x+end*offset,lo+(hi-lo)*t,d)
                         for offset,d in ((3.,-9.),(3.,1.),(1.,4.),(-2.,4.),(-4.,1.))]
                        for t in (0.,.25,.5,.75,1.)],False))
    # Dark ground, extruded baffle and thin polished mould lines inside
    # the cover. These are never bound to the brake light material.
    add(*shell,strip([(i/8.,0.,1.15) for i in range(9)]))
    for t in (.14,.86):
        add(*mask,strip([(t,-1.,1.),(t,0.,3.1),(t,1.,1.)]))
    # The ridge lens turns up over the corner, so its shoulders stay fuller.
    shoulder,haunch,crown,led=(8.2,8.7,8.7,5.7) if name=="ridge" else (7.9,9.8,10.4,5.55)
    add(*glass,strip([(0.,0.,3.3),(.025,0.,6.),(.095,0.,shoulder),
                      (.25,0.,haunch),(.5,0.,crown),(.75,0.,haunch),
                      (.905,0.,shoulder),(.975,0.,6.),(1.,0.,3.3)]))

    def pipe(path,width,rim=5.):
        # Diffusing edge outside the light core catches reflections even at
        # zero pedal. Keep a real air gap below the transmissive outer lens.
        add(*shell,guide(path,p,width+rim,1.,2.9,7.))
        add(*light,guide(path,p,width,2.7,led,7.))

    if name=="crest":
        pipe([(328,683),(404,675),(545,672),(645,675),(735,684),(795,699),(828,716)],6.)
        for i in range(15):
            x=351.+i*29.
            y=671.+.00045*(x-527.)**2
            pipe([(x-6.,y-12.),(x+4.,y-1.)],9.)
    elif name=="flare":
        pipe([(-810,746),(-746,742),(-514,744),(514,744),(746,742),(810,746)],10.)
    elif name=="ridge":
        # Three thin tail lines. The top one runs round the corner, and a
        # stroke falls from it three times on the side. Fog block below.
        pipe([(310,772),(453,780),(606,786),(689,791),(724,801),(943,801),(827,702)],4.6)
        pipe([(323,767),(606,777),(696,779),(724,784),(738,797)],4.2)
        pipe([(336,762),(606,767),(735,769),(748,793)],4.2)
        pipe([(885,798),(799,695)],4.6,3.)
        pipe([(830,798),(768,687)],4.6,3.)
        pipe([(690,713),(762,711)],15.)
    elif name=="mesa":
        for x in (517.,656.,794.):
            pipe([(x+18,801),(x-7.,763),(x+16.,721)],23.)
    elif name=="ion":
        pipe([(473,703),(635,698),(745,697),(810,713),(842,684),(847,657)],11.)
        pipe([(745,697),(794,660),(812,633)],12.)

