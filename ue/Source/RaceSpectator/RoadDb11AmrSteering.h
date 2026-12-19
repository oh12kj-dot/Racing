#pragma once
namespace EuroRoad
{
    // 2019 DB11 AMR, separate from the MC20 wheel. Preserve the original
    // hand-contact datum. Normalized front and opposite-3Q photo picks are
    // given in docs/road-metrology/r8/db11-amr-wheel-guide.md.
    inline FMesh DbAmrSteering()
    {
        FMesh M;
        constexpr int32 Rows=96, Slices=18;
        constexpr double RimY=16.25;
        constexpr FColor Woven(44,46,52,214), Suede(39,41,45,226),
            Pad(49,51,56,216), PadEdge(33,35,40,198), Polished(110,110,113,152),
            Bezel(23,25,29,196);
        auto Section=[&](double T)
        {
            const double U=FMath::Sin(T), V=FMath::Cos(T);
            const double B=V<0.?FMath::Pow(-V,7.)*.96:0.;
            return FVector(.36*Sq(V)+.49*B,
                RimY*FMesh::Round(U,V<0.?.90:.94),
                16.02*FMesh::Round(V,V<0.?.86:.94)+B);
        };
        for(int32 J=0;J<Rows;++J)
        {
            const double T=2.*PI*J/Rows;
            const FVector C=Section(T);
            const FVector Tangent=(Section(T+.001)-Section(T-.001)).GetSafeNormal();
            const FVector SideNormal=FVector::CrossProduct(Tangent,X).GetSafeNormal();
            const FVector Axial=FVector::CrossProduct(SideNormal,Tangent).GetSafeNormal();
            const double V=FMath::Cos(T);
            const double Grip=Bell((FMath::Abs(V)-.13)/.28);
            const double Radial=1.47+.24*Grip+(V<0.?.16*FMath::Pow(-V,6.):0.);
            const double Depth=1.61+.19*Grip;
            const double K=Ease((V-.754)/.082)+Ease((-V-.835)/.069);
            const auto Mix=[&](uint8 A,uint8 B){return uint8(FMath::RoundToInt(FMath::Lerp(double(A),double(B),K)));};
            const FColor Finish(Mix(Suede.R,Woven.R),Mix(Suede.G,Woven.G),Mix(Suede.B,Woven.B),Mix(Suede.A,Woven.A));
            for(int32 I=0;I<Slices;++I)
            {
                const double A=2.*PI*I/Slices;
                const double U=FMath::Cos(A), W=FMath::Sin(A);
                M.Vertex(C+Axial*(Depth*U)+SideNormal*(Radial*W),
                    (Axial*(U/Depth)+SideNormal*(W/Radial)).GetSafeNormal(),Finish);
            }
        }
        for(int32 J=0;J<Rows;++J) for(int32 I=0;I<Slices;++I)
        {
            const int32 A=J*Slices+I, B=J*Slices+(I+1)%Slices;
            const int32 C=((J+1)%Rows)*Slices+I,D=((J+1)%Rows)*Slices+(I+1)%Slices;
            M.Tri(A,B,C); M.Tri(B,D,C);
        }

        // One flared lower yoke, not two disconnected sticks. Smoothly
        // carries the carbon face from the underside of the airbag to
        // the flattened, carbon-faced lower section of the rim.
        const auto Yoke=[&](double T,double U)
        {
            const double Half=2.30+4.22*Ease((T-.28)/.72)+.52*Bell(T/.19);
            return FVector(-.16-.52*FMath::Sin(PI*T*.82)+.51*Sq(U),Half*U,
                FMath::Lerp(-6.88,-15.42,T)+.98*Sq(U)*Ease((T-.4)/.6));
        };
        M.Patch(23,19,[&](int32 J,int32 I){return Yoke((22-J)/22.,(18.-2.*I)/18.);},Woven);
        for(double Sign:{-1.,1.})
            M.Patch(23,5,[&](int32 J,int32 I)
            {
                const double T=Sign>0.?J/22.:(22-J)/22.;
                return Yoke(T,Sign)+X*(2.13*I/4.);
            },Woven);

        // The horn/airbag has a shallow molded, rolled outline; the bright
        // edge is a real narrow return through this section, not a decal.
        const auto Face=[&](double A,double Radius,double Ax)
        {
            const double C=FMath::Cos(A),S=FMath::Sin(A);
            return FVector(Ax,Radius*8.56*FMesh::Round(C,.90)*(1.+.042*S),
                -1.11+Radius*7.98*FMesh::Round(S,.89));
        };
        struct FRing { double Rad, Ax; FColor Finish; };
        const FRing Steps[]={{1.028,1.20,PadEdge},{1.000,.13,PadEdge},
            {.984,-.89,Polished},{.944,-1.47,Polished},{.899,-1.68,PadEdge},
            {.871,-1.86,Pad},{.568,-2.08,Pad},{.001,-2.13,Pad}};
        for(int32 J=0;J<UE_ARRAY_COUNT(Steps)-1;++J)
            M.Patch(2,72,[&](int32 T,int32 I)
            {
                const auto& Step=Steps[J+T];
                return Face(-2.*PI*I/72.,Step.Rad,Step.Ax);
            },Steps[J].Finish,true);
        // A smooth centered nose closes the tiny conventional fan tip.
        const int32 Centre=M.P.Num();
        M.Vertex({-2.13,0.,-1.11},-X,Pad);
        for(int32 I=0;I<72;++I)
            M.Tri(Centre,Centre-72+I,Centre-72+(I+1)%72);

        for(double Sign:{-1.,1.})
        {
            // Continuous drop shoulder and small thumb well toward each
            // rim tangent. These bodies really bridge pad and rim.
            const auto Wing=[&](double T,double A)
            {
                const double U=FMesh::Round(FMath::Cos(A),.65), V=FMesh::Round(FMath::Sin(A),.74);
                return FVector(.31+.46*T+(1.53-.62*T)*V,
                    Sign*FMath::Lerp(6.18,16.31,T),
                    -.49+.58*T+(3.47-1.89*Ease(T))*U);
            };
            M.Skin(18,36,[&](int32 J,double A){return Wing(J/17.,A);},PadEdge);
            const auto KeyPanel=[&](double T,double U)
            {
                const double Z0=FMath::Lerp(3.17,1.15, T)-U*(FMath::Lerp(7.20,2.60,T));
                return FVector(-1.25+.46*T+.23*Sq(2.*U-1.),
                    Sign*FMath::Lerp(8.05,14.14,T),Z0);
            };
            M.Patch(15,9,[&](int32 J,int32 I) {
                return KeyPanel(Sign>0.?J/14.:(14-J)/14.,(8-I)/8.);
            },Bezel);
            M.Rod({-1.24,Sign*12.54,-.05},{-1.11,Sign*14.16,-.05},.60,Polished,24,.87);
        }
        return M;
    }
}
