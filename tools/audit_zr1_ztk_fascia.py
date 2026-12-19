"""Compile the actual ZTK press/mesh methods with scalar-compatible vector and buffer types.
Compare five source mesh landmarks with four photographic views. No engine, GPU, image download,
SciPy or calibrated-camera claim is required; a C++17 compiler is needed. Stock coordinates
are frozen historic analytical correspondences, not a restatement of a current desktop binary.
"""
from pathlib import Path
import subprocess
import argparse, json, math, shutil, tempfile
args=argparse.ArgumentParser(description=__doc__)
args.add_argument('--compiler',help='C++17 compiler (cl in a VS developer prompt, clang++ or g++)')
args.add_argument('--dump',type=Path,help='optional output of the compile-time mesh witness')
args=args.parse_args()
scratch=tempfile.TemporaryDirectory(); ev=Path(scratch.name);repo=Path(__file__).resolve().parents[1];src=repo/'ue/Source/RaceSpectator'
def txt(n):return (src/n).read_text(encoding='utf-8-sig')
g=txt('RoadGmArt.h');c=txt('RoadCarGrid.cpp');mesh=txt('SpectatorBodyMesh.h');t=txt('RoadZrFrontForm.inl');sec=txt('RoadSectionLines.h')
def part(s,start,end):return s[s.index(start):s.index(end,s.index(start))]
shim=r'''
#include <cmath>
#include <vector>
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <initializer_list>
using int32=int;
#define UE_ARRAY_COUNT(x) (sizeof(x)/sizeof((x)[0]))
#define PI 3.14159265358979323846
#define UE_DOUBLE_PI PI
using std::swap;
template<class T> void Swap(T&a,T&b){swap(a,b);}
template<class T> struct TArray:std::vector<T>{using std::vector<T>::vector;void AddUnique(T a){if(std::find(this->begin(),this->end(),a)==this->end())this->push_back(a);}void Sort(){std::sort(this->begin(),this->end());}int Num()const{return (int)this->size();}void Add(T v){this->push_back(v);}void Append(std::initializer_list<T> p){this->insert(this->end(),p);}};
struct MATH{
 template<class T>static T Min(T a,T b){return std::min(a,b);}template<class T> static T Max(T a,T b){return std::max(a,b);}
 template<class T>static T Clamp(T a,T l,T h){return std::min(h,std::max(l,a));}template<class T>static T Lerp(T a,T b,double t){return a+(b-a)*t;}
 static int CeilToInt(double a){return static_cast<int>(std::ceil(a));}
 static double Sqrt(double a){return sqrt(a);}static double Sign(double a){return (a>0)-(a<0);}static double Abs(double a){return std::abs(a);}static double Exp(double a){return exp(a);}static double Pow(double a,double b){return pow(a,b);}static double Sin(double a){return sin(a);}static double Cos(double a){return cos(a);}
};using FMath=MATH;
struct FVector2D{double X,Y;FVector2D(double a=0,double b=0):X(a),Y(b){}};
struct FVector{double X,Y,Z;FVector(double a=0,double b=0,double c=0):X(a),Y(b),Z(c){};FVector operator+(FVector b)const{return {X+b.X,Y+b.Y,Z+b.Z};}FVector operator-(FVector b)const{return {X-b.X,Y-b.Y,Z-b.Z};}FVector operator-()const{return {-X,-Y,-Z};}FVector operator*(double s)const{return {X*s,Y*s,Z*s};}FVector operator/(double s)const{return (*this)*(1./s);}void operator+=(FVector b){*this=*this+b;}void operator/=(double s){*this=*this/s;}
 static double DotProduct(FVector a,FVector b){return a.X*b.X+a.Y*b.Y+a.Z*b.Z;}static FVector CrossProduct(FVector a,FVector b){return {a.Y*b.Z-a.Z*b.Y,a.Z*b.X-a.X*b.Z,a.X*b.Y-a.Y*b.X};}double SizeSquared()const{return DotProduct(*this,*this);}FVector GetSafeNormal()const{double n=sqrt(SizeSquared());return n>1e-10?(*this)/n:FVector();}static const FVector ZeroVector;};
FVector operator*(double n,FVector a){return a*n;}const FVector FVector::ZeroVector={0,0,0};const FVector X(1,0,0),Y(0,1,0),Z(0,0,1);
struct FColor{int id; constexpr FColor(int val=0):id(val){} constexpr FColor(int r,int g,int b,int a):id(r>40?4:5){} operator int() const {return id;}};const FColor Carbon=2,Inlet=3,Ice=6,Steel=7;
struct FMesh{TArray<FVector>P,N;TArray<int>I,C;void Vertex(FVector p,FVector n,FColor c){P.Add(p);N.Add(n);C.Add(c);}
'''
shim+=part(mesh,'        void Tri(','        static double Round(')+part(mesh,'        template <typename F>\n        void Patch(','        // Shared radial loops')+part(mesh,'        void Line(','        UProceduralMeshComponent* Install(')+' };\n'
shim+=part(c,'    double Sat(','    #include "RoadGlassSeat.h"')+part(c,'    struct FPress','    static void DressCorner')+part(c,'    enum class EPressFace','    // Cut horizontal rows')+part(c,'    template<typename Surface,typename F>','    template<typename Coach,typename F>\n    static void PressPanel')
shim+='namespace BodyBuck{'+part(sec,'    inline double Slope(','    struct FRun\n')+'}\n'
shim+='struct OpticalWitness{FMesh Polycarbonate,Reflectors;void Projector(FMesh&,FVector,FVector,double){} /* projector furnishing not under test */};struct GM {OpticalWitness Optics; bool Zr=true; FColor Paint{1};FMesh M;'+part(g,'    struct Station {','    #include "RoadZr1Fascia.inl"')+t+txt('RoadZr1Fascia.inl')+part(g,'    FVector PressedBase(double Q,double U,double V) const','    struct Aperture {')+'};\n'
shim=shim.replace('#include "RoadZr1Closures.inl"',txt('RoadZr1Closures.inl'))
shim+=r'''int main(){GM c;c.ZrFrontFascia();c.ZrFrontSplitter();
for(int k=0;k<c.M.P.Num();k++){auto p=c.M.P[k],n=c.M.N[k];printf("v %.6f %.6f %.6f %d %.5f %.5f %.5f\n",p.X,p.Y,p.Z,c.M.C[k],n.X,n.Y,n.Z);}
for(int k=0;k<c.M.I.Num();k+=3)printf("f %d %d %d\n",c.M.I[k],c.M.I[k+1],c.M.I[k+2]);
for(double a:{-1.,-.604,-.481,0.})for(double h:{0.,.006,.498,.75,1.}){auto p=c.ZrMouth(a,h);printf("m %.3f %.3f %.7f %.7f %.7f\n",a,h,p.X,p.Y,p.Z);}

for(int i=0;i<4;i++){
 double t=(i<2?1.:.79),a=(i==1||i==2)?c.ZrCheekSplit(t):0.;auto p=c.ZrCheekSkin(-1,t,a);
 printf("cheek %d %.7f %.7f %.7f\n",i,p.X,p.Y,p.Z);
}
for(double s:{-1.,1.}) for(double t:{.83,.89,.95}){
 double r=c.ZrCheekSplit(t),e=.0001;
 auto f=[&](double h,double a){return c.ZrCheekSkin(s,h,c.ZrCheekSplit(h)+a);};
 auto z=f(t,0),u=(f(t+e,0)-f(t-e,0))/(2.*e),l=(z-f(t,-e))/e,b=(f(t,e)-z)/e;
 auto n1=FVector::CrossProduct(l,u).GetSafeNormal()*s,n2=FVector::CrossProduct(b,u).GetSafeNormal()*s;
 double ang=std::acos(FMath::Clamp(FVector::DotProduct(n1,n2),-1.,1.))*180./PI;
 printf("facet %.0f %.2f %.5f %.5f %.5f\n",s,t,ang,n1.X,n2.X);
 if(ang<5.||ang>90.||n1.X<0.||n2.X<0.)return 9;
}

double seam=0.,mirror=0.,minCheekNormal=1.e20;
for(int j=0;j<=240;j++){
 double t=j/120.,lo=c.ZrPortU(FMath::Min(1.,t)),
    vi=t<=1.?FMath::Lerp(c.ZrFloorV(lo),c.ZrBrowV(lo),t):FMath::Lerp(c.ZrBrowV(lo),1.,t-1.),
    vo=t<=1.?FMath::Lerp(c.ZrFloorV(1.),c.ZrBrowV(1.),t):FMath::Lerp(c.ZrBrowV(1.),1.,t-1.);
 for(double side:{-1.,1.}){
  seam=FMath::Max(seam,std::sqrt((c.ZrCheekSkin(side,t,0.)-c.Skin(c.Nose,side*lo,vi)).SizeSquared()));
  seam=FMath::Max(seam,std::sqrt((c.ZrCheekSkin(side,t,1.)-c.Skin(c.Nose,side,vo)).SizeSquared()));
 }
 for(int k=0;k<=40;k++){
  double a=k/40.;auto v=c.ZrCheekSkin(1.,t,a),other=c.ZrCheekSkin(-1.,t,a);
  mirror=FMath::Max(mirror,std::sqrt((v-FVector(other.X,-other.Y,other.Z)).SizeSquared()));
  if(j==0||j==240){double u=FMath::Lerp(lo,1.,a);auto target=c.Skin(c.Nose,u,j==0?c.ZrFloorV(u):1.);
   seam=FMath::Max(seam,std::sqrt((v-target).SizeSquared()));}
  if(j>0&&j<240&&k>0&&k<40){
   auto ds=c.ZrCheekSkin(1.,t,a+.00002)-c.ZrCheekSkin(1.,t,a-.00002),dt=c.ZrCheekSkin(1.,t+.00002,a)-c.ZrCheekSkin(1.,t-.00002,a);
   minCheekNormal=FMath::Min(minCheekNormal,FVector::CrossProduct(ds,dt).GetSafeNormal().X);
  }
 }
}
printf("seams %.7f %.7f %.5f\n",seam,mirror,minCheekNormal);
if(seam>.00001||mirror>.00001||minCheekNormal<=0.)return 10;

for(int j=0;j<=120;j++) {
 auto p=c.ZrMouth(-1.,j/120.); printf("rail %.9f %.7f %.7f %.7f\n",j/120.,p.X,p.Y,p.Z);
}
{ const auto top=c.ZrImpactBlock(0.,0.),base=c.ZrImpactBlock(0.,1.),vane=c.ZrCrossVane(0.,PI);
 printf("impact %.4f %.4f %.4f %.4f %.4f %.4f\n",top.X,top.Z,base.X,base.Z,vane.X,vane.Z);
 if(std::abs(top.X-231.3)>1.8||std::abs(top.Z-40.9)>1.8||
    std::abs(base.X-226.)>2.3||std::abs(base.Z-33.35)>2.3||
    std::abs(base.X-vane.X)>2.5||std::abs(base.Z-vane.Z)>2.5)return 12;
}
{auto p=c.Skin(215.5222788,-0.0029015,1.); printf("hood 0 %.7f %.7f %.7f\n",p.X,p.Y,p.Z);}
{auto p=c.Skin(209.4804665,-0.1487806,1.); printf("hood 1 %.7f %.7f %.7f\n",p.X,p.Y,p.Z);}
{auto p=c.Skin(211.7610670,-0.1987635,1.); printf("hood 2 %.7f %.7f %.7f\n",p.X,p.Y,p.Z);}
{auto p=c.Skin(204.1618367,-0.3517368,1.); printf("hood 3 %.7f %.7f %.7f\n",p.X,p.Y,p.Z);}
// End rows collapse to a *single bonded point*, not a conveniently nearest optical vertex.
for(double sign:{-1.,1.}){
 const auto& L=c.ZrFrontLightRows[UE_ARRAY_COUNT(c.ZrFrontLightRows)-1];
 auto w=c.ZrLampBounds(L.X); if(std::abs(w.X-w.Y)>1e-9) return 5;
 auto p=c.Skin(L.X,sign*w.X,1.);printf("ap %.0f %.7f %.7f %.7f\n",sign,p.X,p.Y,p.Z);
}
for(double q:{171.,180.,195.,215.,231.7})for(double u:{-.995,-.92,-.5,0.,.5,.92,.995})for(double v:{.01,.15,.65,.85,1.}){auto p=c.Skin(q,u,v);printf("s %.3f %.3f %.3f %.7f %.7f %.7f\n",q,u,v,p.X,p.Y,p.Z);}

// The deck and lens are physically generated by the production source. Check stereo
// symmetry and actual UV form on the optical surface, not interior die coordinates.
c.ZrFormedFrontDeck();
auto& lens=c.Optics.Polycarbonate; int badNormals=0,wrongWinding=0,active=0;
for(int i=0;i<lens.P.Num();i++){auto n=lens.N[i];if(n.SizeSquared()>1e-8){active++;if(n.Z<=0.)badNormals++;}}
for(int i=0;i<lens.I.Num();i+=3){int a=lens.I[i],b=lens.I[i+1],d=lens.I[i+2];
 auto area=FVector::CrossProduct(lens.P[b]-lens.P[a],lens.P[d]-lens.P[a]);
 if(FVector::DotProduct(area,lens.N[a]+lens.N[b]+lens.N[d])>1e-8)wrongWinding++;
}
// Tri() deliberately emits clockwise winding against an outward vertex normal in UE.
double minDeckArea=1e30;
for(int j=0;j<=100;j++)for(int k=0;k<=80;k++){
 double q=172.+(231.67-172.)*j/100.,u=.995*(-1.+2.*k/80.);
 auto a=c.Skin(q,u,1.),dx=(a-c.Skin(q-.002,u,1.))/.002,dy=(a-c.Skin(q,u-.00002,1.))/.00002;
 minDeckArea=FMath::Min(minDeckArea,FVector::CrossProduct(dx,dy).Z);
}
printf("opt %d %d %d %d %d %.7f\n",lens.P.Num(),lens.I.Num()/3,active,badNormals,wrongWinding,minDeckArea);
if(lens.P.Num()<100||active<.95*lens.P.Num()||badNormals||wrongWinding||minDeckArea<=0.)return 8;
}'''
(ev/'mesh_fixture.cpp').write_text(shim,encoding='utf-8')

