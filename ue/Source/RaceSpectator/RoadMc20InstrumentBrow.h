#pragma once
namespace EuroRoad
{
    inline constexpr double McLcdSlope=.073;
    inline constexpr double McLcdDepth=.44;
    inline FVector McLcdPoint(FVector C,double Across,double Up,double ForwardOffset=0.)
    {
        return C+FVector(McLcdDepth+McLcdSlope*Up+ForwardOffset,Across,Up);
    }
    // 10.25-inch driver display; outer surround and brow are separate
    // from the glass. Its station is set behind the wheel, but now ahead
    // of the pre-existing dash shelf in the direction the driver sees.
    inline void Mc20InstrumentBrow(FMesh& M,FVector Centre)
    {
        constexpr int32 N=68;
        constexpr FColor Shroud(36,39,43,207), RimRoll(45,49,53,189),
            ScreenRecess(16,20,24,178),LcdGlass(18,25,32,164);
        const auto At=[&](double B,double R,double Depth){
            const double A=FMath::Cos(B), V=FMath::Sin(B);
            const double U=FMesh::Round(A,.46);
            const double H=FMesh::Round(V,V>0.?.53:.34);
            const double W=FMath::Lerp(11.47,14.45,Sat((R-1.)/.39));
            const double Z0=FMath::Lerp(6.15,V>0.?6.57:7.4,Sat((R-1.)/.39))*H
                +(V>0.?.43:.08)*(1.-U*U)*FMath::Abs(H);
            return Centre+FVector(Depth+McLcdSlope*Z0+1.11*Sq(U)*Ease((R-1.)/.40),
                W*U,Z0);
        };
        for(int32 Band=0;Band<3;++Band)
        {
            constexpr double R[]={1.,1.053,1.191,1.393};
            constexpr double XOff[]={McLcdDepth,-.407,-.944,3.85};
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
            const auto Edge=At(A,1.,McLcdDepth);
            return FMath::Lerp(Edge,McLcdPoint(Centre,0.,0.),J/7.);
        },LcdGlass,true);
        M.Patch(7,N,[&](int32 J,int32 K){
            const double A=2.*PI*K/N;
            const auto Edge=At(A,1.393,3.85);
            return FMath::Lerp(Edge,Centre+X*4.75,J/6.);
        },Shroud,true);
    }
}
