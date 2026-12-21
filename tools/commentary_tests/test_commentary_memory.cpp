// Builds and checks ue/Source/RaceSpectator/CommentaryMemory.h without the engine:
//   g++ -std=c++17 -O1 -Wall -Wextra -Werror -I ue/Source/RaceSpectator tools/commentary_tests/test_commentary_memory.cpp -o build/commentary_tests && build/commentary_tests
// (or: py -I tools/commentary_tests/run.py, which finds g++, clang++ or cl).
#include "CommentaryMemory.h"
#include <cstdio>
#include <cstdlib>
using namespace RaceCommentary;
static int Failures=0;
#define EXPECT(c) do { if(!(c)) { std::printf("FAIL %s:%d %s\n",__FILE__,__LINE__,#c); ++Failures; } } while(0)

int main()
{
    // PickWeighted: nothing above the threshold -> silence.
    FCandidate Low[2]={{1,.1},{2,.2}};
    EXPECT(PickWeighted(Low,2,12345,.3)==-1);
    // Deterministic for the same hash, and every candidate above the threshold can win.
    FCandidate C[3]={{1,1.},{2,1.},{3,.05}};
    EXPECT(PickWeighted(C,3,999,.2)==PickWeighted(C,3,999,.2));
    int Seen[3]={};
    for(uint64_t H=0;H<2000;++H) { const int P=PickWeighted(C,3,H*0x9e3779b97f4a7c15ull,.2); EXPECT(P==0 || P==1); if(P>=0) ++Seen[P]; }
    EXPECT(Seen[0]>700 && Seen[1]>700 && Seen[2]==0);
    // A higher score is picked more often, but not always.
    FCandidate D[2]={{1,3.},{2,1.}};
    int Wins=0;
    for(uint64_t H=0;H<4000;++H) Wins+=PickWeighted(D,2,H*0x9e3779b97f4a7c15ull,0.)==0;
    EXPECT(Wins>2700 && Wins<3300);

    // Rested.
    EXPECT(Rested(100,-1,60)==1.);
    EXPECT(Rested(100,100,60)==0.);
    EXPECT(Rested(130,100,60)>.49 && Rested(130,100,60)<.51);
    EXPECT(Rested(1000,100,60)==1.);

    // Fact keys: an unordered pair.
    EXPECT(FactKey(EFact::PairGap,3,7)==FactKey(EFact::PairGap,7,3));
    EXPECT(FactKey(EFact::PairGap,3,7)!=FactKey(EFact::PairTalk,3,7));
    EXPECT(FactKey(EFact::LeadGap,0)!=FactKey(EFact::LeadGap,1));

    // Fact memory: a repeat of the same gap is no news; a 0.3 s change or a band crossing is.
    FFactMemory M; M.Reset();
    const uint32_t K=FactKey(EFact::PairGap,2,5);
    EXPECT(M.Novelty(K,.8,0,.3,3600,true)==1.);
    M.Note(K,.8,0);
    EXPECT(M.Novelty(K,.8,600,.3,10800,true)==0.);
    EXPECT(M.Novelty(K,.75,600,.3,10800,true)==0.);
    EXPECT(M.Novelty(K,.45,600,.3,10800,true)==1.);   // 0.35 s closer
    EXPECT(M.Novelty(K,.6,600,.3,10800,true)==0.);
    EXPECT(M.Novelty(K,1.02,600,.3,10800,true)==1.);  // crossed 1.0 s
    EXPECT(M.Novelty(K,.8,10800,.3,10800,true)==.6);  // after the refresh time
    EXPECT(M.Trend(K,.4,.3)==-1 && M.Trend(K,1.2,.3)==1 && M.Trend(K,.9,.3)==0);
    EXPECT(M.LastAt(K)==0);
    // Full table forgets the oldest.
    for(int I=0;I<200;++I) M.Note(FactKey(EFact::PairTalk,I%24,(I/24)%24==I%24 ? -1 : (I/24)%24),double(I),1000+I);
    EXPECT(M.Used==FFactMemory::Capacity);

    // Heard memory round trip, ageing and bad input.
    FHeardMemory H; H.Reset();
    H.Add(5,2); H.Add(5,2); H.Add(140,6);
    for(int I=0;I<40;++I) H.Add(7,0);
    EXPECT(H.Get(5,2)==2 && H.Get(7,0)==15 && H.Get(140,6)==1 && H.Get(-1,0)==0 && H.Get(5,9)==0);
    const std::string S=H.Encode(160);
    EXPECT(S.size()==160u*7u);
    FHeardMemory H2; EXPECT(H2.Decode(S.c_str(),160));
    EXPECT(H2.Get(5,2)==2 && H2.Get(7,0)==15 && H2.Get(140,6)==1);
    H2.Age(); EXPECT(H2.Get(5,2)==1 && H2.Get(7,0)==7 && H2.Get(140,6)==0);
    EXPECT(!H2.Decode("xyz",160) && H2.Get(5,2)==0);
    EXPECT(!H2.Decode(S.c_str(),159));

    // Story ledger: a payoff needs a setup, time, and a better position.
    FStoryLedger L; L.Reset();
    EXPECT(!L.CanPay(4,9000,3,3600));
    L.Setup(4,EStory::Mover,1000,9);
    EXPECT(L.Has(4) && L.Count()==1);
    EXPECT(!L.CanPay(4,2000,3,3600));   // too soon
    EXPECT(!L.CanPay(4,9000,9,3600));   // no better
    EXPECT(L.CanPay(4,9000,3,3600));
    L.Pay(4); EXPECT(!L.CanPay(4,9000,3,3600));

    // Prediction.
    FPrediction P; P.Reset();
    EXPECT(P.Judge(10,3,2)==0);
    P.Make(7,2,100,2700);
    EXPECT(P.Judge(200,4,3)==0);
    EXPECT(P.Judge(300,3,4)==1);
    EXPECT(P.Judge(2800,4,3)==-1);

    // Laps to catch.
    EXPECT(LapsToCatch(1.2,1.8,5)==2);
    EXPECT(LapsToCatch(1.2,1.3,5)==-1);   // too slow
    EXPECT(LapsToCatch(2.0,2.4,4)==-1);   // 5 laps, only 4 left
    EXPECT(LapsToCatch(.2,1.0,5)==-1);    // under 2 laps: already there
    EXPECT(LapsToCatch(1.5,1.8,6)==5);

    if(Failures) { std::printf("%d failure(s)\n",Failures); return 1; }
    std::printf("commentary memory: all checks passed\n");
    return 0;
}
