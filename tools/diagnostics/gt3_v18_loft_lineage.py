"""Recover exact pre-voxel loft branch identity for lower fused sleeve/torso."""
from gt3_style1_4_grounded_package import *
from scipy.spatial import cKDTree
from scipy.sparse import coo_matrix
N=14941;F=25000;v=m.vertices[:N];t=m.triangles[:F];base_nm=np.array(m.names)[m.joints[:N]]
B=lambda a:np.asarray(a)*[1,-1,1]
def loft(rows,n,hint=np.array([0.,1.,0.])):
 v=[]
 for i,(c,a,b,fold) in enumerate(rows):
  tangent=unit(rows[min(i+1,len(rows)-1)][0]-rows[max(i-1,0)][0]);u=unit(hint-tangent*np.dot(hint,tangent));w=unit(np.cross(tangent,u))
  for k in range(n):
   th=2*np.pi*k/n;wave=1+fold*(.62*np.sin(3*th+i*.83)+.25*np.sin(7*th-i*.27));v.append(c+u*(a*np.cos(th)*wave)+w*(b*np.sin(th)))
 f=[]
 for i in range(len(rows)-1):
  for k in range(n):
   a=i*n+k;b=i*n+(k+1)%n;f.extend([[a,b,b+n],[a,b+n,a+n]])
 for k in range(1,n-1):f.extend([[0,k+1,k],[(len(rows)-1)*n,(len(rows)-1)*n+k,(len(rows)-1)*n+k+1]])
 return B(np.array(v))[np.array(f)]
def span(a,b,rs):return [(a+(b-a)*x,100*y,100*z,w)for x,y,z,w in rs]
pel=B(r['pelvis']);shoulder=B(r['neck'])
tor=loft(span(pel,shoulder,[(-.155,.050,.042,0),(-.133,.101,.077,.008),(-.103,.133,.108,.010),(-.07,.157,.128,.015),(0,.174,.139,.025),(.12,.169,.128,.025),(.25,.153,.112,.028),(.34,.151,.112,.03),(.44,.158,.123,.02),(.56,.169,.133,.02),(.68,.178,.135,.016),(.80,.184,.123,.02),(.89,.190,.110,.02),(.96,.182,.101,.014),(1.015,.155,.088,.009),(1.065,.124,.077,.006),(1.105,.086,.063,0),(1.14,.060,.052,0)]),48)
shells={'T':tor}
for s in 'RL':
 sh=B(r['upperarm_'+s]);el=B(r['forearm_'+s]);wr=B(r['hand_'+s]);u=span(sh+(shoulder-sh)*.035,el,[(-.14,.020,.025,0),(-.10,.034,.043,.004),(-.055,.046,.054,.007),(0,.052,.059,.009),(.08,.055,.061,.014),(.17,.054,.059,.017),(.30,.051,.056,.018),(.46,.048,.053,.018),(.62,.046,.050,.021),(.76,.043,.047,.028),(.88,.044,.048,.075),(.96,.041,.044,.05),(.99,.039,.042,.04)])
 f=span(el,wr,[(.025,.040,.042,.045),(.10,.043,.045,.065),(.19,.046,.047,.05),(.30,.045,.047,.035),(.45,.041,.043,.03),(.60,.036,.039,.025),(.75,.032,.034,.018),(.90,.030,.029,.04),(1.05,.030,.027,0)])
 shells[s]=loft(u+f,32)
