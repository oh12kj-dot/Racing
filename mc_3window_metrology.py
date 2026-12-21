from PIL import Image,ImageDraw
from pathlib import Path
import numpy as np
F=Path('../racing-sol-road-metrology/refs/mc_hero_mc20_hero_desktop.jpg');S=Path('../racing-sol-road-metrology/whole-r8/mc_side_basis.jpg')
# sparse bright ridgeline manually identified; snap only high-contrast chromeless pixel ridges within local 1.6 px normal band.
top=np.array([(678.3,427.6),(691.7,424.6),(705.4,425.5),(716.5,428.0),(725.0,432.5),(729.3,439.8),(732.0,460.8),(730.1,464.3),(716.8,469.0),(701.0,475.0),(696.3,477.2),(692.5,475.8),(674.0,466.0),(661.5,458.9),(660.5,456.0),(665.5,441.0),(670.2,429.9)])
# central 2D carrier frame, normalized to apparent flange. Outer rim reference from axle-local ellipse.
fc=np.array([694.4,502.7]);fb=np.array([[67.1,9.1],[-8.5,-77.5]])
sc=np.array([192.2,159.4]);sb=np.array([[35.5,-.5],[.5,-34.5]])
def solve(pt,C,B):return np.linalg.solve(B,(pt-C).T).T
def proj(pt,C,B):return pt@B.T+C
T=solve(top,fc,fb)
def rot(t):
 a=np.radians(t); return np.array([[np.cos(a),np.sin(a)],[-np.sin(a),np.cos(a)]])
def ring(a,T=T):return T@rot(a)
side_t=np.array([(181.,129.0),(186.5,126.6),(193.5,125.6),(202.5,126.8),(209,129.5),(210.7,135),(211.3,141.5),(208.0,143.7),(200.0,145.5),(193.1,148),(188.5,146.8),(181.3,143.6),(175.8,140.5),(175.1,138.0),(178.,130.)])
side_l=np.array([(165,153),(168,151.8),(175,157.3),(181.6,163.7),(183.5,182.4),(176.2,184.5),(172.5,185.3),(166,181.4),(161.5,174.5),(158.4,162),(159.2,158.0)])
side_r=np.array([(199.2,163.8),(202,160.5),(216.2,153.2),(219,154.0),(225,163.0),(222.8,173.2),(217.3,181.1),(209.1,188.1),(198.0,183.7),(198.0,179.)])
# Primary near-side plane rather than forcing one foreshortened hero ellipse.
# Clicks below are made on the original side photo enlarged exactly 4x; pixel-centre shift <0.5 original px.
side_t=np.array([(120,70),(128,63),(149,59),(173,56),(197,57),(221,62),(240,69),(249,75),(253,111),(253,125),(245,132),(210,143),(183,151),(177,152),(149,139),(120,125),(110,118),(110,109),(115,87)],float)/4+np.array([148.,111.])
top=np.array([(164,66),(183,58),(205,55),(228,56),(252,60),(279,67),(297,77),(306,92),(312,124),(313,154),(307,165),(277,174),(246,184),(220,191),(210,191),(187,178),(168,167),(144,153),(140,144),(144,124),(153,91)],float)/2.5+np.array([615.,403.])
T=solve(side_t,sc,sb)
def ring(a,T=T):return T@rot(a)
def dens(P):
 return np.concatenate([a+(b-a)*np.arange(16)[:,None]/16 for a,b in zip(P,np.roll(P,-1,0))])
def err(mark,curve):
 return float(np.sqrt(np.mean(np.min(np.sum((mark[:,None]-curve[None,:])**2,2),axis=1))))
out=[]
for deg in np.arange(-16,16,.25):
 cuts=[proj(dens(ring(a+deg)),sc,sb) for a in [0,120,240]]
 out.append((round(err(top,proj(dens(ring(deg)),fc,fb)),4),deg))
best,phase=min(out)
print('independent forequarter phase/RMS',phase,best,'unseen pentagons',[[round(err(l,proj(dens(ring(n)),sc,sb)),2) for n in [120,240]] for l in [side_l,side_r]])
print('R/r',np.linalg.norm(T,axis=1).max(),np.linalg.norm(T,axis=1).min());print(T.round(4).tolist())
# display projection in two originals, no photographic fill pasted into geometry.
can=Image.new('RGB',(640,334))
for j,(I,C,B,ph,box) in enumerate([(F,fc,fb,phase,(621,416,768,581)),(S,sc,sb,0.,(148,114,234,200))]):
 im=Image.open(I).convert('RGB');d=ImageDraw.Draw(im)
 for k in [0,120,240]:
  w=proj(dens(ring(k+ph)),C,B); d.line([tuple(z) for z in w],fill='#00ff88',width=1)
 im=im.crop(box).resize((302,320));can.paste(im,(j*318,0))
can.save('mc_3cut_projection.jpg')
np.savez('mc_3windows.npz',poly=T,fit=top,check=np.array(side_t),check_l=side_l,check_r=side_r)
