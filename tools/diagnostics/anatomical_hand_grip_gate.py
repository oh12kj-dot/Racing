"""Exact pad contact gate shared by native hand authoring diagnostics.

A minimum distance from an arbitrary digit vertex is not evidence of a grip.
Use anatomical pad vertex identities calibrated on the unchanged source shell,
the measured rubber (not carbon or controls), and the pad-facing direction.
Full wheel/self/body triangle checks remain separate mandatory gates.
"""
import numpy as np

def nearest_surface(p, triangles):
    a,b,c=np.asarray(triangles).transpose(1,0,2)
    ab=b-a;ac=c-a;n=np.cross(ab,ac);nn=(n*n).sum(1);pp=p-a
    proj=p-((pp*n).sum(1)/np.maximum(nn,1e-15))[:,None]*n
    d=proj-a;r00=(ab*ab).sum(1);r01=(ab*ac).sum(1);r11=(ac*ac).sum(1)
    den=r00*r11-r01*r01
    u=(r11*(d*ab).sum(1)-r01*(d*ac).sum(1))/np.maximum(den,1e-15)
    w=(r00*(d*ac).sum(1)-r01*(d*ab).sum(1))/np.maximum(den,1e-15)
    dd=np.where((u>=0)&(w>=0)&(u+w<=1)&(nn>1e-15),((proj-p)**2).sum(1),np.inf)
    for x,y in ((a,b),(b,c),(c,a)):
        e=y-x;k=np.clip(((p-x)*e).sum(1)/np.maximum((e*e).sum(1),1e-15),0,1)
        g=x+k[:,None]*e;new=((p-g)**2).sum(1);mask=new<dd;dd[mask]=new[mask];proj[mask]=g[mask]
    i=int(dd.argmin())
    return proj[i],float(np.sqrt(dd[i]))

def anatomical_pad_metrics(vertices, faces, rubber_triangles, source_pad_ids):
    V=np.asarray(vertices);F=np.asarray(faces);T=V[F];out={}
    if set(source_pad_ids)!=set(('little','ring','middle','index','thumb')):
        raise ValueError('all five anatomical pad identities required')
    for name,pad in source_pad_ids.items():
        if not 0<=pad<len(V):raise ValueError('invalid anatomical pad vertex')
        p=V[pad];q,gap=nearest_surface(p,rubber_triangles)
        faces0=T[np.any(F==pad,axis=1)]
        norm=np.cross(faces0[:,1]-faces0[:,0],faces0[:,2]-faces0[:,0]).sum(0)
        if np.linalg.norm(norm)<1e-12:raise ValueError('degenerate anatomical pad normal')
        # At exact touching, direction from vertex to surface is undefined;
        # use a conservative unknown rather than treating it as a pass.
        dot=None if gap<1e-9 else float((norm/np.linalg.norm(norm))@((q-p)/gap))
        out[name]={'vertex':int(pad),'rubber_gap_cm':gap,'pad_normal_toward_rubber_dot':dot}
    return out

def geometric_grip_gate(pads, *, wheel_pairs, self_pairs, thigh_pairs):
    return bool(wheel_pairs==0 and self_pairs==0 and thigh_pairs==0 and all(
        d['rubber_gap_cm']<=.3 and d['pad_normal_toward_rubber_dot'] is not None
        and d['pad_normal_toward_rubber_dot']>0 for d in pads.values()))
