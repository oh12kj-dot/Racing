// g++ -std=c++17 -O1 -Wall -Wextra -Werror -I ue/Source/RaceSpectator tools/commentary_tests/test_series_store.cpp -o build/series_tests && build/series_tests
#include "SeriesStore.h"
#include "RacePersonaPolicy.h"
#include <cstdio>
using namespace RaceSeries;
static int Failures=0;
#define EXPECT(c) do { if(!(c)) { std::printf("FAIL %s:%d %s\n",__FILE__,__LINE__,#c); ++Failures; } } while(0)
int main()
{
    // Setup sidecars do not change the underlying result format or off/off behaviour.
    EXPECT(!PersonalityNeedsRestart(false, 0, false, 1));
    EXPECT(!PersonalityNeedsRestart(false, 1, false, 2));
    EXPECT(PersonalityNeedsRestart(false, 0, true, 1));
    EXPECT(PersonalityNeedsRestart(true, 1, false, 1));
    EXPECT(!PersonalityNeedsRestart(true, 1, true, 1));
    EXPECT(PersonalityNeedsRestart(true, 1, true, 2));
    EXPECT(PersonalityNeedsRestart(true, 3, true, 5));
    EXPECT(!PersonalityNeedsRestart(true, 3, true, 3));
    EXPECT(PersonalityNeedsRestart(true, 0, true, 0));
    EXPECT(PersonalityNeedsRestart(false, 0, false, 1, false)); // not an absent legacy sidecar
    EXPECT(RacePersonaPolicy::AcceptAbi(7,8) && RacePersonaPolicy::AcceptAbi(8,8));
    EXPECT(!RacePersonaPolicy::AcceptAbi(6,8) && !RacePersonaPolicy::AcceptAbi(9,8));
    EXPECT(!RacePersonaPolicy::Available(7,8,true,true,true,true,true));
    EXPECT(RacePersonaPolicy::Available(8,8,true,true,true,true,true));
    for(int Missing=0; Missing<5; ++Missing)
        EXPECT(!RacePersonaPolicy::Available(8,8,Missing!=0,Missing!=1,Missing!=2,Missing!=3,Missing!=4));
    // Real BeginSeriesRace uses this gate after the menu confirms; no original files are deleted by it.
    int points=0, grid=0;
    EXPECT(!ArchiveForRestart([&]{++points; return false;}, [&]{++grid; return true;}));
    EXPECT(points==1 && grid==0);
    EXPECT(!ArchiveForRestart([&]{++points; return true;}, [&]{++grid; return false;}));
    EXPECT(points==2 && grid==1);
    EXPECT(ArchiveForRestart([&]{++points; return true;}, [&]{++grid; return true;}));
    EXPECT(points==3 && grid==2);
    // Real SaveSeries uses this pair commit; a failed grid cannot commit points.
    int writes=0, restores=0;
    EXPECT(SavePair([]{return false;}, [&]{++writes;return true;}, [&]{++restores;return true;})==EPairSave::GridFailed);
    EXPECT(writes==0 && restores==0);
    EXPECT(SavePair([]{return true;}, [&]{++writes;return false;}, [&]{++restores;return true;})==EPairSave::PointsFailed);
    EXPECT(writes==1 && restores==1);
    EXPECT(SavePair([]{return true;}, [&]{++writes;return false;}, [&]{++restores;return false;})==EPairSave::RollbackFailed);
    EXPECT(writes==2 && restores==2);
    EXPECT(SavePair([]{return true;}, [&]{++writes;return true;}, [&]{++restores;return true;})==EPairSave::Saved);
    EXPECT(writes==3 && restores==2);
    // A crash after grid replacement but before points replacement (or failed rollback)
    // cannot make previously earned points belong to the new lineup.
    const std::string OldPoints = "series 42 1\n", NewPoints = "series 99 1\n";
    const std::string OldFingerprint = PointsFingerprint(OldPoints), NewFingerprint = PointsFingerprint(NewPoints);
    EXPECT(OldFingerprint.size()==16 && NewFingerprint.size()==16 && OldFingerprint!=NewFingerprint);
    EXPECT(PairFingerprintMatches(true, OldFingerprint, OldPoints));
    EXPECT(PairFingerprintMatches(true, NewFingerprint, NewPoints));
    EXPECT(!PairFingerprintMatches(true, NewFingerprint, OldPoints));
    EXPECT(!PairFingerprintMatches(true, OldFingerprint, NewPoints));
    EXPECT(!PairFingerprintMatches(true, "", OldPoints));
    EXPECT(PairFingerprintMatches(false, "", OldPoints)); // legacy off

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
    EXPECT(T.rfind("series 42 2\n",0)==0 && R.Decode(T.c_str()) && R.Cars==MaxCars);   // 24 cars: the file of before
    // Fewer cars: they are counted in the first line, and only they are in the rows.
    static FStore F; F.Reset(7,3);
    FRace X; X.Laps=10; X.Position[0]=2; X.Position[1]=1; X.Position[2]=3; X.bDnf[2]=true;
    EXPECT(F.AddRace(X));
    F.NotePass(1,0);
    const std::string U=F.Encode();
    EXPECT(U.rfind("series 7 1 3\nrace 0 10 1:2:0:0 2:1:0:0 3:3:0:1\n",0)==0);
    EXPECT(R.Decode(U.c_str()) && R.Cars==3 && R.Races==1 && R.Leader()==1 && R.Standing(2)==3 && R.Encode()==U);
    EXPECT(!R.Decode("series 7 1 25\n") && !R.Decode("series 7 1 0\n") && !R.Decode("series 7 1 x\n"));
    EXPECT(!R.Decode("series 7 0 3\npair 1 4 1 0 0\n"));
    if(Failures) { std::printf("%d failure(s)\n",Failures); return 1; }
    std::printf("series store: all checks passed\n");
    return 0;
}
