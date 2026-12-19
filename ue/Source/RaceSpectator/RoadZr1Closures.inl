// Front luggage-lid shut line, measured in two same-ZTK perspectives, checked in a third.
// X is the fractional half-width of the stamped deck; Q is the longitudinal die station.
// Distances are measured across the joint (cm), not along either axis: the nearly
// longitudinal ends must not grow thinner than the transverse front of the split.
struct FZrShut { double X,Q; };
static double ZrShutLine(double A)
{
    static constexpr FZrShut Stations[]={
        {0.,215.32},{.040,214.75},{.080,213.94},{.120,212.50},
        {.149,211.40},{.172,210.82},{.199,210.60},{.240,209.30},
        {.290,208.40},{.350,207.10},{.390,204.20},{.420,201.20},
        {.450,197.60},{.490,193.},{.5244,187.},{.566,179.},{.5988,173.},
        {.6372,165.},{.662,157.},{.6835,149.},{.705,141.},{.735,132.},
        {.766,120.},{.795,108.},{.815,94.},{.855,80.},{1.,60.}};
    BodyBuck::TStation<FZrShut> R(Stations,UE_ARRAY_COUNT(Stations),A);
    return R.Read(&FZrShut::Q);
}
static double ZrShutDistance(FVector P)
{
    const double U=FMath::Abs(P.Y), Q=ZrShutLine(U);
    const double M=(ZrShutLine(U+.002)-ZrShutLine(FMath::Max(0.,U-.002)))/
                   ((U>=.002?.004:.002+U)*96.);
    return (P.X-Q)/FMath::Sqrt(1.+M*M);
}
template<class F>
void ZrSplitFrontDeck(FMesh& Mesh,int Rows,int Cols,F Coords,FColor Color,bool Loop)
{
    // This is a recess in the original sheet: two turned paint edges and one
    // recessed rubber floor. No black tube, billboard, z-fighting or painted
    // skin spans the seal. Existing lamp / extractor openings stay open.
    constexpr double Gap=.215, Floor=.145, Drop=.47;
    const auto Press=[&](double Q,double U,double V){return Skin(Q,U,V);};
    struct Cut { FVector Param; double D; int Id; };
    const int First=Mesh.P.Num();
    TArray<Cut> Nodes;
    for(int J=0;J<Rows;++J) for(int K=0;K<Cols;++K) {
        const auto C=Coords(J,K); const int Id=Mesh.P.Num();
        FormVertex(Mesh,Nose,Tail,Press,EPressFace::Deck,C,Color);
        Nodes.Add({C,ZrShutDistance(C),Id});
    }
    const auto Hit=[&](const Cut& A,const Cut& B,double D){
        double L=0.,H=1.; const bool In=A.D<=D;
        for(int N=0;N<13;++N) {
            const double Mid=(L+H)*.5;
            if((ZrShutDistance(FMath::Lerp(A.Param,B.Param,Mid))<=D)==In) L=Mid; else H=Mid;
        }
        return Cut{FMath::Lerp(A.Param,B.Param,(L+H)*.5),D,-1};
    };
    const auto Slice=[&](const Cut* In,int N,Cut* Out,double D,bool Lower) {
        int M=0;
        for(int K=0;K<N;++K) {
            const Cut& A=In[(K+N-1)%N];const Cut& B=In[K];
            const bool EA=Lower?A.D>=D:A.D<=D;
            const bool EB=Lower?B.D>=D:B.D<=D;
            if(EA!=EB)Out[M++]=Hit(A,B,D);
            if(EB)Out[M++]=B;
        }
        return M;
    };
    const auto Emit=[&](int I0,int I1,int I2){
        const Cut Start[3]={Nodes[I0],Nodes[I1],Nodes[I2]};
        const double Lo=FMath::Min(Start[0].D,FMath::Min(Start[1].D,Start[2].D));
        const double Hi=FMath::Max(Start[0].D,FMath::Max(Start[1].D,Start[2].D));
        if(Hi<=-Gap||Lo>=Gap){Mesh.Tri(First+I0,First+I1,First+I2);return;}
        const double Bounds[]={-1.e7,-Gap,-Floor,Floor,Gap,1.e7};
        for(int B=0;B<5;++B) {
            if(Hi<Bounds[B]||Lo>Bounds[B+1])continue;
            Cut A[8],Zp[8]; const int NA=Slice(Start,3,A,Bounds[B],true);
            if(NA<3)continue; const int NZ=Slice(A,NA,Zp,Bounds[B+1],false);
            if(NZ<3)continue;
            int Id[8]; FVector P[8];
            for(int K=0;K<NZ;++K) {
                const auto C=Zp[K];
                if(B==0||B==4) {
                    if(C.Id>=0){Id[K]=C.Id;continue;}
                    Id[K]=Mesh.P.Num();
                    FormVertex(Mesh,Nose,Tail,Press,EPressFace::Deck,C.Param,Color);
                } else {
                    const double Dep=Drop*Sat((Gap-FMath::Abs(C.D))/(Gap-Floor));
                    P[K]=Press(C.Param.X,C.Param.Y,1.)-Z*Dep;
                }
            }
            if(B>0 && B<4) {
                FVector N=FVector::CrossProduct(P[1]-P[0],P[2]-P[0]).GetSafeNormal();
                if(N.Z<0.)N=-N;
                for(int K=0;K<NZ;++K){Id[K]=Mesh.P.Num();Mesh.Vertex(P[K],N,B==2?FColor(25,27,29,204):Color);}
            }
            for(int K=1;K<NZ-1;++K)Mesh.Tri(Id[0],Id[K],Id[K+1]);
        }
    };
    for(int J=1;J<Rows;++J) for(int K=0;K<Cols-(Loop?0:1);++K) {
        const int A=J*Cols+K,B=J*Cols+(K+1)%Cols;
        if(Loop && (Mesh.P[First+A-Cols]-Mesh.P[First+B]).SizeSquared()<
                   (Mesh.P[First+A]-Mesh.P[First+B-Cols]).SizeSquared()){
            Emit(A-Cols,B-Cols,B);Emit(A-Cols,B,A);
        }else{Emit(A-Cols,B-Cols,A);Emit(A,B-Cols,B);}
    }
}
