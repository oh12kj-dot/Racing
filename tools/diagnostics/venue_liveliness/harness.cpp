// Offline build of the venue-liveliness placement code (VenueTracksideCrowd.inl, VenueBackgroundFill.inl,
// VenueFlagCloth.h) against small stand-ins for the engine types, so it can be compiled, counted and drawn
// without Unreal. Driven by preview.py; not part of the game. Shares the spectator-bank stubs.
#include "CoreMinimal.h"
#include "VenueExtraStubs.h"
#include <cstdio>
#include <fstream>
#include <sstream>
#include <array>
struct FTrackGeometry {
  std::vector<std::array<double,13>> F; double Length=4139.087092919, StartFinishS=0; TArray<FVenueWall> VenueWalls;
  void Load(const char* csv,const char* walls){ std::ifstream in(csv); std::string line; while(std::getline(in,line)){ std::array<double,13> r{}; std::stringstream ss(line); for(int i=0;i<13;i++){ ss>>r[i]; } F.push_back(r);} 
    std::ifstream w(walls); while(std::getline(w,line)){ std::stringstream ss(line); std::string tag; ss>>tag; if(tag=="W"){ FVenueWall V; std::string id; int left; ss>>id>>left; V.Id=FString(id.c_str()); V.bLeft=left!=0; VenueWalls.Add(V);} else if(tag=="P"){ FVenueWallPoint P; ss>>P.S>>P.Bottom.X>>P.Bottom.Y>>P.Bottom.Z>>P.Top.X>>P.Top.Y>>P.Top.Z>>P.Inward.X>>P.Inward.Y>>P.Inward.Z; VenueWalls.Last().Points.Add(P);} } }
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
// Same terrain port as the spectator-bank harness.
struct FVenueScene {
  std::vector<FVector> Ref; double ox,oy; std::map<std::pair<int,int>,float> cache;
  void Init(const FTrackGeometry& T){ double lx=1e18,ly=1e18; for(size_t i=0;i<T.F.size();i+=8){ FVector P(T.F[i][1]*100,T.F[i][3]*100,T.F[i][2]*100); Ref.push_back(P); lx=std::min(lx,P.X); ly=std::min(ly,P.Y);} ox=lx-66000; oy=ly-66000; }
  float Node(int i,int j){ auto k=std::make_pair(i,j); auto it=cache.find(k); if(it!=cache.end()) return it->second;
    double X=ox+i*1400.0,Y=oy+j*1400.0, md=1e300, road=0, env=1e300;
    for(auto&P:Ref){ double ds=(P.X-X)*(P.X-X)+(P.Y-Y)*(P.Y-Y); if(ds<md){md=ds;road=P.Z;} if(ds<64000000.0) env=std::min(env,P.Z-86.0+0.30*std::max(0.0,std::sqrt(ds)-3300.0)); }
    double D=std::sqrt(md), U=std::clamp((D-3300.0)/15500.0,0.0,1.0), B=U*U*(3-2*U);
    double rolling=100.0*(14.0+10.0*std::sin(X/39500.0+Y/62000.0)+8.0*std::sin(Y/19400.0-X/34700.0)+2.6*std::sin(X/8900.0+Y/11700.0));
    float h=(float)std::min(env,(road-86.0)+(rolling-(road-86.0))*B); cache[k]=h; return h; }
  double Height(double X,double Y) const { auto* s=const_cast<FVenueScene*>(this); double U=(X-ox)/1400.0,V=(Y-oy)/1400.0; int I=(int)std::floor(U),J=(int)std::floor(V); double A=U-I,B=V-J;
    double SW=s->Node(I,J),SE=s->Node(I+1,J),NW=s->Node(I,J+1),NE=s->Node(I+1,J+1); return B<=A?SW+(SE-SW)*A+(NE-SE)*B:SW+(NE-NW)*A+(NW-SW)*B; }
  void AddSightBarrier(const FVector&,const FVector&){}
};
struct FVenueCrowdStimulus { static constexpr int32 Buckets=3; };
struct UVenueCrowdAnimation {
  struct FMotion { FVector Hip, Shoulder, Along, Across; float Phase; int8 Arm; FVector Neck = FVector::ZeroVector; int32 Person = INDEX_NONE; int8 Part = 0; };
  struct FPerson { FVector Hip, Along, Across; uint8 Delay = 0; float Gain = 1.f, CheerThreshold = 0.7f; bool bCheers = false; float RiseScale = 1.f; };
};
#include "VenueTracksideSites.h"
#include "VenueSpectatorBanks.h"
#include "VenueFlagCloth.h"
namespace {
#include "facil_extract.inl"
#include "VenueTracksideCrowd.inl"
#include "VenueBackgroundFill.inl"
}
int main(int argc,char**argv){
  if(argc<4){ fprintf(stderr,"usage: harness frames.txt walls.txt out.txt\n"); return 2; }
  FTrackGeometry Track; Track.Load(argv[1],argv[2]); FVenueScene Scene; Scene.Init(Track);
  FBatch Static[Finishes]; TArray<FCrowdSet> Sets; FTracksideCrowdStats CS;
  BuildTracksideCrowd(Track,Scene,Static,Sets,CS);
  FFillOut Fill; TArray<FVector> Feet; BuildBackgroundFill(Track,Scene,Fill,Feet);
  FVenueFlagCloth Cloth; BuildVenueFlags(Track,Scene,Static,Feet,Cloth);
  long crowdV=0; int bad=0; for(auto& S:Sets) for(int i=0;i<Finishes;i++){ crowdV+=S.Batch[i].Vertices.Num(); if(S.Motions[i].Num()!=S.Batch[i].Vertices.Num()) bad++; }
  printf("crowd zones=%d standing=%d seated=%d skipped_ground=%d sets=%d animated_vertices=%ld motion_mismatch=%d\n",CS.Zones,CS.Standing,CS.Seated,CS.SkippedGround,Sets.Num(),crowdV,bad);
  printf("fill cars=%d tents=%d skipped_ground=%d skipped_bank=%d flags=%d\n",Fill.Cars,Fill.Tents,Fill.SkippedGround,Fill.SkippedBank,FlagCount(Cloth));
  // Pose determinism: the same time gives the same pose.
  TArray<TArray<FVector>> P1,N1,P2,N2; Cloth.Pose(12.5,P1,N1); Cloth.Pose(12.5,P2,N2); double diff=0; for(int s=0;s<P1.Num();s++) for(int i=0;i<P1[s].Num();i++) diff+=(P1[s][i]-P2[s][i]).Size();
  TArray<TArray<FVector>> P3,N3; Cloth.Pose(13.0,P3,N3); double move=0; for(int s=0;s<P1.Num();s++) for(int i=0;i<P1[s].Num();i++) move=std::max(move,(P1[s][i]-P3[s][i]).Size());
  printf("flag pose repeat_diff=%.6f max_move_0.5s_cm=%.1f\n",diff,move);
  FILE* o=fopen(argv[3],"w");
  for(auto& S:Sets) for(int i=0;i<Finishes;i++) for(auto& V:S.Batch[i].Vertices) fprintf(o,"C %.0f %.0f %.0f\n",V.X,V.Y,V.Z);
  for(int i=0;i<Finishes;i++) for(auto& V:Static[i].Vertices) fprintf(o,"S %.0f %.0f %.0f\n",V.X,V.Y,V.Z);
  auto dumpB=[&](const char* k,const FBatch& B){ for(auto& V:B.Vertices) fprintf(o,"%s %.0f %.0f %.0f\n",k,V.X,V.Y,V.Z); };
  for(int i=0;i<ParkedPaints;i++) { dumpB("P",Fill.Paint[i]); }
  dumpB("T",Fill.Canvas); dumpB("T",Fill.CanvasAccent);
  for(auto& F:Cloth.Flags) fprintf(o,"F %.0f %.0f %.0f\n",F.Hoist.X,F.Hoist.Y,F.Hoist.Z);
  fclose(o);
  return bad==0 && diff==0.0 ? 0 : 1;
}
