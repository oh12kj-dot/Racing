// g++ -std=c++17 -O1 -Wall -Wextra -Werror -I ue/Source/RaceSpectator tools/commentary_tests/test_series_store.cpp -o build/series_tests && build/series_tests
#include "SeriesStore.h"
#include <cstdio>
using namespace RaceSeries;
static int Failures=0;
#define EXPECT(c) do { if(!(c)) { std::printf("FAIL %s:%d %s\n",__FILE__,__LINE__,#c); ++Failures; } } while(0)
int main()
{
    EXPECT(PointsFor(1,false)==25 && PointsFor(10,false)==1 && PointsFor(11,false)==0 && PointsFor(1,true)==0);
    static FStore S; S.Reset(42);
    FRace A; A.Laps=5; FRace B; B.Laps=8;
    for(int32_t C=0;C<MaxCars;++C) { A.Position[C]=C+1; A.Grid[C]=C+1; B.Position[C]=MaxCars-C; B.Grid[C]=C+1; }
    B.bDnf[23]=true;   // car 24 retired in race 2
    EXPECT(S.AddRace(A) && S.AddRace(B));
    EXPECT(S.Points(0)==25 && S.Points(23)==0);
    EXPECT(S.Points(1)==18 && S.Points(22)==18);  // car 23 is P2 in race 2
    EXPECT(S.Standing(0)==1);
    EXPECT(S.Standing(1)==2 && S.Standing(22)==3);    // tie on points and wins: lower id first
    EXPECT(S.Leader()==0 && FStore().Leader()==-1 && !S.Complete());
    S.NotePass(4,7); S.NotePass(7,4); S.NoteContact(2,3);
    EXPECT(S.Rivals(4,7) && S.Rivals(3,2) && !S.Rivals(4,5));
    const std::string T=S.Encode();
    static FStore R;
    EXPECT(R.Decode(T.c_str()));
    EXPECT(R.Seed==42 && R.Races==2 && R.Points(0)==25 && R.Race[1].bDnf[23] && R.Rivals(4,7) && R.Rivals(2,3));
    EXPECT(R.Encode()==T);
    EXPECT(!R.Decode("series 1 1\nrace 0 5 1:1:1:0\n") && R.Races==0);
    EXPECT(!R.Decode("nonsense"));
    if(Failures) { std::printf("%d failure(s)\n",Failures); return 1; }
    std::printf("series store: all checks passed\n");
    return 0;
}