# Local exact finite source-face distance per query, restricted to closest
# source-triangle centroid shortlist; source primitive triangles small.
def distances(P,T):
 ix=cKDTree(T.mean(1)).query(P,k=32)[1];Q=T[ix];p=P[:,None,:];a,b,c=[Q[:,:,i]for i in range(3)];ab=b-a;ac=c-a;n=np.cross(ab,ac);nn=(n*n).sum(-1);d=((p-a)*n).sum(-1)/np.maximum(nn,1e-15);q=p-d[...,None]*n;z=q-a
 d00=(ab*ab).sum(-1);d01=(ab*ac).sum(-1);d11=(ac*ac).sum(-1);d20=(z*ab).sum(-1);d21=(z*ac).sum(-1);den=d00*d11-d01*d01
 u=(d11*d20-d01*d21)/np.maximum(den,1e-15);w=(d00*d21-d01*d20)/np.maximum(den,1e-15);best=np.where((u>=0)&(w>=0)&(u+w<=1)&(nn>1e-15),d*d*nn,np.inf)
 for x,y in ((a,b),(b,c),(c,a)):
  e=y-x;s=np.clip(((p-x)*e).sum(-1)/np.maximum((e*e).sum(-1),1e-15),0,1);best=np.minimum(best,((p-x-s[...,None]*e)**2).sum(-1))
 return np.sqrt(best.min(1))
eligible=np.sum(np.isin(base_nm,[x for x in m.names if x.startswith(('clavicle','upperarm','forearm')) or x in ('pelvis','spine_lower','spine_upper','chest')])*m.weights[:N],axis=1)>.5
ids=np.flatnonzero(eligible&(v[:,2]>15.)&(v[:,2]<45.)&(np.abs(v[:,1])>3.)&(v[:,0]>-27.)&(v[:,0]<28.))
D={k:distances(v[ids],tri)for k,tri in shells.items()};old={s:np.sum(np.isin(base_nm,[x for x in m.names if x.endswith('_'+s) and x.startswith(('clavicle','upperarm','forearm'))])*m.weights[:N],axis=1)for s in 'RL'}
scores={s:old[s].copy()for s in 'RL'};maxmix=np.clip((45.-v[ids,2])/4.0,0.,1.);maxmix=maxmix*maxmix*(3.-2.*maxmix)
for s in 'RL':
 source=np.clip(.5+(D['T']-D[s])/.9,0.,1.);side=v[ids,1]*(-1 if s=='R'else 1)>0;source=np.where(side,source,0.);scores[s][ids]=(1.-maxmix)*old[s][ids]+maxmix*source
# Source adjacency coherency, welded geometry same positional score. Only
# smooth the lower affected region, fixed outside and true shoulder.
_,first,inv=np.unique(np.round(v,5),axis=0,return_index=True,return_inverse=True);edges=np.unique(np.sort(np.concatenate([inv[t[:,[0,1]]],inv[t[:,[1,2]]],inv[t[:,[2,0]]]]),axis=1),axis=0);e=np.concatenate([edges,edges[:,::-1]]);adj=coo_matrix((np.ones(len(e)),(e[:,0],e[:,1])),shape=(len(first),len(first))).tocsr();deg=np.asarray(adj.sum(1)).ravel();mask=np.isin(first,ids)
for s in 'RL':
 val=scores[s][first]
 for _ in range(2):val=np.where(mask,.72*val+.28*(adj@val)/np.maximum(deg,1),val)
 scores[s]=val[inv]
 rec=np.flatnonzero((scores[s]>.5)!=(old[s]>.5));print(s,'branch changed',len(rec),'z bounds',v[rec].min(0),v[rec].max(0),flush=True)
# Verify source surface distances on exact affected contact vertices.
out=dict(near_source_percentile={k:np.percentile(a,[10,50,90]).tolist()for k,a in D.items()},cross_label_vertices={s:int(np.sum((scores[s]>.5)!=(old[s]>.5)))for s in 'RL'},ids=len(ids),limitations='Exact pre-voxel silhouette source loft recreated from known dimensions; corrected interface not yet adopted.')
(p/'gt3-v18-loft-lineage-proof.json').write_text(json.dumps(out,indent=2));np.savez_compressed(p/'gt3-v18-loft-branch-scores.npz',R=scores['R'],L=scores['L'],ids=ids,distT=D['T'],distR=D['R'],distL=D['L'])
print(out,flush=True)
