"""Compact only near-coplanar measured web cells, preserving edges and width.
Strict .001cm output quantization; reject if actual collision proof changes.
"""
from formula_ax26_turn33_interpolation import *
from formula_ax26_wheel44_harness import strip

def compact(P):
 # Remove only inserted width midpoint samples if they remain within
 # 0.003cm of their original neighboring chord. Keep all near-curved
 # outer thigh and seat edge samples; stitch monotone row boundaries.
 keep=[]
 for row in P:
  # Actual failed compact seat front-edge pair at X56.196..56.686/
  # Y-10.681..-10.367/Z22.702..22.785: retain complete contact row,
  # plus measured rear exit and high curvature thigh patch.
  if ((row[:,0].max()>54.5 and row[:,0].min()<58 and row[:,2].max()>21 and row[:,2].min()<24.5 and abs(row[:,1]).max()>6.5)
      or (row[:,0].max()>28.7 and row[:,0].min()<30.2)
      or (row[:,0].max()>53.5 and row[:,0].min()<62 and row[:,2].max()>29.5 and row[:,2].min()<37.5 and abs(row[:,1]).max()>14.5)):
   keep.append(list(range(row.shape[0])));continue
  ids=set(range(0,row.shape[0],2))
  for j in range(1,row.shape[0]-1,2):
   a,b=row[j-1],row[j+1];v=b-a;L=float(v@v);u=float(np.clip((row[j]-a)@v/max(L,1.e-12),0,1))
   if np.linalg.norm(row[j]-(a+u*v))>.003:ids.add(j)
  keep.append(sorted(ids))
 out=[]
 for i in range(len(P)-1):
  a,b=keep[i],keep[i+1];j=k=0
  while j+1<len(a) or k+1<len(b):
   if j+1<len(a) and k+1<len(b) and a[j+1]==b[k+1]:
    A,B,C,D=P[i,a[j]],P[i,a[j+1]],P[i+1,b[k]],P[i+1,b[k+1]]
    out.extend([(A,B,C),(C,B,D)]);j+=1;k+=1
   elif j+1<len(a) and (k+1==len(b) or a[j+1]<b[k+1]):
    out.append((P[i,a[j]],P[i,a[j+1]],P[i+1,b[k]]));j+=1
   else:
    out.append((P[i,a[j]],P[i+1,b[k]],P[i+1,b[k+1]]));k+=1
 T=np.asarray(out)
 return T,len(strip(P))-len(T)

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';r=json.loads((p/'formula-ax26-anti-sub-conformal-anchor-proof.json').read_text());result={}
 for sg in ('-1','1'):
  P=np.rint(np.asarray(r[sg]['geometry_rows'])*1000)*.001;T,n=compact(P);old=len(strip(P))
  result[sg]={'before':old,'after':len(T),'reduced':n,'triangles':T.tolist()};print(sg,old,len(T),n,flush=True)
 (p/'formula-ax26-anti-sub-compact-proof.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()
