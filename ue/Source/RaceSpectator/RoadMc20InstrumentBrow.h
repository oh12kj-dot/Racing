#pragma once
namespace EuroRoad
{
    // 10.25-inch driver display; outer surround and brow are separate
    // from the glass. Its station is set behind the wheel, but now ahead
    // of the pre-existing dash shelf in the direction the driver sees.
    inline void Mc20InstrumentBrow(FMesh& M,FVector Centre)
    {
        constexpr int32 N=68;
        constexpr FColor Shroud(32,35,39,198), RimRoll(43,47,52,181),
            ScreenRecess(15,17,21,172);
        const auto At=[&](double B,double R,double Depth){
            const double A=FMath::Cos(B), V=FMath::Sin(B);
            const double U=FMesh::Round(A,.46);
            const double H=FMesh::Round(V,V>0.?.53:.34);
            const double W=FMath::Lerp(11.47,15.31,Sat((R-1.)/.39));
            const double Z0=FMath::Lerp(6.15,V>0.?8.75:7.9,Sat((R-1.)/.39))*H
                +(V>0.?.875:.105)*(1.-U*U)*FMath::Abs(H);
            return Centre+FVector(Depth+.073*Z0+1.57*Sq(U)*Ease((R-1.)/.40),
                W*U,Z0);
        };
        for(int32 Band=0;Band<3;++Band)
        {
            constexpr double R[]={1.,1.053,1.191,1.393};
            constexpr double XOff[]={.44,-.655,-1.822,4.55};
            M.Patch(7,N,[&](int32 J,int32 K){
                const double T=J/6., A=-2.*PI*K/N;
                return At(A,FMath::Lerp(R[Band],R[Band+1],T),
                    FMath::Lerp(XOff[Band],XOff[Band+1],T));
            },Band==0?ScreenRecess:Band==1?RimRoll:Shroud,true);
        }
        // True dark LCD well. The dynamic gauge strokes are ahead of the
        // inset face, not buried behind the broad cowl or a second opaque unit.
        M.Patch(8,N,[&](int32 J,int32 K){
            const double A=-2.*PI*K/N;
            const auto Edge=At(A,1.,.44);
            return FMath::Lerp(Edge,Centre+X*.44,J/7.);
        },ScreenRecess,true);
        M.Patch(7,N,[&](int32 J,int32 K){
            const double A=2.*PI*K/N;
            const auto Edge=At(A,1.393,4.55);
            return FMath::Lerp(Edge,Centre+X*5.3,J/6.);
        },Shroud,true);
    }
}