cc=args.compiler or shutil.which("cl") or shutil.which("clang++") or shutil.which("g++")
if not cc: raise SystemExit("Run from the VS x64 Native Tools prompt, or pass --compiler clang++/g++")
exe=ev/("witness.exe" if __import__('os').name=='nt' else 'witness')
if Path(cc).stem.lower()=='cl':
    cmd=[cc,"/nologo","/EHsc","/std:c++17","/O1","mesh_fixture.cpp","/Fe"+str(exe)]
else: cmd=[cc,"-std=c++17","-O1","mesh_fixture.cpp","-o",str(exe)]
subprocess.run(cmd,cwd=ev,check=True);raw=subprocess.check_output([str(exe)],text=True)
if args.dump:args.dump.write_text(raw,encoding="utf8")
v=[];mouth={};apices={};cheek={}
for line in raw.splitlines():
    w=line.split()
    if w[0]=='seams':print(f'Cheek boundaries {w[1]} cm max; mirror {w[2]} cm; min outward-normal X {w[3]}')
    if w[0]=='cheek':cheek['ABCD'[int(w[1])]]=list(map(float,w[2:]))
    if w[0]=='facet':print(f'Flank {w[1]} station {w[2]}: facet-normal break {w[3]} degrees')
    if w[0]=='opt':print(f'Actual bonded optical shell: {w[1]} vertices, {w[2]} triangles, {w[4]} bad outward normals, {w[5]} winding disagreements; min sampled hood projected area {w[6]}')
    if w[0]=='ap':apices[float(w[1])]=list(map(float,w[2:]))
    if w[0]=='v':v.append(list(map(float,w[1:4])))
    if w[0]=='m':mouth[tuple(map(float,w[1:3]))]=list(map(float,w[3:]))
