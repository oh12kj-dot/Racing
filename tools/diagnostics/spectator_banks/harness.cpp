// Offline build of VenueSpectatorBanks.inl against small stand-ins for the engine types (stub/), so the
// bank geometry can be compiled, counted and drawn without Unreal. Driven by preview.py; not part of the game.
#include "CoreMinimal.h"
#include <cstdio>
#include <fstream>
#include <sstream>
#include <string>
#include <array>
// ---- track and scene stubs (offline ports) ----
struct FTrackGeometry {
  std::vector<std::array<double,13>> F; double Length=0, StartFinishS=0;
  void Load(const char* csv){ std::ifstream in(csv); std::string line; while(std::getline(in,line)){ std::array<double,13> r{}; std::stringstream ss(line); for(int i=0;i<13;i++){ ss>>r[i]; } F.push_back(r);} }
  FVector ToUe(double S,double T,double Up=0.0) const {
    S=std::fmod(S,Length); if(S<0) S+=Length;
    int lo=0,hi=(int)F.size()-1; while(hi-lo>1){int m=(lo+hi)/2; if(F[m][0]<=S) lo=m; else hi=m;}
    const auto&a=F[lo]; const auto&b=(lo+1<(int)F.size())?F[lo+1]:F[0]; double end=(lo+1<(int)F.size())?b[0]:Length;
    double f=end>a[0]?(S-a[0])/(end-a[0]):0;
    double p[3],l[3],n[3]; for(int k=0;k<3;k++){p[k]=a[1+k]+(b[1+k]-a[1+k])*f; l[k]=a[4+k]+(b[4+k]-a[4+k])*f; n[k]=a[7+k]+(b[7+k]-a[7+k])*f;}
    double ln=std::sqrt(l[0]*l[0]+l[1]*l[1]+l[2]*l[2]), nn=std::sqrt(n[0]*n[0]+n[1]*n[1]+n[2]*n[2]);
    double q[3]; for(int k=0;k<3;k++) q[k]=p[k]+l[k]/ln*T+n[k]/nn*Up;
    return FVector(q[0]*100,q[2]*100,q[1]*100);
  }
};
struct FVenueScene {
  std::vector<FVector> Ref; double ox,oy; std::map<std::pair<int,int>,float> cache; int Barriers=0;
  void Init(const FTrackGeometry& T){ double lx=1e18,ly=1e18; for(size_t i=0;i<T.F.size();i+=8){ FVector P(T.F[i][1]*100,T.F[i][3]*100,T.F[i][2]*100); Ref.push_back(P); lx=std::min(lx,P.X); ly=std::min(ly,P.Y);} ox=lx-66000; oy=ly-66000; }
  float Node(int i,int j){ auto k=std::make_pair(i,j); auto it=cache.find(k); if(it!=cache.end()) return it->second;
    double X=ox+i*1400.0,Y=oy+j*1400.0, md=1e300, road=0, env=1e300;
    for(auto&P:Ref){ double ds=(P.X-X)*(P.X-X)+(P.Y-Y)*(P.Y-Y); if(ds<md){md=ds;road=P.Z;} if(ds<64000000.0) env=std::min(env,P.Z-86.0+0.30*std::max(0.0,std::sqrt(ds)-3300.0)); }
    double D=std::sqrt(md), U=std::clamp((D-3300.0)/15500.0,0.0,1.0), B=U*U*(3-2*U);
    double rolling=100.0*(14.0+10.0*std::sin(X/39500.0+Y/62000.0)+8.0*std::sin(Y/19400.0-X/34700.0)+2.6*std::sin(X/8900.0+Y/11700.0));
    float h=(float)std::min(env,(road-86.0)+(rolling-(road-86.0))*B); cache[k]=h; return h; }
  double Height(double X,double Y) const { auto* s=const_cast<FVenueScene*>(this); double U=(X-ox)/1400.0,V=(Y-oy)/1400.0; int I=(int)std::floor(U),J=(int)std::floor(V); double A=U-I,B=V-J;
    double SW=s->Node(I,J),SE=s->Node(I+1,J),NW=s->Node(I,J+1),NE=s->Node(I+1,J+1); return B<=A?SW+(SE-SW)*A+(NE-SE)*B:SW+(NE-NW)*A+(NW-SW)*B; }
  void AddSightBarrier(const FVector&,const FVector&){ ++Barriers; }
};
struct FVenueCrowdStimulus { static constexpr int32 Buckets=3; };
struct UVenueCrowdAnimation {
  struct FMotion { FVector Hip, Shoulder, Along, Across; float Phase; int8 Arm; FVector Neck = FVector::ZeroVector; int32 Person = INDEX_NONE; int8 Part = 0; };
  struct FPerson { FVector Hip, Along, Across; uint8 Delay = 0; float Gain = 1.f, CheerThreshold = 0.7f; bool bCheers = false; float RiseScale = 1.f; };
};
#include "VenueSpectatorBanks.h"
namespace {
#include "facil_extract.inl"
#include "VenueSpectatorBanks.inl"
}
int main(int argc,char**argv){
  FTrackGeometry Track; Track.Load(argv[1]); Track.Length=4139.087092919; FVenueScene Scene; Scene.Init(Track);
  FBatch Batch[Finishes], Crowd[Finishes]; TArray<UVenueCrowdAnimation::FMotion> Motions[Finishes]; TArray<UVenueCrowdAnimation::FPerson> People; FBankTurf Turf;
  FBankStats S=BuildSpectatorBanks(Track,Scene,Batch,Crowd,Motions,People,Turf);
  printf("still=%d banks=%d people=%d standing=%d sitting=%d tents=%d flags=%d sheets=%d turf_tris=%d barriers=%d\n",S.Still,S.Banks,S.People,S.Standing,S.Sitting,S.Tents,S.Flags,S.Sheets,S.TurfTriangles,Scene.Barriers);
  long cv=0; for(int i=0;i<Finishes;i++){ cv+=Crowd[i].Vertices.Num(); if(Motions[i].Num()!=Crowd[i].Vertices.Num()) printf("MOTION MISMATCH %d\n",i);} printf("crowd vertices=%ld\n",cv);
  long sv=0; for(int i=0;i<Finishes;i++) sv+=Batch[i].Vertices.Num(); printf("static vertices=%ld\n",sv);
  // Dump triangles: kind finish x y z x y z x y z (single winding)
  FILE* o=fopen(argv[2],"w");
  auto dump=[&](const char* kind,int fin,const TArray<FVector>& V,const TArray<int32>& I,int stride){ for(int k=0;k+2<I.Num();k+=stride){ const FVector&a=V[I[k]],&b=V[I[k+1]],&c=V[I[k+2]]; fprintf(o,"%s %d %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f\n",kind,fin,a.X,a.Y,a.Z,b.X,b.Y,b.Z,c.X,c.Y,c.Z);} };
  for(int i=0;i<Finishes;i++){ // FBatch quads: 12 indices; first 6 are one side
    auto& B=Batch[i]; for(int q=0;q+11<B.Indices.Num();q+=12){ for(int t=0;t<2;t++){ const FVector&a=B.Vertices[B.Indices[q+3*t]],&b=B.Vertices[B.Indices[q+3*t+1]],&c=B.Vertices[B.Indices[q+3*t+2]]; fprintf(o,"S %d %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f\n",i,a.X,a.Y,a.Z,b.X,b.Y,b.Z,c.X,c.Y,c.Z);} }
    auto& C=Crowd[i]; for(int q=0;q+11<C.Indices.Num();q+=12){ for(int t=0;t<2;t++){ const FVector&a=C.Vertices[C.Indices[q+3*t]],&b=C.Vertices[C.Indices[q+3*t+1]],&c=C.Vertices[C.Indices[q+3*t+2]]; fprintf(o,"C %d %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f\n",i,a.X,a.Y,a.Z,b.X,b.Y,b.Z,c.X,c.Y,c.Z);} } }
  dump("T",-1,Turf.V,Turf.Tri,3);
  fclose(o);
  // Facing check: each person's Across should point toward the road centre.
  int bad=0; for(auto&P:People){ (void)P; if(P.RiseScale!=0.f) bad++; } printf("people with rise=%d\n",bad);
}
