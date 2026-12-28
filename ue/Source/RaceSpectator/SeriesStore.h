#pragma once

// Series results kept between races (docs/commentary/design-contract.md, stage 3 S). Plain C++17 with no engine types,
// tested by tools/commentary_tests/. The game mode loads and saves it and draws the drivers from Seed for the whole
// series (docs/commentary/design-contract-2.md 8).
// The text format is one line per record, so it is easy to read and to check by hand:
//   series <seed> <races> [<cars>]   (cars is written when it is not 24)
//   race <index> <laps> <car>:<position>:<grid>:<dnf> ... (one per car, car ids from 1)
//   pair <carA> <carB> <passes A on B> <passes B on A> <contacts>

#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>

#ifdef _MSC_VER
#pragma warning(push)
#pragma warning(disable : 4996)   // sscanf: every read is a bounded number
#endif

namespace RaceSeries
{
    constexpr int32_t MaxCars=24, MaxRaces=32, Length=5;   // Length: races in a series
    // Legacy series have no personality metadata and are treated as personality-off.
    // Off/off must preserve the pre-personality rules, even across race classes.
    inline bool PersonalityNeedsRestart(bool Saved, uint32_t SavedClasses, bool Next, uint32_t NextClasses, bool ValidSidecar = true)
    {
        return !ValidSidecar || ((Saved || Next) && (Saved != Next || SavedClasses != NextClasses || SavedClasses == 0));
    }

    // An incompatible series may start only after both existing files have been preserved.
    template<typename KeepPoints, typename KeepGrid>
    bool ArchiveForRestart(KeepPoints Points, KeepGrid Grid)
    {
        return Points() && Grid();
    }

    // Non-security fingerprint of the canonical points text. The sidecar and result file
    // are one logical record: a crash between replacements must not mix their identities.
    inline std::string PointsFingerprint(const std::string& Points)
    {
        uint64_t Hash = 14695981039346656037ull;
        for (unsigned char Ch : Points) { Hash ^= Ch; Hash *= 1099511628211ull; }
        char Hex[17] = {};
        std::snprintf(Hex, sizeof(Hex), "%016llx", static_cast<unsigned long long>(Hash));
        return Hex;
    }

    inline bool PairFingerprintMatches(bool Tagged, const std::string& Fingerprint, const std::string& Points)
    {
        // Historical, pre-personality sidecars have no new metadata at all.
        return !Tagged || Fingerprint == PointsFingerprint(Points);
    }

    enum class EPairSave { Saved, GridFailed, PointsFailed, RollbackFailed };
    template<typename SaveGrid, typename SavePoints, typename RestoreGrid>
    EPairSave SavePair(SaveGrid Grid, SavePoints Points, RestoreGrid Restore)
    {
        if (!Grid()) { return EPairSave::GridFailed; }
        if (Points()) { return EPairSave::Saved; }
        return Restore() ? EPairSave::PointsFailed : EPairSave::RollbackFailed;
    }

    // The points of a finishing position (1-based); a DNF scores none. Default: 25-18-15-12-10-8-6-4-2-1.
    inline int32_t PointsFor(int32_t Position,bool bDnf)
    {
        static const int32_t Table[10]={25,18,15,12,10,8,6,4,2,1};
        return !bDnf && Position>=1 && Position<=10 ? Table[Position-1] : 0;
    }

    struct FRace { int32_t Laps=0; int32_t Position[MaxCars]={}, Grid[MaxCars]={}; bool bDnf[MaxCars]={}; };

    struct FStore
    {
        uint64_t Seed=0;
        int32_t Races=0, Cars=MaxCars;
        FRace Race[MaxRaces];
        int32_t Passes[MaxCars][MaxCars]={};   // Passes[a][b]: a passed b, over the series
        int32_t Contacts[MaxCars][MaxCars]={}; // symmetric