pts={"centre_brow":mouth[0.,1.],"upper_corner":mouth[-1.,1.],"outboard_knee":mouth[-1.,.75],
     "outboard_floor":mouth[-1.,0.],"split_centre":v[-896+36],"fin_root":v[-896-186+1],"fin_tip":v[-896-186+21]}
data=json.loads((repo/"docs/road-metrology/r8/zr1-ztk-fascia-survey.json").read_text(encoding="utf-8"))
dot=lambda a,b:sum(x*y for x,y in zip(a,b))
minus=lambda a,b:[x-y for x,y in zip(a,b)]
unit=lambda a:[x/math.sqrt(dot(a,a)) for x in a]
cross=lambda a,b:[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]
def proj(point,cam):
    eye=cam["camera_eye_cm"];f=unit(minus(cam["aim_cm"],eye));r=unit(cross([0.,0.,1.],f));u=cross(f,r)
    c,s=math.cos(cam["roll_radians"]),math.sin(cam["roll_radians"]); rel=minus(point,eye);z=dot(f,rel);fx=cam["focal_px"]
    return [cam["principal_px"][0]+fx*(c*dot(r,rel)+s*dot(u,rel))/z,cam["principal_px"][1]-fx*(c*dot(u,rel)-s*dot(r,rel))/z]
