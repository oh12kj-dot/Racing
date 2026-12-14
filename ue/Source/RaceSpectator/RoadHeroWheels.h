#pragma once
// Built in wheel-local coordinates. The rigid rotor rotates with its hub;
// the independent caliper follows the root's carrier, never tire roll.
struct FHeroRoadAxle
{
    HeroRoadModel Model;
    bool Front;
    double Sign,Radius,Half,Bead,RotRadius,WheelHalf,FaceY;
    FVector Axis;
    FHeroRoadAxle(HeroRoadModel M,bool F,double S):Model(M),Front(F),Sign(S),Axis(Y*S)
    {
        const FHeroFitment T=HeroFitment(M);
        Radius=F?T.FrontRadius:T.RearRadius;
        Half=F?T.FrontHalf:T.RearHalf;
        const bool Audi=M==HeroRoadModel::R8;
        Bead=25.4;
        RotRadius=Audi?(F?19.:17.8):(F?19.5:19.);
        WheelHalf=Audi?(F?10.78:13.96):(F?12.065:13.335);
        FaceY=Half-1.13;
    }
    FVector Rad(double A) const { return X*FMath::Cos(A)+Z*FMath::Sin(A); }
    template<typename Step>
    void Revolve(FMesh& M,int32 Count,int Facets,Step P,FColor Shade) const
    {
        M.Patch(Count,Facets,[&](int J,int K){
            const auto V=P(J);
            return Axis*V.X+Rad(Sign*2.*PI*K/Facets)*V.Y;
        },Shade,true);
    }
    FMesh RollingMesh() const
    {
        using namespace HeroRoad;
        FMesh M;
        const bool Audi=Model==HeroRoadModel::R8;
        const double W=Half,R=Radius,H=Bead;
        const FVector2D RubberProfile[]={{-W+.90,H-.58},{-W+.17,H+1.4},{-W,R-2.95},{-W+1.16,R-1.09},
            {-W+2.55,R},{-7.56,R},{-7.27,R-.62},{-6.49,R-.62},{-6.31,R},{-.64,R},{-.51,R-.63},
            {.51,R-.63},{.64,R},{6.31,R},{6.49,R-.62},{7.27,R-.62},{7.56,R},{W-2.55,R},
            {W-1.16,R-.89},{W,R-2.8},{W+.04,H+2.15},{W-.07,H+.97},{W-1.12,H-.52}};
        M.Skin(UE_ARRAY_COUNT(RubberProfile),80,[&](int J,double A){
            return Rad(A)*RubberProfile[J].Y+Y*RubberProfile[J].X;
        },Rubber,false,true);
        const auto Shell=[&](std::initializer_list<FVector2D> L,FColor Ink,int N=64){
            Revolve(M,int32(L.size()),N,[&](int J){return L.begin()[J];},Ink);
        };
        Shell({{W-.15,H+.87},{W+.040,H+1.14},{W+.041,H+1.48},{W-.10,H+1.78}},FColor(41,44,47,220));
        Shell({{W-.041,R-4.68},{W+.047,R-4.52},{W+.044,R-4.19},{W-.019,R-4.02}},FColor(44,46,48,214));
        // Fine block sipes in the outer shoulder of the road tire, not
        // raised black treads penetrating the asphalt.
        for(int K=0;K<54;++K)
        {
            const double T=2.*PI*K/54.;
            const double Z0=.08*FMath::Sin(T*7.);
            M.Line(Rad(T)*(R-2.92)+Axis*(W+.048),
                Rad(T+.015)*(R-3.85+Z0)+Axis*(W+.047),Axis,.092,FColor(38,40,42,221));
        }
        const FColor Alloy=Audi?FColor(132,139,147,122):FColor(87,97,108,125);
        const FColor CutTone=Audi?FColor(198,203,208,115):FColor(129,140,151,119);
        const FColor RimWell=Audi?FColor(68,76,86,133):FColor(49,58,65,135);
        Shell({{-WheelHalf+.9,H+.31},{-WheelHalf,H-.18},{-WheelHalf+.56,H-1.04},{-WheelHalf+1.4,H-1.06},
            {FaceY-3.8,H-1.6},{FaceY-1.69,H-1.43},{FaceY+.65,H-1.14},{FaceY+1.26,H-.55},
            {FaceY+1.37,H-.09},{FaceY+1.14,H+.24}},RimWell);
        Shell({{FaceY+.095,H+.175},{FaceY+1.03,H+.10},{FaceY+1.32,H-.23},{FaceY+1.38,H-.48},
            {FaceY+1.18,H-.86}},CutTone);
        Shell({{FaceY+1.21,H-.64},{FaceY+.88,H-1.19},{FaceY+.35,H-1.54},{FaceY-.19,H-1.55}},Alloy);
        const double C=FaceY-(Audi?8.42:8.02);
        const FColor Rotor=Audi?FColor(112,115,112,160):FColor(143,149,154,129);
        Shell({{C-1.46,9.13},{C-1.46,RotRadius-.22},{C-1.25,RotRadius},
            {C+.93,RotRadius},{C+1.25,RotRadius-.18},{C+1.27,8.91}},Rotor);
        Shell({{C+1.21,9.14},{FaceY-4.72,8.8},{FaceY-3.18,7.62},{FaceY-2.1,6.96}},Black,48);
        Shell({{C+1.304,RotRadius-.5},{C+1.30,RotRadius-1.03}},Satin,72);
        for(int Row=0;Row<(Audi?3:2);++Row) for(int K=0;K<34;++K)
        {
            const double A=2.*PI*(K+.22*Row)/34.;
            const double D=RotRadius-1.46-Row*2.15;
            const FVector T=Axis*(C+1.329)+Rad(A)*D;
            if(Audi) {
                // Tiny bore mouth on the rotor face; a full shaded sphere
                // per cross-drilling wasted 70k triangles and looked riveted.
                const int32 C0=M.P.Num();
                M.Vertex(T,Axis,Inlet);
                for(int J=0;J<7;++J) M.Vertex(T+Rad(2.*PI*J/7.)*.204,Axis,Inlet);
                for(int J=0;J<7;++J) M.Tri(C0,C0+1+J,C0+1+(J+1)%7);
            }
            else M.Line(T,Axis*(C+1.329)+Rad(A+.036)*(D-.71),Axis,.15,Seal);
        }
        const int Count=Audi?5:10;
        for(int I=0;I<Count;++I) for(double B:{-1.,1.})
        {
            const double A=2.*PI*I/Count;
            const double Base=(Audi?.036:.040)*B;
            const int32 Layers=Audi?8:7;
            M.Skin(Layers,Audi?12:10,[&](int J,double T){
                const double Q=J/double(Layers-1),D=FMath::Lerp(Audi?5.9:6.6,H-1.04,Q);
                const double Sweep=Audi?.010*Sign:.046*Sign*Ease(Q);
                const double Split=Base+(Audi?.175:.033)*B*Ease((Q-.25)/.75);
                const double Theta=A+Sweep+Split;
                const double Edge=Audi?(1.19+.85*Bell((Q-.37)/.31)):(.75+.35*Bell((Q-.18)/.29));
                const FVector P=Rad(Theta)*D;
                const double Y0=FMath::Lerp(FaceY-(Audi?1.98:3.7),FaceY+.51,
                    Ease(Q))-.88*Bell((Q-.53)/.33);
                return P+Rad(Theta+PI*.5)*FMesh::Round(FMath::Cos(T),.60)*Edge+
                    Axis*(Y0+.96*FMesh::Round(FMath::Sin(T),.57));
            },Alloy);
            for(int K=0;K<11;++K)
            {
                const auto Pt=[&](double Q){
                    const double Theta=A+(Audi?.01*Sign:.046*Sign*Ease(Q))+Base+
                        (Audi?.175:.033)*B*Ease((Q-.25)/.75);
                    const double D=FMath::Lerp(Audi?5.9:6.6,H-1.04,Q);
                    return Rad(Theta)*D+Axis*(FMath::Lerp(FaceY-(Audi?1.98:3.7),FaceY+.51,Ease(Q))-.88*Bell((Q-.53)/.33)+.984);
                };
                const double U=.055+.875*K/11.;
                M.Line(Pt(U),Pt(U+.875/11.),Axis,Audi?.49:.267,CutTone);
            }
        }
        M.Ring(Axis*(FaceY-1.11),7.4,1.12,Alloy,34);
        M.Ring(Axis*(FaceY+.26),4.15,.36,Satin,36);
        M.Ring(Axis*(FaceY+.65),3.51,.23,Seal,36);
        for(int I=0;I<5;++I)
        {
            const FVector P=Rad(2.*PI*(I+.125)/5.)*5.55+Axis*(FaceY+.24);
            M.Rod(P-Axis*.62,P+Axis*.26,1.29,Black,14);
            M.Rod(P+Axis*.11,P+Axis*.51,.74,CutTone,6);
        }
        M.Rod(Axis*(FaceY+.13)+Rad(1.76)*(H-.77),Axis*(FaceY+.77)+Rad(1.76)*(H-1.42),.32,Seal,12);
        return M;
    }
    FMesh BrakeCaliper() const
    {
        using namespace HeroRoad;
        const bool Audi=Model==HeroRoadModel::R8;
        FMesh M;
        const FColor Coat=Audi?FColor(106,32,28,131):FColor(181,109,48,129);
        const double C=FaceY-(Audi?8.42:8.02);
        const double A0=Front?(Audi?2.17:2.02):(Audi?1.04:1.38);
        M.Skin(17,16,[&](int J,double A) {
            const double U=-1.+2.*J/16.;
            const double M=(Front?.217:.182)*U+A0;
            const double R=RotRadius-1.25+.70*FMath::Cos(U*PI*.5);
            const double Scale=FMath::Max(.38,FMath::Cos(U*1.35));
            return Rad(M)*(R+2.24*FMesh::Round(FMath::Cos(A),.56)*Scale)+
                Axis*(C+1.82+3.16*Scale*FMesh::Round(FMath::Sin(A),.59));
        },Coat);
        for(int K=0;K<(Front?3:2);++K)
        {
            const double T=A0+.127*(K-(Front?1.:.5));
            const FVector P=Rad(T)*(RotRadius-1.71);
            M.Rod(P+Axis*(C+2.1),P+Axis*(C+4.31),1.04,Coat,14);
            M.Rod(P+Axis*(C+3.9),P+Axis*(C+4.48),.38,Lower,12);
        }
        return M;
    }
};