        void Reset(uint64_t S,int32_t N=MaxCars) { *this=FStore(); Seed=S; Cars=N; }
        bool AddRace(const FRace& R) { if(Races>=MaxRaces) return false; Race[Races++]=R; return true; }
        int32_t Points(int32_t Car) const
        {
            int32_t P=0;
            for(int32_t I=0;I<Races;++I) P+=PointsFor(Race[I].Position[Car],Race[I].bDnf[Car]);
            return P;
        }
        // 1-based standing of a car: more points first, then more wins, then the lower car id.
        int32_t Standing(int32_t Car) const
        {
            const auto Wins=[&](int32_t C){ int32_t W=0; for(int32_t I=0;I<Races;++I) W+=Race[I].Position[C]==1 && !Race[I].bDnf[C]; return W; };
            int32_t Rank=1;
            for(int32_t C=0;C<MaxCars;++C)
            {
                if(C==Car) continue;
                const int32_t A=Points(C), B=Points(Car);
                if(A>B || (A==B && (Wins(C)>Wins(Car) || (Wins(C)==Wins(Car) && C<Car)))) ++Rank;
            }
            return Rank;
        }
        // The car on top of the standings, or -1 before the first race.
        int32_t Leader() const
        {
            for(int32_t C=0;Races>0 && C<MaxCars;++C) if(Standing(C)==1) return C;
            return -1;
        }
        bool Complete() const { return Races>=Length; }
        void NotePass(int32_t A,int32_t B) { if(A>=0 && A<MaxCars && B>=0 && B<MaxCars && A!=B) ++Passes[A][B]; }
        void NoteContact(int32_t A,int32_t B) { if(A>=0 && A<MaxCars && B>=0 && B<MaxCars && A!=B) { ++Contacts[A][B]; ++Contacts[B][A]; } }
        // A rivalry worth a line: they touched before, or passed each other both ways.
        bool Rivals(int32_t A,int32_t B) const
        { return A!=B && A>=0 && B>=0 && A<MaxCars && B<MaxCars && (Contacts[A][B]>0 || (Passes[A][B]>0 && Passes[B][A]>0)); }

        std::string Encode() const
        {
            std::string Out;
            char Buf[64];
            std::snprintf(Buf,sizeof(Buf),"series %llu %d",(unsigned long long)Seed,Races); Out+=Buf;
            if(Cars!=MaxCars) { std::snprintf(Buf,sizeof(Buf)," %d",Cars); Out+=Buf; }
            Out+="\n";
            for(int32_t I=0;I<Races;++I)
            {
                std::snprintf(Buf,sizeof(Buf),"race %d %d",I,Race[I].Laps); Out+=Buf;
                for(int32_t C=0;C<Cars;++C)
                { std::snprintf(Buf,sizeof(Buf)," %d:%d:%d:%d",C+1,Race[I].Position[C],Race[I].Grid[C],Race[I].bDnf[C] ? 1 : 0); Out+=Buf; }
                Out+="\n";
            }
            for(int32_t A=0;A<MaxCars;++A)
                for(int32_t B=A+1;B<MaxCars;++B)
                    if(Passes[A][B] || Passes[B][A] || Contacts[A][B])
                    { std::snprintf(Buf,sizeof(Buf),"pair %d %d %d %d %d\n",A+1,B+1,Passes[A][B],Passes[B][A],Contacts[A][B]); Out+=Buf; }
            return Out;
        }
        // A line that does not parse leaves the store empty: a damaged file starts a new series rather than a wrong one.
        bool Decode(const char* Text)
        {
            *this=FStore();
            if(!Text) return false;
            unsigned long long S=0; int32_t N=0, Used=0;
            if(std::sscanf(Text,"series %llu %d%n",&S,&N,&Used)!=2 || N<0 || N>MaxRaces) { *this=FStore(); return false; }
            Seed=S;
            const char* P=Text+Used;
            if(*P==' ')
            {
                if(std::sscanf(P," %d%n",&Cars,&Used)!=1 || Cars<1 || Cars>MaxCars) { *this=FStore(); return false; }
                P+=Used;
            }
            while(*P=='\n' || *P=='\r') ++P;
            for(int32_t I=0;I<N;++I)
            {
                int32_t Index=0, Laps=0;
                if(std::sscanf(P,"race %d %d%n",&Index,&Laps,&Used)!=2 || Index!=I) { *this=FStore(); return false; }
                P+=Used;
                FRace R; R.Laps=Laps;
                for(int32_t C=0;C<Cars;++C)
                {
                    int32_t Car=0, Pos=0, Grid=0, Dnf=0;
                    if(std::sscanf(P," %d:%d:%d:%d%n",&Car,&Pos,&Grid,&Dnf,&Used)!=4 || Car!=C+1) { *this=FStore(); return false; }
                    P+=Used; R.Position[C]=Pos; R.Grid[C]=Grid; R.bDnf[C]=Dnf!=0;
                }
                while(*P=='\n' || *P=='\r') ++P;
                Race[Races++]=R;
            }
            int32_t A=0, B=0, PA=0, PB=0, Ct=0;
            while(std::sscanf(P,"pair %d %d %d %d %d%n",&A,&B,&PA,&PB,&Ct,&Used)==5)
            {
                if(A<1 || B<1 || A>Cars || B>Cars || A==B) { *this=FStore(); return false; }
                Passes[A-1][B-1]=PA; Passes[B-1][A-1]=PB; Contacts[A-1][B-1]=Contacts[B-1][A-1]=Ct;
                P+=Used;
                while(*P=='\n' || *P=='\r') ++P;
            }
            return *P=='\0';
        }
    };
}

#ifdef _MSC_VER
#pragma warning(pop)
#endif
