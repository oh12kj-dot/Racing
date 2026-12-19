#pragma once
namespace EuroRoad
{
    // MC20 coupe front-facing wheel, centered on the already animated
    // grip. Wheel-local X points away from driver; this is not the DB11 rim.
    inline FMesh Mc20Steering()
    {
        FMesh M;
        constexpr double R=15.65;
        constexpr int Rows=80,Cols=14;
        const FColor WheelPad(38,41,44,218),GripSuede(31,33,36,229),CarbonWeave(40,43,48,208),
            Edge(86,89,93,178),Button(31,33,37,206),BlueCap(60,70,118,174);
        auto Ring=[&](double A) {
            const double Sn=FMath::Sin(A),Cs=FMath::Cos(A);
            const double D=-Cs-.64;
            const double Hinge=D<-.06?0.:D>.06?D:Sq(D+.06)/.24;
            return FVector(.41*Sn,R*Sn,R*(Cs+.5*Hinge));
        };
        for(int J=0;J<Rows;++J)
        {
            const double T=2.*PI*J/Rows,V=FMath::Cos(T);
            const FVector P=Ring(T),Tg=(Ring(T+.001)-Ring(T-.001)).GetSafeNormal();
            const FVector N=FVector::CrossProduct(X,Tg).GetSafeNormal(),Ax=FVector::CrossProduct(Tg,N).GetSafeNormal();
            const double D=1.43+.16*Bell((FMath::Abs(V)-.14)/.27);
            const FColor C=V>.78||V<-.79?CarbonWeave:GripSuede;
            for(int K=0;K<Cols;++K)
            {
                const double A=2.*PI*K/Cols,Sn=FMath::Sin(A),Cs=FMath::Cos(A);
                M.Vertex(P+Ax*(1.54*Cs)+N*(D*Sn),(Ax*(Cs/1.54)+N*(Sn/D)).GetSafeNormal(),C);
            }
        }
        for(int J=0;J<Rows;++J)for(int K=0;K<Cols;++K)
        {
            const int L=J*Cols+K,N=J*Cols+(K+1)%Cols;
            const int L2=((J+1)%Rows)*Cols+K,N2=((J+1)%Rows)*Cols+(K+1)%Cols;
            M.Tri(L,N,L2);M.Tri(N,N2,L2);
        }
        for(double S:{-1.,1.})
        {
            // Lateral control pods are molded paddles spanning the hub to
            // the thumb grips. They are distinct from the shift blades behind.
            auto Wing=[&](double T,double A){
                const double Co=FMath::Cos(A),Si=FMath::Sin(A);
                return FVector(.1+.68*T+(1.28-.43*T)*FMesh::Round(Co,.68),S*FMath::Lerp(4.7,15.69,T),
                    1.02+.34*T+(2.34-.76*T)*FMesh::Round(Si,.64));
            };
            M.Patch(13,24,[&](int J,int K){return Wing(J/12.,-S*2.*PI*K/24.);},CarbonWeave,true);
            // Two close-sided webs with a real open slot below the hub, not
            // the widely splayed generic diagonal braces.
            auto Web=[&](double T,double A){
                const double Co=FMath::Cos(A),Si=FMath::Sin(A);
                return FVector(-.14+.47*T+1.08*FMesh::Round(Co,.72),
                    S*(1.65+.82*Ease(T))+.65*FMesh::Round(Si,.66),
                    FMath::Lerp(-4.72,-13.62,T));
            };
            M.Patch(13,16,[&](int J,int K){return Web((12-J)/12.,2.*PI*K/16.);},CarbonWeave,true);
            M.Patch(11,7,[&](int J,int K){
                const double T=(10-J)/10.,V=K/6.;
                return FVector(1.18+T*.22,S*(9.45+V*2.57+.57*T),FMath::Lerp(-6.,7.65,T));
            },Satin);
            // Two control keys molded into the face; physical support for
            // a circular thumb selector visibly *below* the lateral spoke.
            for(int I=0;I<2;++I)
                M.Oval({-1.04+.13*I,S*(8.21+2.36*I),1.20},{.43,.91,.42},Button,12);
            const FVector Knob(-.97,S*7.43,-4.31);
            M.Rod({-.14,S*8.18,.36},Knob+X*.62,1.19,WheelPad,12);
            M.Rod(Knob+X*.96,Knob-X*.46,1.25,Edge,28);
            M.Rod(Knob-X*.47,Knob-X*.66,1.04,S<0.?BlueCap:Button,28);
        }
        // Nearly round airbag pad. In front view its width is ~.38 of the
        // wheel span (OEM image 02); the lower spokes disappear behind it.
        M.Oval({-.87,0.,.37},{2.12,6.58,6.43},WheelPad,40);
        const FVector Cap(-2.80,0.,.42);
        M.Rod(Cap+X*.22,Cap-X*.20,2.29,Edge,40);
        M.Rod(Cap-X*.21,Cap-X*.30,2.10,Button,40);
        return M;
    }
}
