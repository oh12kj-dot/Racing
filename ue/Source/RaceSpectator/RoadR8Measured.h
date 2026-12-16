#pragma once
// Audi 4S V10 Performance quattro. Manufacturer front/side/plan
// constraints: docs/road-metrology/4s-coachwork.md. Continuous front
// tooling correction from confirmed surface points, not independent
// per-lamp translations. Width and length stay on the original wheelbase.
namespace R8Measured {
// Softer tool stop under the outer lamp. A hard max leaves a wide,
// perfectly flat plateau where the end wants to curl back to the tire,
// then a tangent break. Leave measured surfaces farther than the blend
// distance untouched.
inline double ReturnFloor(double Value,double Minimum,double Feather)
{
    const double Join=FMath::Max(0.,Feather-FMath::Abs(Value-Minimum));
    return FMath::Max(Value,Minimum)+Sq(Join)/(4.*Feather);
}
inline double Retreat(double U,double V)
{
    const double H=2.*V-1., S=Sq(U), Q=Sq(H);
    constexpr double C[]={-4.9823098,-1.1777947,2.4416629,-18.0342690,1.2039925,-2.0467919,-2.7870311,0.0385777,-0.4856668};
    const double B=C[0]+C[1]*H+C[2]*Q+S*(C[3]+C[4]*H+C[5]*Q+S*(C[6]+C[7]*H+C[8]*Q));
    const double Floor=Ease(V/.134);
    return B*FMath::Lerp(Floor,1.,Ease((U-.4)/.48));
}
inline double SideLift(double U,double V)
{
    return 7.68*Ease((U-.69)/.31)*(1.-.68*Ease((V-.24)/.49));
}

// Audi orthographic side/plan dimensions call for a deeper shoulder
// around the Singleframe grille. This offset remains zero at the
// hood join, between the slots and lens, and at the lower lip. Width
// and height do not move: both are constrained by the frontal drawing.
inline double SingleframeProjection(double U,double V)
{
    const double A=FMath::Abs(U);
    if(A>=.637||V>=.872||V<=0.) return 0.;
    return 4.28*Bell((A-.518)/.216)*Ease(A/.072)*Ease((.637-A)/.16)
        *Ease((.872-V)/.254)*Ease(V/.269);
}

// Axle-registered profile from Audi's engineering side elevation. The
// as-built side was 2.2 cm high on the lower rising windshield and up to
// 4.8 cm at its seat, while the roof and fastback were already correct.
// Apply this same physical-X field to the deck and laminated glass.
inline double CowlDrop(double Xcm)
{
    return 4.43*Ease((Xcm-54.)/70.)*Ease((148.-Xcm)/24.);
}

struct FEdge { double Low,High; };
template<unsigned N>
inline FVector2D Span(const FEdge (&Edges)[N],double T)
{
    const double F=Sat(T)*(N-1.);
    const int I=FMath::Min(int(F),int(N)-2);
    return {FMath::Lerp(Edges[I].Low,Edges[I+1].Low,F-I),FMath::Lerp(Edges[I].High,Edges[I+1].High,F-I)};
}
inline constexpr int LampFrom=47,LampTo=92;
inline constexpr FEdge Lamp[]={
    {0.9300,0.9335},{0.9167,0.9367},{0.9033,0.9400},{0.8867,0.9400},{0.8700,0.9400},{0.8533,0.9433},{0.8367,0.9433},
    {0.8200,0.9433},{0.8033,0.9433},{0.7900,0.9433},{0.7733,0.9433},{0.7567,0.9467},{0.7433,0.9467},{0.7367,0.9467},
    {0.7300,0.9467},{0.7300,0.9467},{0.7300,0.9467},{0.7300,0.9467},{0.7300,0.9467},{0.7267,0.9500},{0.7267,0.9500},
    {0.7267,0.9500},{0.7267,0.9500},{0.7267,0.9500},{0.7267,0.9500},{0.7267,0.9500},{0.7267,0.9533},{0.7300,0.9533},
    {0.7300,0.9533},{0.7300,0.9567},{0.7300,0.9567},{0.7300,0.9567},{0.7300,0.9600},{0.7333,0.9600},{0.7333,0.9633},
    {0.7333,0.9667},{0.7333,0.9667},{0.7367,0.9700},{0.7367,0.9733},{0.7367,0.9733},{0.7367,0.9767},{0.7367,0.9800},
    {0.7367,0.9800},{0.7367,0.9767},{0.7333,0.9733},{0.7400,0.9633},
};
inline constexpr int FrameFrom=0,FrameTo=54;
inline constexpr FEdge Frame[]={
    {0.1710,0.8653},{0.1710,0.8653},{0.1710,0.8653},{0.1710,0.8653},{0.1710,0.8653},{0.1710,0.8653},{0.1710,0.8653},
    {0.1710,0.8653},{0.1710,0.8653},{0.1710,0.8653},{0.1710,0.8653},{0.1710,0.8653},{0.1710,0.8653},{0.1710,0.8620},
    {0.1710,0.8620},{0.1710,0.8620},{0.1710,0.8620},{0.1710,0.8620},{0.1710,0.8620},{0.1710,0.8620},{0.1710,0.8620},
    {0.1710,0.8620},{0.1710,0.8620},{0.1710,0.8620},{0.1710,0.8587},{0.1710,0.8587},{0.1710,0.8587},{0.1710,0.8587},
    {0.1710,0.8587},{0.1710,0.8587},{0.1710,0.8587},{0.1710,0.8553},{0.1710,0.8553},{0.1710,0.8553},{0.1710,0.8553},
    {0.1710,0.8520},{0.1710,0.8520},{0.1710,0.8487},{0.1710,0.8453},{0.1710,0.8420},{0.1710,0.8353},{0.1710,0.8253},
    {0.1710,0.8153},{0.1710,0.8087},{0.1743,0.7987},{0.1777,0.7853},{0.2177,0.7753},{0.2610,0.7653},{0.3077,0.7553},
    {0.3543,0.7420},{0.4010,0.7320},{0.4497,0.7187},{0.5027,0.7053},{0.5601,0.6953},{0.6167,0.6820},
};
inline constexpr int CoolerFrom=60,CoolerTo=93;
inline constexpr FEdge Cooler[]={
    {0.2267,0.2667},{0.2267,0.3100},{0.2267,0.3533},{0.2267,0.3933},{0.2267,0.4333},{0.2233,0.4700},{0.2233,0.5100},
    {0.2233,0.5433},{0.2233,0.5667},{0.2233,0.5833},{0.2233,0.5900},{0.2233,0.5967},{0.2233,0.6033},{0.2233,0.6067},
    {0.2233,0.6133},{0.2233,0.6167},{0.2233,0.6233},{0.2233,0.6267},{0.2233,0.6300},{0.2233,0.6367},{0.2233,0.6400},
    {0.2233,0.6433},{0.2233,0.6500},{0.2267,0.6533},{0.2567,0.6567},{0.3267,0.6600},{0.3867,0.6633},{0.4333,0.6667},
    {0.4733,0.6700},{0.5067,0.6700},{0.5367,0.6733},{0.5533,0.6733},{0.5667,0.6733},{0.5767,0.6267},
};
inline constexpr int CurtainFrom=89,CurtainTo=99;
inline constexpr FEdge Curtain[]={
    {0.1833,0.2167},{0.1600,0.3233},{0.1500,0.3800},{0.1400,0.4233},{0.1333,0.4567},{0.1233,0.4700},{0.1167,0.2967},
    {0.1100,0.2367},{0.1033,0.1933},{0.1000,0.1533},{0.0967,0.1133},
};
inline const FVector2D MainCell={0.82000,0.84333};
inline const FVector2D LowerGuide[]={{0.89000,0.78000},{0.85000,0.77667},{0.78000,0.76667},{0.71000,0.76000},{0.64000,0.76333},{0.61000,0.78000},{0.57000,0.84000}};
}
