#include "RoadMidEngineApproxArt.h"
namespace RoadArt
{
using namespace SpectatorBody;
struct FMidEngineTrimFace{int32 Face; FVector Old[3],New[3];};
#include "RoadMidEngineApproxTrimMap.inl"
#include "RoadMidEngineApproxControls.inl"
#include "Road296MountedCarbonSeat.inl"
#include "RoadMcLarenFinalMountedSeat.inl"
#include "RoadRevueltoFinalMountedSeat.inl"
namespace
{
const FColor Fabric(52,55,60,240), Hide(41,45,50,193), Metal(148,157,166,122), Carbon(30,33,39,215), Bracket(52,55,60,240), Rubber(35,36,38,228);
void AddMesh(FMesh& M,const FVector* P,int32 Count,FColor C)
{
    // Preserve exact source triangle coordinates; accumulate smooth normals
    // within each material group, without blending across upholstery/outer shell.
    TMap<FIntVector,int32> Index;
    TArray<FVector> Norm;
    TArray<FIntVector> Faces;
    TArray<int32> SourceFaces;
    for(int32 I=0;I<Count;++I)
    {
        const FVector A=P[I*3],B=P[I*3+1],D=P[I*3+2];
        const FVector N=(B-A).Cross(D-A);
        if(N.SizeSquared()<1.e-13)continue;
        int32 Id[3]{};
        for(int32 K=0;K<3;++K)
        {
            const FVector Q=P[I*3+K];
            const FIntVector Key(FMath::RoundToInt(Q.X*1.e6),FMath::RoundToInt(Q.Y*1.e6),FMath::RoundToInt(Q.Z*1.e6));
            if(const int32* Found=Index.Find(Key))Id[K]=*Found;
            else {Id[K]=Norm.Add(FVector::ZeroVector);Index.Add(Key,Id[K]);}
            Norm[Id[K]]+=N;
        }
        Faces.Add(FIntVector(Id[0],Id[1],Id[2]));SourceFaces.Add(I);
    }
    for(int32 I=0;I<Faces.Num();++I)
    {
        const int32 Start=M.P.Num(),F=SourceFaces[I]*3;
        const auto& T=Faces[I];
        M.Vertex(P[F],Norm[T.X].GetSafeNormal(),C);
        M.Vertex(P[F+1],Norm[T.Y].GetSafeNormal(),C);
        M.Vertex(P[F+2],Norm[T.Z].GetSafeNormal(),C);
        M.Tri(Start,Start+1,Start+2);
    }
}
template<int NV,int NF>
void AppendClosed(FMesh& M,const FVector (&V)[NV],const int32 (&I)[NF][3],FColor Shade)
{
    TArray<FVector> Norm;Norm.Init(FVector::ZeroVector,NV);
    for(const auto& T:I)
    {
        const FVector N=(V[T[1]]-V[T[0]]).Cross(V[T[2]]-V[T[0]]);
        for(int K:T)Norm[K]+=N;
    }
    const int Start=M.P.Num();
    for(int K=0;K<NV;++K)M.Vertex(V[K],Norm[K].GetSafeNormal(),Shade);
    for(const auto& T:I)M.Tri(Start+T[0],Start+T[1],Start+T[2]);
}
void AppendGrid(FMesh& M,const FVector* P,int32 Rows,int32 Cols,FColor Shade,FColor EdgeShade)
{
    // Exact closed_grid fixture topology, including rear skin.
    const int32 Count=Rows*Cols,Start=M.P.Num();
    TArray<FIntVector> Faces;
    for(int32 R=0;R<Rows-1;++R)for(int32 K=0;K<Cols-1;++K)
    {
        const int32 A=R*Cols+K,C=A+Cols;
        Faces.Add(FIntVector(A,C,A+1));Faces.Add(FIntVector(A+1,C,C+1));Faces.Add(FIntVector(A+Count,A+1+Count,C+Count));Faces.Add(FIntVector(A+1+Count,C+1+Count,C+Count));
    }
    TArray<int32> Edge;for(int32 K=0;K<Cols;++K)Edge.Add(K);
    for(int32 R=1;R<Rows;++R)Edge.Add(R*Cols+Cols-1);
    for(int32 K=Cols-2;K>=0;--K)Edge.Add((Rows-1)*Cols+K);
    for(int32 R=Rows-2;R>0;--R)Edge.Add(R*Cols);
    for(int32 I=0;I<Edge.Num();++I)
    {
        const int32 A=Edge[I],C=Edge[(I+1)%Edge.Num()];
        Faces.Add(FIntVector(A,A+Count,C));Faces.Add(FIntVector(C,A+Count,C+Count));
    }
    TArray<FVector> Norm;Norm.Init(FVector::ZeroVector,Count*2);
    for(const auto& T:Faces)
    {
        const FVector N=(P[T.Y]-P[T.X]).Cross(P[T.Z]-P[T.X]);Norm[T.X]+=N;Norm[T.Y]+=N;Norm[T.Z]+=N;
    }
    for(int32 I=0;I<Count*2;++I)
    {
        const int32 Col=I%Cols;const bool Bolster=FMath::Abs(2.*double(Col)/double(Cols-1)-1.)>.72;
        M.Vertex(P[I],Norm[I].GetSafeNormal(),I>=Count||Bolster?EdgeShade:Shade);
    }
    for(const auto& T:Faces)M.Tri(Start+T.X,Start+T.Y,Start+T.Z);
}
template<typename T,int32 N>
T Sample(const T (&P)[N],double U)
{
    const double SampleAt=FMath::Clamp(U,0.,1.)*double(N-1);
    const int32 I=FMath::Min(N-2,FMath::FloorToInt(SampleAt));
    return FMath::Lerp(P[I],P[I+1],SampleAt-I);
}
double Ease(double U){U=FMath::Clamp(U,0.,1.);return U*U*(3.-2.*U);}
}
bool IsApproxMidEngineFamily(int32 Family){return Family>=13&&Family<=15;}
bool SplitApproxMidEngineTrim(int32 Family,FMesh& Shared,FMesh& Original,FMesh& Candidate)
{
    const FMidEngineTrimFace* Map=nullptr;int32 Count=0,Expected=0;
    switch(Family)
    {
        case 13:Map=MidEngineTrim13Faces;Count=UE_ARRAY_COUNT(MidEngineTrim13Faces);Expected=MidEngineTrim13Expected;break;
        case 14:Map=MidEngineTrim14Faces;Count=UE_ARRAY_COUNT(MidEngineTrim14Faces);Expected=MidEngineTrim14Expected;break;
        case 15:Map=MidEngineTrim15Faces;Count=UE_ARRAY_COUNT(MidEngineTrim15Faces);Expected=MidEngineTrim15Expected;break;
        default:return false;
    }
    // Full-native ordered source fingerprint, all-or-nothing before mutation.
    if(Shared.I.Num()!=Expected*3)return false;
    TArray<bool> Claimed;Claimed.Init(false,Expected);
    for(int32 J=0;J<Count;++J)
    {
        const auto& Info=Map[J];
        if(Info.Face<0||Info.Face>=Expected||Claimed[Info.Face])return false;
        Claimed[Info.Face]=true;const int32 Face=Info.Face*3;
        for(int32 K=0;K<3;++K)if(!Shared.P[Shared.I[Face+K]].Equals(Info.Old[K],.0005))
        {
            UE_LOG(LogTemp,Warning,TEXT("Mid-engine approximate trim fingerprint mismatch family=%d face=%d; preserving original cabin"),Family,Info.Face);return false;
        }
    }
    for(int32 J=0;J<Count;++J)
    {
        const auto& Info=Map[J];const int32 Face=Info.Face*3;
        const FVector OldN=(Info.Old[1]-Info.Old[0]).Cross(Info.Old[2]-Info.Old[0]).GetSafeNormal();
        const FVector NewN=(Info.New[1]-Info.New[0]).Cross(Info.New[2]-Info.New[0]).GetSafeNormal();
        const FQuat Rotate=OldN.IsNearlyZero()||NewN.IsNearlyZero()?FQuat::Identity:FQuat::FindBetweenNormals(OldN,NewN);
        const int32 O=Original.P.Num(),N=Candidate.P.Num();
        for(int32 K=0;K<3;++K)
        {
            const int32 V=Shared.I[Face+K];Original.P.Add(Shared.P[V]);Original.N.Add(Shared.N[V]);Original.C.Add(Shared.C[V]);Original.UV.Add(Shared.UV[V]);
            Candidate.P.Add(Info.New[K]);Candidate.N.Add(Rotate.RotateVector(Shared.N[V]));Candidate.C.Add(Shared.C[V]);Candidate.UV.Add(Shared.UV[V]);
        }
        Original.I.Append({O,O+1,O+2});Candidate.I.Append({N,N+1,N+2});
    }
    TArray<int32> Keep;Keep.Reserve(Shared.I.Num()-Count*3);
    for(int32 I=0;I<Shared.I.Num();I+=3)if(!Claimed[I/3])Keep.Append({Shared.I[I],Shared.I[I+1],Shared.I[I+2]});
    Shared.I=MoveTemp(Keep);
    UE_LOG(LogTemp,Display,TEXT("Mid-engine approximate trim fingerprint family=%d %d/%d matched"),Family,Count,Count);
    return true;
}
FMesh ApproxMidEnginePedal(int32 K)
{
    FMesh M;
    if(K==1){AddMesh(M,MidEnginePedal1Rim,MidEnginePedal1RimCount,Metal);AddMesh(M,MidEnginePedal1Face,MidEnginePedal1FaceCount,Rubber);AddMesh(M,MidEnginePedal1Lever,MidEnginePedal1LeverCount,Bracket);}
    if(K==2){AddMesh(M,MidEnginePedal2Rim,MidEnginePedal2RimCount,Metal);AddMesh(M,MidEnginePedal2Face,MidEnginePedal2FaceCount,Rubber);AddMesh(M,MidEnginePedal2Lever,MidEnginePedal2LeverCount,Bracket);}
    return M;
}
FMesh ApproxMidEngineFixedFootwell()
{
    FMesh M;AddMesh(M,MidEnginePedal1Mount,MidEnginePedal1MountCount,Bracket);
    AddMesh(M,MidEnginePedal2Mount,MidEnginePedal2MountCount,Bracket);AddMesh(M,MidEngineFootrest,MidEngineFootrestCount,Rubber);return M;
}
FMesh ApproxMidEngineMountedSeat(int32 Family,bool bBack)
{
    FMesh M;
    switch(Family)
    {
        case 13:
            if(bBack)
            {
                AddMesh(M,F296NewBackPad,F296NewBackPadTriangles,Fabric);AddMesh(M,F296NewBackShell,F296NewBackShellTriangles,Carbon);
                AddMesh(M,F296NewBareWing,F296NewBareWingTriangles,Carbon);AddMesh(M,F296NewBridge,F296NewBridgeTriangles,Carbon);
            }
            else
            {
                AddMesh(M,F296NewCushionPad,F296NewCushionPadTriangles,Fabric);AddMesh(M,F296NewCushionShell,F296NewCushionShellTriangles,Carbon);
                AddMesh(M,F296NewRails,F296NewRailsTriangles,Metal);
            }
            break;
        case 14:
            if(bBack)
            {
                AppendGrid(M,McLarenFinalBackVertices,McLarenFinalBackRows,McLarenFinalBackCols,Fabric,Carbon);
                AppendGrid(M,McLarenFinalHeadVertices,McLarenFinalHeadRows,McLarenFinalHeadCols,Hide,Carbon);
            }
            else {AppendGrid(M,McLarenFinalCushionVertices,McLarenFinalCushionRows,McLarenFinalCushionCols,Fabric,Carbon);AppendClosed(M,McLarenFinalMountVertices,McLarenFinalMountTriangles,Metal);}
            break;
        case 15:
            if(bBack)
            {
                AppendGrid(M,RevueltoFinalBackVertices,RevueltoFinalBackRows,RevueltoFinalBackCols,Hide,Carbon);
                AppendGrid(M,RevueltoFinalHeadVertices,RevueltoFinalHeadRows,RevueltoFinalHeadCols,Hide,Carbon);
            }
            else {AppendGrid(M,RevueltoFinalCushionVertices,RevueltoFinalCushionRows,RevueltoFinalCushionCols,Hide,Carbon);AppendClosed(M,RevueltoFinalMountVertices,RevueltoFinalMountTriangles,Metal);}
            break;
        default:break;
    }
    return M;
}
FVector ApproxMidEnginePedalCentre(int32 K){return K==1?FVector(84.,-44.3,31.1):K==2?FVector(84.,-31.,31.5):FVector::ZeroVector;}
FVector ApproxMidEnginePedalHalf(int32 K){return K==1||K==2?FVector(2.23,3.2,5.3):FVector::ZeroVector;}
FVector ApproxMidEnginePedalPivot(int32 K){return K==1?MidEnginePedal1Pivot:K==2?MidEnginePedal2Pivot:FVector::ZeroVector;}
double ApproxMidEnginePedalTravel(int32 K){return K==1?MidEnginePedal1Travel:K==2?MidEnginePedal2Travel:0.;}
FVector ApproxMidEnginePelvis(int32 Family){return Family==13?FVector(-9.,-37.,40.35):FVector(-9.,-37.,38.35);}
FVector ApproxMidEngineWheel(int32 Family){return Family==13?FVector(19.,-37.,75.5):Family==14?FVector(15.,-37.,75.):FVector(18.,-37.,75.);}
double ApproxMidEngineReclineDegrees(int32 Family){return Family==14?30.:25.;}
double ApproxMidEngineHeadNodDegrees(int32 Family){return Family==14?-10.:0.;}
void MidEngineApproxFootPose(int32 Family,int32 Side,double Brake,double Gas,double Transfer,FVector& Ankle,FQuat& Boot,FVector& KneePole)
{
    Brake=FMath::Clamp(Brake,0.,1.);Gas=FMath::Clamp(Gas,0.,1.);Transfer=FMath::Clamp(Transfer,0.,1.);
    double Pole=0.,Pitch=0.;
    if(!Side)
    {
        Ankle=Family==13?MidEnginePark13:Family==14?MidEnginePark14:MidEnginePark15;
        Pole=Family==15?7.5:5.;
    }
    else
    {
        const FVector A=Sample(MidEnginePedal2Ankle,Gas),B=Sample(MidEnginePedal1Ankle,Brake);
        const double AnkleX=Transfer<.25?FMath::Lerp(A.X,MidEngineTransferSafeX,Ease(Transfer/.25)):Transfer>.75?FMath::Lerp(MidEngineTransferSafeX,B.X,Ease((Transfer-.75)/.25)):MidEngineTransferSafeX;
        const double AnkleY=FMath::Lerp(A.Y,B.Y,Ease((Transfer-.25)/.5));
        const double Pb=Brake*2.,Pg=Gas*2.;const int32 Ib=FMath::Min(1,FMath::FloorToInt(Pb)),Ig=FMath::Min(1,FMath::FloorToInt(Pg));
        const auto ZAt=[&](int32 I,int32 J){return Sample(MidEngineTransferAnkle[I][J],Transfer).Z;};
        const double AnkleZ=FMath::Lerp(FMath::Lerp(ZAt(Ib,Ig),ZAt(Ib,Ig+1),Pg-Ig),FMath::Lerp(ZAt(Ib+1,Ig),ZAt(Ib+1,Ig+1),Pg-Ig),Pb-Ib);
        Ankle=FVector(AnkleX,AnkleY,AnkleZ);if(Transfer<=0.)Ankle=A;else if(Transfer>=1.)Ankle=B;
        Pitch=Sample(MidEnginePedal1Pitch,Brake)*Ease((Transfer-.75)/.25);
        const double GasPole=Family==14?-16.:-20.,BrakePole=Family==14?-25.:Family==15?-27.5:-20.;
        Pole=FMath::Lerp(GasPole,BrakePole,FMath::Clamp((Transfer-.25)/.5,0.,1.));
    }
    Boot=FQuat(FVector::RightVector,-FMath::DegreesToRadians(Pitch));
    const double Sign=Side?1.:-1.;
    const FVector Hip=ApproxMidEnginePelvis(Family)+FVector(0.,Sign*9.,0.);
    KneePole=FQuat((Ankle-Hip).GetSafeNormal(),FMath::DegreesToRadians(Pole)).RotateVector(FVector(0.,Sign*.12,1.));
}
void MidEngineApproxArmPreference(int32 Family,int32 Side,double RollDeg,double& ProtractionDeg,double& Pole)
{
    // Tested legal endpoint preferences, smooth interpolation between signed
    // samples. Runtime solver must still enforce its existing hard ROM guards.
    const double (*Neutral)[2]=Family==13?MidEngineArm13Zero:Family==14?MidEngineArm14Zero:MidEngineArm15Zero;
    const double (*Edge)[2]=Family==13?(RollDeg<0.?MidEngineArm13Neg:MidEngineArm13Pos):Family==14?(RollDeg<0.?MidEngineArm14Neg:MidEngineArm14Pos):(RollDeg<0.?MidEngineArm15Neg:MidEngineArm15Pos);
    const double W=Ease(FMath::Abs(RollDeg)/30.);const int32 S=Side?1:0;
    ProtractionDeg=FMath::Lerp(Neutral[S][0],Edge[S][0],W);Pole=FMath::Lerp(Neutral[S][1],Edge[S][1],W);
}
}
