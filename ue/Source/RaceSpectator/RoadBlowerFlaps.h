#pragma once
// The moving parts of the Charger's bug catcher: three butterflies on one shaft, the arms on its ends,
// the push rods and the throttle levers of the carburettors. Fixed parts: tools/road_sculpt/blower.py.
// Positions are those of blower.py for a bonnet height of 91.5 cm beside the blower.
namespace BlowerFlaps
{
    const FVector Shaft(159.6,0.,117.), Lever(155.,0.,103.7);
    constexpr double Arm=3., Closed=7., Open=82.;
    const FColor Plate(118,121,126,96); // lifted out by LiftMetal and drawn as red anodised metal

    // Both arms are equally long and stay parallel, so the push rods only shift sideways.
    inline double ArmAngle(double Degrees) { return FMath::DegreesToRadians(.5*(Closed+Open)-Degrees); }

    inline void Crank(FMesh& M,double Y0,FColor Tone)
    {
        // Built for zero degrees: the angle of the arm above the x axis is then ArmAngle(0).
        const double A=ArmAngle(0.);
        const FVector Run(FMath::Cos(A),0.,FMath::Sin(A)),Up(-FMath::Sin(A),0.,FMath::Cos(A));
        M.Skin(2,32,[&](int32 J,double K){
            const double C=FMath::Cos(K),S=FMath::Sin(K),W=C>0.?.62:.85;
            return Run*((C>0.?Arm:0.)+W*C)+Up*(W*S)+Y*(Y0+(J?.24:-.24));
        },Tone);
        for(double End:{0.,Arm}) M.Rod(Run*End+Y*(Y0-.52),Run*End+Y*(Y0+.52),.36,Steel,6);
    }
    inline FMesh Butterflies()
    {
        FMesh M;
        M.Rod(Y*-23.4,Y*23.4,.42,Steel,18);
        for(double Bore:{-13.9,0.,13.9})
        {
            const FVector C=Y*Bore;
            for(double Face:{1.,-1.})
            {
                const double Radii[]={.02,3.,5.1,5.35,5.84,5.97,5.99},Out[]={.36,.36,.36,.27,.27,.20,0.};
                M.Patch(UE_ARRAY_COUNT(Radii),64,[&](int J,int K){
                    const double T=-Face*2.*PI*K/64.;
                    return C+X*(Face*Out[J])+Y*(Radii[J]*FMath::Cos(T))+Z*(Radii[J]*FMath::Sin(T));
                },Plate,true);
            }
            // Bridge that clamps the plate to the shaft, with its two screws.
            M.Rod(C+Y*-4.3,C+Y*4.3,.62,Steel,18);
            for(double At:{-2.7,2.7}) M.Rod(C+Y*At,C+Y*At+X*.86,.34,Steel,6);
        }
        for(double S:{-1.,1.}) Crank(M,S*23.3,Black);
        return M;
    }
    inline FMesh Levers()
    {
        FMesh M;
        for(double S:{-1.,1.}) { M.Rod(Y*(S*7.2),Y*(S*11.),.32,Steel,14); Crank(M,S*10.9,Steel); }
        return M;
    }
    inline FMesh PushRods()
    {
        FMesh M;
        for(double S:{-1.,1.})
        {
            const FVector A=Shaft+X*Arm+Y*(S*24.),B=Lever+X*Arm+Y*(S*11.7),D=(B-A).GetSafeNormal();
            M.Rod(A,B,.24,Black,12);
            for(const FVector& End:{A,B}) M.Oval(End,{.60,.60,.60},Steel,16);
            M.Rod(A+D*.4,A+D*2.1,.36,Steel,6);M.Rod(B-D*.4,B-D*2.1,.36,Steel,6);
        }
        return M;
    }
    struct FPose { FQuat Turn; FVector Slide; };
    // Pedal 0..1. The driver of a 900 hp car on road tyres uses little pedal, so the plates open early, as the sound does.
    inline FPose Pose(double Pedal)
    {
        const double Degrees=FMath::Lerp(Closed,Open,FMath::Sqrt(FMath::Clamp(Pedal,0.,1.)));
        const double A=ArmAngle(Degrees);
        return {FQuat(FVector::RightVector,FMath::DegreesToRadians(Degrees)),
            FVector(Arm*(FMath::Cos(A)-1.),0.,Arm*FMath::Sin(A))};
    }
    // Mean pedal of the last 0.13 s: the linkage has inertia, and a replay jumped to any time shows the same angle.
    inline double Pedal(const FSimRecording& R,int64 Frame,int64 Next,double Alpha,int32 Car)
    {
        const auto Mean=[&](int64 F){
            double Sum=0.;
            for(int32 Age=0;Age<8;++Age) Sum+=R.Get(FMath::Max<int64>(0,F-Age)).Pedals[Car].throttle;
            return Sum/8.;
        };
        return FMath::Lerp(Mean(Frame),Mean(Next),Alpha);
    }
}
