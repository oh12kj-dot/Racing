#include "../../ue/Source/RaceSpectator/RoadShiftV2.h"
#include <cassert>
#include <cstdio>
#include <vector>
using namespace RoadShiftV2;
int main(){
 int Checks=0;
 for(int Gears:{4,6})for(int From=1;From<=Gears;++From)for(int To=1;To<=Gears;++To){
  if(From==To)continue;
  FEvent E{From,To,100.};const auto A=Gate(From,Gears),B=Gate(To,Gears);
  auto P=Pose(From,Gears,99.,&E,1);assert(P.Reach==0. && P.Clutch==0. && P.Gate.X==A.X && P.Gate.Y==A.Y);++Checks;
  for(int Tick=0;Tick<=32;++Tick){P=Pose(To,Gears,100.+Tick,&E,1);assert(std::isfinite(P.Gate.X)&&std::isfinite(P.Gate.Y)&&std::isfinite(P.Guide.X)&&std::isfinite(P.Guide.Y)&&P.Reach>=0&&P.Reach<=1&&P.Clutch>=0&&P.Clutch<=1);if(Tick>=13&&Tick<=16)assert(P.Gate.X==0.);if(Tick>=8&&Tick<=21)assert(P.Reach==1.);++Checks;}
  assert(P.Gate.X==B.X&&P.Gate.Y==B.Y&&P.Clutch==0.&&P.Reach==0.);++Checks;
 }
 FEvent E[2]={{1,2,100.},{2,3,110.}};
 auto A=Pose(2,6,110.,E,1);auto B=Pose(3,6,110.,E,2);assert(A.Reach==B.Reach&&A.Clutch==B.Clutch&&A.Gate.X==B.Gate.X&&A.Gate.Y==B.Gate.Y&&A.Guide.X==B.Guide.X&&A.Guide.Y==B.Guide.Y);++Checks;
 const auto C=Pose(3,6,120.,E,2);const auto D=Pose(3,6,120.,E,2);assert(C.Reach==D.Reach&&C.Clutch==D.Clutch&&C.Gate.X==D.Gate.X&&C.Gate.Y==D.Gate.Y&&C.Guide.X==D.Guide.X&&C.Guide.Y==D.Guide.Y);++Checks;
 auto Z=Pose(0,6,120.,E,2);assert(Z.Reach==0.&&Z.Clutch==0.);++Checks;
 // A 3->4 pull is rearward (negative X) with no cross-gate motion.
 FEvent Pull{3,4,100.};auto G=Pose(4,6,110.,&Pull,1);assert(G.Guide.X<0&&G.Guide.Y==0.);++Checks;
 // A 2->3 shift moves across the actual gate during neutral.
 FEvent Cross{2,3,100.};G=Pose(3,6,114.,&Cross,1);assert(G.Guide.Y>0.);++Checks;
 // Rear-column calibration must not replace the grasp while the hand is off the rim.
 assert(Pose(2,6,110.,E,1).RearColumnGrip);++Checks;
 assert(Pose(3,6,120.,E,2).RearColumnGrip);++Checks;
 FEvent Apart[2]={{1,2,100.},{2,3,130.}};
 assert(Pose(3,6,140.,Apart,2).RearColumnGrip);++Checks;
 assert(Pose(3,6,140.,Apart+1,1).RearColumnGrip);++Checks;
 // The measured alternate cannot occupy the far forward gear corner.
 assert(!RearGraspEvent(2,5,6));++Checks;
 assert(RearGraspEvent(2,3,6)&&RearGraspEvent(4,2,6));++Checks;
 FEvent Far[2]={{1,2,100.},{2,5,130.}};
 assert(!Pose(5,6,140.,Far,2).RearColumnGrip);++Checks;
 // Reproduce the display event cache recurrence and compare with full causal history.
 std::vector<FEvent> Rapid{{1,2,100.}};
 for(int I=1;I<=12;++I) Rapid.push_back({I%2?2:3,I%2?3:2,100.+10.*I});
 std::vector<FPose> Starts;
 for(std::size_t I=0;I<Rapid.size();++I){const auto& E=Rapid[I];auto S=I?Advance(Starts[I-1],Rapid[I-1].To,6,E.Tick-Rapid[I-1].Tick,2.7,2.05):FPose{Gate(E.From,6)};Starts.push_back(BeginEvent(S,E.From,E.To,6));}
 for(double Now:{189.,190.,110.,190.,228.}){std::size_t I=0;while(I+1<Rapid.size()&&Rapid[I+1].Tick<=Now)++I;auto X=Advance(Starts[I],Rapid[I].To,6,Now-Rapid[I].Tick,2.7,2.05);auto Y=Pose(Rapid[I].To,6,Now,Rapid.data(),Rapid.size());assert(X.Reach==Y.Reach&&X.Clutch==Y.Clutch&&X.Gate.X==Y.Gate.X&&X.Gate.Y==Y.Gate.Y&&X.RearColumnGrip==Y.RearColumnGrip);++Checks;}
 // A rapid far-corner shift while still gripping is an explicit unsupported
 // envelope; do not silently switch the profile while the hand is closed.
 FEvent FarOverlap[2]={{1,2,100.},{2,5,110.}};
 auto U=Pose(5,6,131.,FarOverlap,2);assert(U.RearColumnGrip&&U.Reach==1.&&U.Gate.X==2.7&&U.Gate.Y==4.1);++Checks;
 std::printf("Road H4/H6 deterministic shift %d checks PASS\n",Checks);
}
