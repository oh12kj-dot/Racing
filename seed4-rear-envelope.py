from math import *
def ahead(v,a,t):
 t=min(t,v/a)
 return v*t-.5*a*t*t
def rear_em(ego,rear,g,ae,ar,lag=.48):
 def bounds(t):
  xe=ahead(ego,ae,t)
  j=min(lag,t); ar_pre=2.
  xj=rear*j+.5*ar_pre*j*j
  return g+xe-xj-ahead(rear+ar_pre*j,ar,max(0,t-j))
 return min((bounds(q*.005),q*.005) for q in range(600))
def rear_matching(ego,rear,g,separate=1.9):
 return g+(ego-rear)*separate-min(separate,separate)**2
for t,ve,vr,g,ae,ar in [
 (375.8,13.45,14.47,7.35,10.82,10.89),
 (376.4,12.99,13.61,7.42,10.86,10.62),
 (377.0,12.61,12.85,7.44,10.90,10.59),
 (377.6,12.86,12.15,7.50,10.98,10.62),
]:
 print(t,'matched:',round(rear_matching(ve,vr,g),2),'em conservative:',rear_em(ve,vr,g,ae,.82*ar),'em peers use full:',rear_em(ve,vr,g,ae,ar))
