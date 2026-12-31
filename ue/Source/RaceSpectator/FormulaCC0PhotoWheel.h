#pragma once
#if !UE_BUILD_SHIPPING && WITH_EDITOR
#include "SpectatorBodyMesh.h"
#include "CC0FormulaProofData.h"
#include "FormulaCC0RaisedOrigin.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"

// Private exact-source measured wheel and two mounted column sections.
// No default binding, no product asset, no driving/physics effect.
namespace FormulaCC0PhotoWheel
{
    inline bool Load(SpectatorBody::FMesh& Wheel,TArray<CC0FormulaProof::FInteriorSection>& Columns,SpectatorBody::FMesh* Rocker=nullptr)
    {
        FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target"));
        FString Path=FPaths::ConvertRelativePathToFull(Root/TEXT("driver-redesign-20261229/official-base-human-cc0/real-f1-wheel-reference/photo-metrology-wheel-private-matte.fwv"));
        FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);FPaths::NormalizeFilename(Path);FPaths::CollapseRelativeDirectories(Path);
        constexpr int32 Bytes=3097234;
        constexpr uint64 Identity=0x18047f386cbd53dcull;
        TArray<uint8> B;
        if(!Path.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase)||IFileManager::Get().FileSize(*Path)!=Bytes||!FFileHelper::LoadFileToArray(B,*Path)||B.Num()!=Bytes)return false;
        uint64 H=0xcbf29ce484222325ull;FormulaCC0RaisedOrigin::Mix(H,B.GetData(),B.Num());if(H!=Identity)return false;
        int64 At=0;
        auto Take=[&](void* D,int64 N){if(N<0||N>B.Num()-At)return false;FMemory::Memcpy(D,B.GetData()+At,N);At+=N;return true;};
        auto Read=[&](auto& V){return Take(&V,sizeof(V));};
        uint32 Magic=0,Version=0,NT=0,NC=0;
        if(!Read(Magic)||!Read(Version)||!Read(NT)||!Read(NC)||Magic!=0x31565746u||Version!=1||NT!=20872||NC!=2)return false;
        SpectatorBody::FMesh M;M.P.Reserve(NT*3);M.N.Reserve(NT*3);M.C.Reserve(NT*3);M.UV.Reserve(NT*3);M.I.Reserve(NT*3);
        for(uint32 I=0;I<NT;++I)
        {
            FVector P[3],N[3];
            for(int32 J=0;J<3;++J)
            {
                double PX,PY,PZ,NX,NY,NZ;
                if(!Read(PX)||!Read(PY)||!Read(PZ)||!Read(NX)||!Read(NY)||!Read(NZ))return false;
                P[J]=FVector(PX,PY,PZ);N[J]=FVector(NX,NY,NZ);
                if(P[J].ContainsNaN()||N[J].ContainsNaN()||P[J].GetAbsMax()>50.||FMath::Abs(N[J].SizeSquared()-1.)>1.e-6)return false;
            }
            uint8 R,G,Bl,A;if(!Read(R)||!Read(G)||!Read(Bl)||!Read(A))return false;
            const bool bRocker=Rocker&&I>=14844&&I<15302; // exact 458 triangles from source wheel group
            auto& D=bRocker?*Rocker:M;
            const int32 Base=D.P.Num();
            for(int32 J=0;J<3;++J)D.Vertex(P[J]-(bRocker?FVector(2.04,0.,5.46):FVector::ZeroVector),N[J],FColor(R,G,Bl,A));
            D.Tri(Base,Base+1,Base+2);
        }
        if(M.I.Num()!=int32((NT-(Rocker?458:0))*3)||(Rocker&&Rocker->I.Num()!=458*3))return false;
        const TCHAR* Names[]={TEXT("column_shaft"),TEXT("column_bearing")};const uint32 Vs[]={58,112},Is[]={336,672};
        TArray<CC0FormulaProof::FInteriorSection> Parts;
        for(uint32 K=0;K<NC;++K)
        {
            uint32 Len,NV,NI;if(!Read(Len)||!Read(NV)||!Read(NI)||Len==0||Len>40||NV!=Vs[K]||NI!=Is[K])return false;
            ANSICHAR Name[41]{};if(!Take(Name,Len)||FString(ANSI_TO_TCHAR(Name))!=Names[K])return false;
            auto& C=Parts.AddDefaulted_GetRef();C.Name=FName(Names[K]);C.MaterialRole=FName(K==0?TEXT("carbon"):TEXT("outsert"));
            C.Vertices.Reserve(NV);C.Indices.Reserve(NI);
            for(uint32 I=0;I<NV;++I)
            {
                double X,Y,Z;if(!Read(X)||!Read(Y)||!Read(Z))return false;
                FVector V(X,Y,Z);if(V.ContainsNaN()||V.GetAbsMax()>100.)return false;C.Vertices.Add(V);
            }
            for(uint32 I=0;I<NI;++I){uint32 J;if(!Read(J)||J>=NV)return false;C.Indices.Add(int32(J));}
        }
        if(At!=B.Num())return false;
        Wheel=MoveTemp(M);Columns=MoveTemp(Parts);return true;
    }

    // Custom Racing instrument layout, not a reproduction of the real team's
    // display. All values are present in the immutable recorded sim frame.
    struct FPanelState
    {
        int32 Gear=0,Speed=0,RpmTens=0,Brake=0,Throttle=0,Pit=0;
        bool bValid=false;
        int32 Shift() const {return bValid?FMath::Clamp(FMath::RoundToInt((RpmTens*10.-7850.)*15./4095.),0,15):0;}
        int32 Key() const
        {
            if(!bValid)return -2;
            return int32(uint32(Gear+1)|(uint32(Speed)<<4)|(uint32(RpmTens)<<13)|(uint32(Brake)<<24)|(uint32(Throttle)<<26)|(uint32(Pit)<<28));
        }
    };
    inline FPanelState PanelState(int32 Gear,double SpeedMps,double Rpm,double Brake,double Throttle,uint32 Pit)
    {
        FPanelState S;
        if(Gear< -1||Gear>8||!FMath::IsFinite(SpeedMps)||!FMath::IsFinite(Rpm)||!FMath::IsFinite(Brake)||!FMath::IsFinite(Throttle)||
            FMath::Abs(SpeedMps)>511./3.6||Rpm<0.||Rpm>20470.||Brake<0.||Brake>1.||Throttle<0.||Throttle>1.||Pit>4)return S;
        S.Gear=Gear;S.Speed=FMath::RoundToInt(FMath::Abs(SpeedMps)*3.6);S.RpmTens=FMath::RoundToInt(Rpm/10.);
        const auto Level=[](double P){return int32(P>=.05)+int32(P>=.5)+int32(P>=.9);};
        S.Brake=Level(Brake);S.Throttle=Level(Throttle);S.Pit=int32(Pit);S.bValid=true;return S;
    }
    inline uint8 GlyphRow(TCHAR C,int32 Row)
    {
        // Fixed 5x7 raster in metres-independent wheel-centimetre coordinates.
        const uint8* R=nullptr;
        static constexpr uint8 Glyphs[][7]={
            {14,17,19,21,25,17,14},{4,12,4,4,4,4,14},{14,17,1,2,4,8,31},{30,1,1,14,1,1,30},
            {2,6,10,18,31,2,2},{31,16,16,30,1,1,30},{14,16,16,30,17,17,14},{31,1,2,4,8,8,8},
            {14,17,17,14,17,17,14},{14,17,17,15,1,1,14},
            {14,17,17,31,17,17,17},{30,17,17,30,17,17,30},{14,17,16,16,16,17,14},{31,16,16,30,16,16,31},
            {14,17,16,23,17,17,14},{17,17,17,31,17,17,17},{14,4,4,4,4,4,14},{17,18,20,24,20,18,17},
            {16,16,16,16,16,16,31},{17,27,21,21,17,17,17},{17,25,21,19,17,17,17},{14,17,17,17,17,17,14},
            {30,17,17,30,16,16,16},{30,17,17,30,20,18,17},{15,16,16,14,1,1,30},{31,4,4,4,4,4,4},
            {17,17,17,17,17,17,14},{17,17,10,4,10,17,17},{0,0,0,31,0,0,0},{1,2,2,4,8,8,16},{0,0,0,0,0,0,0}
        };
        static constexpr TCHAR Alphabet[]=TEXT("0123456789ABCEGHIKLMNOPRSTUX-/ ");
        for(int32 I=0;Alphabet[I];++I)if(Alphabet[I]==C){R=Glyphs[I];break;}
        return R?R[Row]:0;
    }
    inline SpectatorBody::FMesh Instruments(const FPanelState& S)
    {
        SpectatorBody::FMesh M;
        const FColor Off(13,24,29,40),Text(225,245,247,19),Muted(99,175,185,19),Dark(31,38,40,126);
        const auto Quad=[&](double X,double Y,double Z,double W,double H,FColor C)
        {
            const int32 A=M.P.Num();
            for(double DZ:{-.5,.5})for(double DY:{-.5,.5})M.Vertex(FVector(X,Y+DY*W,Z+DZ*H),-FVector::ForwardVector,C);
            M.Tri(A,A+1,A+2);M.Tri(A+1,A+3,A+2);
        };
        const auto TextAt=[&](const FString& Value,double Y,double Z,double Pitch,FColor Col)
        {
            for(int32 I=0;I<Value.Len();++I)
                for(int32 R=0;R<7;++R)for(int32 K=0;K<5;++K)
                    Quad(-2.045,Y+Pitch*(6*I+K+.5),Z-Pitch*(R+.5),Pitch*.86,Pitch*.86,(GlyphRow(Value[I],R)&(1<<(4-K)))?Col:Off);
        };
        // Active glass source is Y +/-4.85, Z 3.518..8.318, X=-2.02.
        const FString Speed=S.bValid?FString::Printf(TEXT("%3d"),S.Speed):TEXT("---");
        const FString RPM=S.bValid?FString::Printf(TEXT("%5d"),S.RpmTens*10):TEXT("-----");
        const FString Gear=S.bValid?FString::Chr(S.Gear==0?TEXT('N'):S.Gear<0?TEXT('R'):TCHAR('0'+S.Gear)):TEXT("-");
        const TCHAR* Phase[]={TEXT("RACE"),TEXT("CALL"),TEXT("LANE"),TEXT("BOX "),TEXT("EXIT")};
        TextAt(TEXT("KM/H"),-4.52,8.03,.106,Muted);TextAt(TEXT("GEAR"),-1.05,8.03,.083,Muted);TextAt(TEXT("RPM"),1.75,8.03,.106,Muted);
        TextAt(Speed,-4.52,7.18,.18,Text);TextAt(Gear,-.86,7.22,.345,Text);TextAt(RPM,1.40,7.08,.110,Text);
        TextAt(TEXT("BRAKE"),-4.53,4.98,.102,Muted);TextAt(TEXT("THROTTLE"),1.20,4.98,.075,Muted);
        TextAt(S.bValid?FString(Phase[S.Pit]):FString(TEXT("----")),-.96,4.61,.088,Muted);
        for(int32 I=0;I<3;++I)
        {
            Quad(-2.045,-4.18+I*.85,3.88,.70,.34,I<S.Brake?FColor(236,66,46,19):Dark);
            Quad(-2.045,1.65+I*.85,3.88,.70,.34,I<S.Throttle?FColor(40,190,106,19):Dark);
        }
        // Overlay only the inner surface of the measured LEDs, never alter
        // geometry, lenses or real controls. 15 RPM, 3+3 pressure, 4 pit states.
        const auto LED=[&](double X,double Y,double Z,double Radius,FColor C)
        {
            const int32 A=M.P.Num();M.Vertex(FVector(X,Y,Z),-FVector::ForwardVector,C);
            for(int32 I=0;I<12;++I){const double T=2.*PI*I/12.;M.Vertex(FVector(X,Y+Radius*FMath::Cos(T),Z+Radius*FMath::Sin(T)),-FVector::ForwardVector,C);}
            for(int32 I=0;I<12;++I)M.Tri(A,A+1+I,A+1+(I+1)%12);
        };
        for(int32 I=0;I<15;++I)
            LED(-2.105,-4.20601+.60515*I,9.70386,.145,I<S.Shift()?(I<5?FColor(27,224,89,19):I<10?FColor(255,63,53,19):FColor(86,145,255,19)):Dark);
        constexpr double SideZ[]={8.71245,8.14163,7.54077};
        for(int32 I=0;I<3;++I)
        {
            LED(-2.105,-5.58798,SideZ[I],.137,I<S.Brake?FColor(236,66,46,19):Dark);
            LED(-2.105,5.64807,SideZ[I],.137,I<S.Throttle?FColor(40,190,106,19):Dark);
        }
        const double AuxY[]={-7.54077,-6.81974,6.81974,7.54077},AuxZ[]={9.67382,9.37339,9.37339,9.67382};
        for(int32 I=0;I<4;++I)LED(-1.975,AuxY[I],AuxZ[I],.188,S.bValid&&S.Pit==I+1?FColor(255,188,55,19):Dark);
        return M;
    }
}
#endif
