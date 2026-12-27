#pragma once
#include "SimAppOptions.h"
// MY24 Premium measured exterior. No images or licensed CAD are shipped.
// Photo and estimated 3D constraints: docs/road-metrology/. Offsets from a
// regularized fit to multi-view landmarks, with the old side and floor
// junctions held. The aperture boundaries use the fitted nose's parameters.
namespace R35Measured
{
struct FConstraint { double U,V; FVector Delta; };
inline const FConstraint Land[]={
    {0.900,1.695,{-0.55195,-0.27693,-1.79040}},  // lamp_apex
    {0.800,1.535,{-0.23881,-0.29887,-0.15843}},  // lamp_top_joint
    {0.980,0.805,{-0.59554,-0.84870,-0.49691}},  // lamp_outer_lower
    {0.760,0.815,{-2.21237,-1.42309,-1.10346}},  // lamp_inner_lower
    {0.630,1.105,{0.21217,0.81665,-1.63276}},  // lamp_inner_kink
    {0.650,1.135,{0.36011,0.92172,-1.58147}},  // lamp_hood_seam
    {0.920,1.435,{-1.13036,-0.94274,-2.21997}},  // lamp_drl_bend
    {0.460,1.820,{0.76247,0.18816,1.90591}},  // vent_back
    {0.380,1.595,{1.09666,0.37090,3.69817}},  // vent_tip
    {0.000,1.135,{0.22713,-0.09122,1.11372}},  // hood_front
    {0.500,1.175,{1.00035,0.27570,1.37839}},  // hood_knee
    {0.000,1.055,{-0.00226,-0.08523,0.26460}},  // upper_center
    {0.500,1.070,{0.21928,0.15203,-0.13122}},  // upper_corner
    {0.630,0.780,{-3.06829,-1.75193,-0.76469}},  // upper_low
    {0.670,0.410,{-3.20443,-1.43839,0.67381}},  // lower_top
    {0.680,0.315,{-2.76832,-0.91718,0.21729}},  // lower_outer
    {0.600,0.130,{-1.21891,0.23928,-0.26112}},  // lower_low
    {1.000,0.445,{0.62635,-0.99218,0.42675}},  // running_outer
    {0.850,0.420,{-0.80139,-1.47775,0.65184}},  // running_inner
    {1.000,0.170,{0.29280,-0.38970,-0.03000}},  // lip_side
    {0.580,0.050,{-0.27096,0.50095,-0.19502}},  // lip_corner
    {0.000,0.055,{1.25832,0.02327,-1.55031}},  // lip_center
};
inline FVector Correction(double U,double V)
{
    const double A=FMath::Abs(U);
    const double Fade=Ease((1.-A)/.09)*Ease(V/.08)*Ease((1.95-V)/.18);
    if(Fade<.00000001) return FVector(0.,0.,0.);
    FVector D(0.,0.,0.);
    for(const auto& K:Land)
        D+=K.Delta*FMath::Exp(-Sq(A-K.U)/.0961-Sq(V-K.V)/.1156);
    // The landmark fit dented the nose (GT-R front corner, 2026-12-20 evidence: scale 1 crumpled, 0 smooth). Default off; -SimAppR35CorrScale=<f> restores it.
    static const double QaScale=[]{ double V=0.; FSimAppOptions::Get().R35CorrScale.Read(V); return V; }();
    return FVector(D.X,FMath::Sign(U)*D.Y*Ease(A/.2),D.Z)*Fade*QaScale;
}
// Secondary GT-R depth fit from calibrated side and yawed measurements.
// Shift along a fixed frontal-camera ray, keeping the evidence in that
// image independent of the fitted longitudinal offsets. A bounded 58%
// solve preserves all measured finite triangles (the full fit does not).
// These are absolute cm stations, mirrored at the centreline.
struct FDepthControl { double Long,Half,Rise,Weight; };
inline constexpr FDepthControl LensDepth[]={
    {154.96,82.5,82.5,-4.8865},{166.,73.,81.,5.7822},
    {181.,83.,75.,-6.9416},{195.,64.,72.,3.5176},
    {199.,81.,61.,-1.5870},{213.,58.,63.,-1.9455},
};
inline void CorrectHeadlampDepth(FMesh& Mesh)
{
    for(int32 I=0;I<Mesh.P.Num();++I)
    {
        FVector& Point=Mesh.P[I];
        const double Lat=FMath::Abs(Point.Y),SideSign=FMath::Sign(Point.Y);
        if(Point.X<=124.||Point.X>=233.||Lat<=45.) continue;
        // Keep a tangent join to the unmodified upper arch and wheel liner;
        // the fitted glass, gasket, housing, and paint share this field.
        const double WheelX=Point.X-139.,WheelZ=Point.Z-35.60;
        const double Radius=FMath::Sqrt(Sq(WheelX)+Sq(WheelZ));
        if(Radius<=38.) continue;

        const double A=Sat((Point.X-124.)/24.),B=Sat((233.-Point.X)/13.);
        const double C=Sat((Lat-45.)/10.),D=Sat((Radius-38.)/7.);
        const double W0=Ease(A),W1=Ease(B),W2=Ease(C),W3=Ease(D);
        const double W=W0*W1*W2*W3;
        const double Wx=(6.*A*(1.-A)/24.*W1-W0*6.*B*(1.-B)/13.)*W2*W3;
        const double Wy=W0*W1*6.*C*(1.-C)*SideSign/10.*W3;
        const double Wr=W0*W1*W2*6.*D*(1.-D)/(7.*Radius);
        const FVector WeightGradient(Wx+WheelX*Wr,Wy,WheelZ*Wr);

        double Sum=0.;
        FVector Gradient(0.,0.,0.);
        for(const auto& K:LensDepth)
        {
            const FVector Off(Point.X-K.Long,Lat-K.Half,Point.Z-K.Rise);
            const double Response=K.Weight*FMath::Exp(-.5*(Sq(Off.X/13.)+Sq(Off.Y/8.5)+Sq(Off.Z/7.5)));
            Sum+=Response;
            Gradient-=Response*FVector(Off.X/169.,SideSign*Off.Y/72.25,Off.Z/56.25);
        }
        const double Shift=.58*Sum*W,Range=1172.-Point.X;
        const FVector Ray(1.,-Point.Y/Range,(200.-Point.Z)/Range);
        const FVector Grad=.58*(Gradient*W+WeightGradient*Sum);
        // Cofactor of the same deformation Jacobian, not a normal
        // recalculation across a transparent or material seam.
        const FVector Longitudinal=X+Ray*Grad.X+(Ray-X)*(Shift/Range);
        const FVector Crosswise=Y*(1.-Shift/Range)+Ray*Grad.Y;
        const FVector Vertical=Z*(1.-Shift/Range)+Ray*Grad.Z;
        FVector& N=Mesh.N[I];
        N=(FVector::CrossProduct(Crosswise,Vertical)*N.X+
            FVector::CrossProduct(Vertical,Longitudinal)*N.Y+
            FVector::CrossProduct(Longitudinal,Crosswise)*N.Z).GetSafeNormal();
        Point+=Shift*Ray;
    }
}

struct FEdge { double Low,High; };
template<unsigned N>
inline FVector2D Span(const FEdge (&Edges)[N],double T)
{
    const double U=Sat(T)*(N-1.);
    const int I=FMath::Min(int(U),int(N)-2);
    return {FMath::Lerp(Edges[I].Low,Edges[I+1].Low,U-I),
            FMath::Lerp(Edges[I].High,Edges[I+1].High,U-I)};
}
inline constexpr int LowerFrom=0,LowerTo=67;
inline constexpr FEdge Lower[]={
    {0.225,0.510},{0.225,0.510},{0.225,0.510},{0.225,0.510},{0.225,0.510},{0.225,0.510},{0.225,0.510},{0.225,0.510},
    {0.225,0.510},{0.225,0.510},{0.225,0.510},{0.225,0.510},{0.225,0.510},{0.225,0.510},{0.220,0.510},{0.220,0.510},
    {0.220,0.510},{0.220,0.510},{0.220,0.510},{0.220,0.510},{0.220,0.510},{0.215,0.510},{0.215,0.510},{0.215,0.510},
    {0.215,0.510},{0.215,0.510},{0.210,0.510},{0.210,0.510},{0.210,0.510},{0.210,0.510},{0.205,0.505},{0.205,0.505},
    {0.205,0.505},{0.205,0.505},{0.200,0.505},{0.200,0.505},{0.200,0.505},{0.200,0.505},{0.200,0.505},{0.195,0.505},
    {0.195,0.505},{0.195,0.500},{0.190,0.500},{0.175,0.500},{0.150,0.495},{0.145,0.495},{0.145,0.495},{0.145,0.490},
    {0.140,0.490},{0.140,0.485},{0.140,0.485},{0.140,0.485},{0.135,0.480},{0.135,0.480},{0.135,0.475},{0.135,0.475},
    {0.135,0.470},{0.135,0.470},{0.135,0.465},{0.135,0.460},{0.135,0.460},{0.155,0.455},{0.170,0.455},{0.190,0.450},
    {0.205,0.445},{0.225,0.445},{0.245,0.440},{0.280,0.435},
};
inline constexpr int UpperFrom=0,UpperTo=60;
inline constexpr FEdge Upper[]={
    {0.815,0.980},{0.815,0.980},{0.815,0.980},{0.815,0.980},{0.815,0.980},{0.820,0.980},{0.820,0.980},{0.820,0.985},
    {0.820,0.985},{0.820,0.985},{0.820,0.985},{0.820,0.985},{0.820,0.985},{0.820,0.985},{0.820,0.990},{0.820,0.990},
    {0.820,0.990},{0.820,0.990},{0.820,0.990},{0.825,0.995},{0.825,0.995},{0.825,0.995},{0.825,0.995},{0.825,1.000},
    {0.825,1.000},{0.825,1.000},{0.825,1.005},{0.830,1.005},{0.830,1.005},{0.830,1.010},{0.830,1.010},{0.835,1.015},
    {0.835,1.015},{0.835,1.020},{0.835,1.020},{0.840,1.025},{0.840,1.030},{0.840,1.030},{0.845,1.035},{0.845,1.035},
    {0.845,1.040},{0.845,1.040},{0.845,1.040},{0.845,1.045},{0.845,1.045},{0.845,1.040},{0.840,1.040},{0.840,1.040},
    {0.845,1.035},{0.845,1.035},{0.845,1.030},{0.840,1.025},{0.840,1.010},{0.835,1.000},{0.835,0.985},{0.830,0.965},
    {0.825,0.940},{0.820,0.920},{0.815,0.895},{0.810,0.870},{0.810,0.840},
};
// MY2017+ R35: the upper and lower cores are one large trapezoidal opening
// (owner photo of a white 2017+ car: plate and V-motion bar sit inside the
// dark opening, no painted band across the nose). The measured lower table
// was taken from the pre-2017 bumper; raise its top to a thin dark bar under
// the upper core over the upper core's width, and keep the measured slanted
// outer ends.
inline constexpr double MergedBar=.06;
inline FVector2D LowerMerged(double T)
{
    const double U=Sat(T)*LowerTo*.01;
    const FVector2D L=Span(Lower,T);
    const double Top=Span(Upper,FMath::Min(U/(UpperTo*.01),1.)).X-MergedBar;
    return {L.X,FMath::Lerp(L.Y,Top,Ease((UpperTo*.01-U)/.06))};
}
inline constexpr int RunningFrom=85,RunningTo=99;
inline constexpr FEdge Running[]={
    {0.420,0.430},{0.405,0.455},{0.390,0.460},{0.385,0.465},{0.385,0.460},{0.385,0.460},{0.380,0.460},{0.385,0.460},
    {0.385,0.460},{0.390,0.465},{0.395,0.475},{0.400,0.480},{0.405,0.485},{0.410,0.480},{0.425,0.470},
};
inline constexpr int LampFrom=66,LampTo=98;
inline constexpr FEdge Lamp[]={
    {1.095,1.120},{1.020,1.175},{0.980,1.205},{0.955,1.235},{0.925,1.260},{0.910,1.290},{0.890,1.320},{0.870,1.360},
    {0.855,1.400},{0.835,1.430},{0.820,1.465},{0.820,1.495},{0.815,1.525},{0.815,1.555},{0.815,1.575},{0.810,1.590},
    {0.810,1.600},{0.810,1.605},{0.810,1.615},{0.810,1.625},{0.810,1.630},{0.810,1.640},{0.805,1.645},{0.805,1.655},
    {0.805,1.660},{0.805,1.635},{0.805,1.495},{0.800,1.315},{0.800,1.145},{0.800,1.100},{0.795,1.070},{0.795,1.040},
    {0.845,0.995},
};
inline constexpr int HoodVentFrom=34,HoodVentTo=46;
inline constexpr FEdge HoodVent[]={
    {1.725,1.890},{1.660,1.920},{1.625,1.925},{1.620,1.925},{1.620,1.930},{1.620,1.930},{1.625,1.930},{1.625,1.925},
    {1.645,1.920},{1.670,1.915},{1.710,1.910},{1.755,1.905},{1.805,1.870},
};
inline const FVector2D Projector[]={{0.890,1.050},{0.820,1.035},{0.760,0.975}};
inline const FVector2D Guide[]={{0.890,1.625},{0.900,1.500},{0.900,1.390},{0.890,1.345},{0.780,1.245},{0.730,1.235},{0.700,1.220},{0.670,1.140},{0.680,1.050}};
inline const FVector2D Shut[]={{0.660,1.120},{0.600,1.190},{0.530,1.230},{0.480,1.240},{0.440,1.235},{0.200,1.205},{0.000,1.200}};
inline const FVector2D HoodSideTip={0.810,1.590};
}