print("Candidate registered 2D RMS at five common geometric landmarks:")
for k,cam in enumerate(data["views"]):
    hist=[];new=[]
    for name,ob in data["observations"].items():
        # Confirms only the seven directly sampled source landmarks, not all triangles.
        if math.dist(pts[name],ob["candidate_xyz_cm"])>.12: raise SystemExit("Stale C++ geometry: "+name)
        if ob["previous_xyz_cm"] is None:continue
        observed=ob["image_marks_px"][k]
        hist.append(math.dist(proj(ob["previous_xyz_cm"],cam),observed))
        new.append(math.dist(proj(pts[name],cam),observed))
    rms=lambda v:math.sqrt(sum(x*x for x in v)/len(v))
    print(f'  {cam["name"]}: {rms(hist):.2f} -> {rms(new):.2f} working px')
    if rms(new)>=rms(hist)*.6 or rms(new)>12:raise SystemExit("Photographic regression in "+cam["name"])
print("Conditional geometry check only; use the actual editor/package to assess shading, joins and occlusion.")

lamp=json.loads((repo/"docs/road-metrology/r8/zr1-ztk-optical-apex.json").read_text(encoding="utf-8"))
apex=apices[-1.]; right=apices[1.]
if math.dist(apex,[right[0],-right[1],right[2]])>1e-5:raise SystemExit("Bonded lens asymmetry")
if math.dist(apex,lamp['source_apex_cm']['revised'])>.10:raise SystemExit("Bonded apex source drift")
print("Strict physical apex in cm:",apex)
for name,row in lamp["holdouts"]["withheld_optical_views"].items():
    x,y,z,roll,f,cx,cy=row["camera"]
    cam={"camera_eye_cm":[x,y,z],"aim_cm":[0.,0.,55.],"roll_radians":roll,"focal_px":f,"principal_px":[cx,cy]}
    pos=proj(apex,cam);err=math.dist(pos,row["lamp_apex_mark"])
    prior,row_expected=row["baseline_first_final_error_px"][0],row["baseline_first_final_error_px"][-1]
    # Lock the observed residual, NOT a final release qualification when it remains large.
    if abs(err-row_expected)>0.3 or err>=prior:raise SystemExit("Independent photo regression in "+name)
    print(f"  held-out {name}: {prior:.2f} -> {err:.2f} px, non-optical registration; release is separate")

