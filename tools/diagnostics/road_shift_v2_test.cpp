#include "../../ue/Source/RaceSpectator/RoadShiftV2.h"
#include <cassert>
#include <cstdio>
using namespace RoadShiftV2;
int main(){
 int Checks=0;
 for(int Gears:{4,6})for(int From=1;From<=Gears;++From)for(int To=1;To<=Gears;++To){
  if(From==To)continue;
  FEvent E{From,To,100.};const auto A=Gate(From,Gears),B=Gate(To,Gears);
  auto P=Pose(From,Gears,99.,&E,1);assert(P.Reach==0. && P.Clutch==0. && P.Gate.X==A.X && P.Gate.Y==A.Y);++Checks;
  for(int Tick=0;Tick<=32;++Tick){P=Pose(To,Gears,100.+Tick,&E,1);assert(std::isfinite(P.Gate.X)&&std::isfinite(P.Gate.Y)&&P.Reach>=0&&P.Reach<=1&&P.Clutch>=0&&P.Clutch<=1);if(Tick>=13&&Tick<=16)assert(P.Gate.X==0.);if(Tick>=8&&Tick<=21)assert(P.Reach==1.);++Checks;}
  assert(P.Gate.X==B.X&&P.Gate.Y==B.Y&&P.Clutch==0.&&P.Reach==0.);++Checks;
 }
 FEvent E[2]={{1,2,100.},{2,3,110.}};
 auto A=Pose(2,6,110.,E,1);auto B=Pose(3,6,110.,E,2);assert(A.Reach==B.Reach&&A.Clutch==B.Clutch&&A.Gate.X==B.Gate.X&&A.Gate.Y==B.Gate.Y);++Checks;
 const auto C=Pose(3,6,120.,E,2);const auto D=Pose(3,6,120.,E,2);assert(C.Reach==D.Reach&&C.Clutch==D.Clutch&&C.Gate.X==D.Gate.X&&C.Gate.Y==D.Gate.Y);++Checks;
 auto Z=Pose(0,6,120.,E,2);assert(Z.Reach==0.&&Z.Clutch==0.);++Checks;
 std::printf("Road H4/H6 deterministic shift %d checks PASS\n",Checks);
}