flank=json.loads((repo/"docs/road-metrology/r8/zr1-ztk-cheek-opposite-oblique.json").read_text(encoding="utf-8"))
for name,p in cheek.items():
    if math.dist(p,flank["rendered_corner_world_cm"][name])>.12:raise SystemExit("Painted shelf corner drift: "+name)
cp=flank["camera"];c={"camera_eye_cm":cp[:3],"aim_cm":[0,0,55],"roll_radians":cp[3],"focal_px":cp[4],"principal_px":cp[5:7]}
rr=[minus(proj(cheek[n],c),flank["crease_holdout_picks"][n]) for n in "ABCD"]
abs_rms=math.sqrt(sum(dot(q,q) for q in rr)/4)
relative_rms=math.sqrt(sum(dot(minus(q,rr[0]),minus(q,rr[0])) for q in rr[1:])/3)
print(f"Opposite side cheek check: {abs_rms:.2f} working-px absolute; after observed A translation only {relative_rms:.2f} px. Absolute position is NOT qualified.")
if abs(abs_rms-flank["four_view_local_and_absolute_residuals"]["3"]["absolute_rms_px"])>.20:raise SystemExit("Unexpected projected corner change")

# Rendered feature measurements are deliberately separate from camera/mesh gate.
hood_data=json.loads((repo/"docs/road-metrology/r8/zr1-ztk-hood-side-return.json").read_text())
entries={int(w[1]):list(map(float,w[2:])) for l in raw.splitlines() if (w:=l.split())[0]=="hood"}
rail=[list(map(float,w[2:])) for l in raw.splitlines() if (w:=l.split())[0]=="rail"]
cp=hood_data["G19_camera"]; hc={"camera_eye_cm":cp[:3],"aim_cm":[0,0,55],"roll_radians":cp[3],"focal_px":cp[4],"principal_px":cp[5:7]}
for i,(n,ob) in enumerate(hood_data["hood"].items()):
    p=entries[i];h=p[2]-ob["stereo_xyz_cm"][2];old_h=ob["r3_xyz_cm"][2]-ob["stereo_xyz_cm"][2]
    target=ob["marks"][3];old_r=math.dist(proj(ob["r3_xyz_cm"],hc),target);new_r=math.dist(proj(p,hc),target)
    print(f"{n}: signed height {old_h:.2f} -> {h:.2f} cm; G19 {old_r:.2f} -> {new_r:.2f} px")
    if abs(h)>2.1 or new_r>=old_r:raise SystemExit("Hood station or holdout regression: "+n)
rr=hood_data["intake_inboard_edge"]
for j,n in enumerate(("high","low","front","side")):
    cs=data["views"][j];xy=sorted((proj(p,cs) for p in rail),key=lambda p:p[1]);errs=[]
    for y,x in rr["sample_rows"][n]:
        a,b=next((a,b) for a,b in zip(xy,xy[1:]) if a[1]<=y<=b[1]);sx=a[0]+(b[0]-a[0])*(y-a[1])/(b[1]-a[1]);errs.append(sx-x)
    rms=lambda a: math.sqrt(sum(e*e for e in a)/len(a))
    before,now=rms(rr["r3_station_x_residuals_px"][n]),rms(errs)
    print(f"Real core/paint boundary, {n}: {before:.2f} -> {now:.2f} px RMS")
    if now>(10.1 if n=="side" else 2.6) or (n!="front" and now>=before):raise SystemExit("Paint/core rail regression: "+n)
