#pragma once

#include "SpectatorBodyMesh.h"
#include "AthleteKinematics.h"
#include "Math/RotationMatrix.h"

// Driver-only assemblies. Glove coordinates are relative to the centre of
// the rim tube, not the vehicle. Every rigid piece is authored once per bind.
namespace RaceDriver
{
    using SpectatorBody::FMesh;
    const FColor Shell(56,61,70,237), Fold(35,39,48,242), Gusset(27,29,33,218);
    const FColor Piping(171,176,183,201), Pad(78,83,89,212), Foam(47,53,60,236);

    inline FMesh ShellHelmet(FColor Paint,FColor Trim,bool Street)
    {
        FMesh M;
        const FColor Film(16,23,34,95),White(230,235,238,94),Graphite(83,87,95,126);
        const FColor Alloy(184,187,189,119),Glass(20,46,71,40);
        if(Street) Paint.A=97;
        // The shell, eye opening and chin bar share one continuous section.
        // Coordinates are helmet-local. The forward limit stays behind the
        // eye-camera plane, including the original simulated head yaw.
        struct FShell { double H,Fore,Aft,Width; };
        const FShell Rings[]={{-13.,8.,-7.,6.},{-12.,14.,-9.,9.},{-10.5,16.,-10.,10.},
            {-8.,16.7,-11.3,11.1},{-5.,16.6,-13.,12.},{-3.,15.4,-14.,12.4},
            {0.,14.9,-14.5,12.55},{3.5,14.4,-14.5,12.3},{6.,13.6,-13.8,11.9},
            {8.5,12.4,-12.6,11.05},{10.6,10.79,-11.,9.81},{12.4,8.5,-8.7,7.8},
            {13.9,5.33,-5.53,5.32},{14.58,2.06,-2.28,2.3}};
        const auto Surface=[&](double H,double A,double Build) {
            int32 J=1;
            while(J+1<int32(UE_ARRAY_COUNT(Rings)) && H>Rings[J].H) ++J;
            const FShell& L=Rings[J-1]; const FShell& R=Rings[J];
            const double U=(H-L.H)/(R.H-L.H);
            const double F=FMath::Lerp(L.Fore,R.Fore,U), B=FMath::Lerp(L.Aft,R.Aft,U);
            return FVector((B+F)*.5+((F-B)*.5+Build)*FMesh::Round(FMath::Cos(A),.92),
                (FMath::Lerp(L.Width,R.Width,U)+Build)*FMesh::Round(FMath::Sin(A),.92),H);
        };
        M.Skin(UE_ARRAY_COUNT(Rings),40,[&](int J,double A){return Surface(Rings[J].H,A,0.);},Paint);
        const auto Band=[&](double H,double Width,double Slope,FColor Hue) {
            M.Patch(3,48,[&](int J,int K) {
                const double A=2.*PI*K/48.;
                return Surface(H+.5*J*Width+Slope*FMath::Cos(A),A,.14);
            },Hue,true);
        };
        Band(-8.3,1.5,-1.41,Trim);
        Band(-9.05,.5,-1.41,White);
        Band(6.,2.,-1.76,Trim);
        Band(9.14,.88,-1.6,White);
        Band(-6.18,.66,-.63,White);
        const auto Shield=[&](double Half,double Low,double Height,double Build,FColor Face) {
            M.Patch(7,37,[&](int J,int K) {
                const double U=(K-18)/18.;
                return Surface(Low+1.79*U*U+(Height-2.75*U*U)*J/6.,Half*U,Build);
            },Face);
        };
        Shield(1.47,-4.23,9.9,.30,Film);
        const int32 Start=M.P.Num();
        Shield(1.36,-3.37,8.3,.51,Glass);
        // Iridescent film: a bright sky edge over the narrower smoked band.
        for(int J=0;J<7;++J) for(int K=0;K<37;++K)
        {
            const double T=(K-18)/18.;
            const float Edge=FMath::Exp(-42.*FMath::Square(T-.42))+.46*FMath::Exp(-91.*FMath::Square(T+.54));
            M.C[Start+37*J+K]=FLinearColor(.011f+.065f*Edge,.039f+.093f*J/6.f+.215f*Edge,
                .128f+.222f*J/6.f+.318f*Edge,.26f);
        }
        Shield(1.28,4.13,2.95,.64,White);
        for (double S:{-1.,1.})
        {
            M.Ring({2.,S*12.62,1.6},1.22,.38,Graphite,16);
            M.Ring({2.,S*13.,1.6},.58,.15,Alloy,12);
            for(int J=0;J<3;++J)
                M.Patch(2,5,[&](int L,int K){
                    return Surface(-5.1-.86*J+.38*L,S*(.10+.085*K),.23);
                },Film);
            M.Rod({7.5,4.35*S,12.25},{3.11,4.35*S,13.79},.64,Film,9,.64);
        }
        // Rubber aperture and undercut chin intake. Project the base
        // section onto the shell so the rim also follows head rotation.
        Band(-11.60,.68,-.55,Film);
        Band(-10.86,.19,-.55,Graphite);
        for(int K=0;K<3;++K)
            M.Patch(2,17,[&](int J,int I) {
                const double A=(I-8)*.035;
                return Surface(-6.14-K*.77+J*.36+.62*A*A,A,.18);
            },Film);
        if(Street)
        {
            // Use the smaller road headform. Keep it inside the existing
            // mount envelope, including the visor retention screws.
            const FVector Scale(.90,.868,.914);
            for(int32 K=0;K<M.P.Num();++K)
            {
                M.P[K]*=Scale;
                M.N[K]=(M.N[K]/Scale).GetSafeNormal();
            }
        }
        return M;
    }


    // The shared race suit sits IN the driver's bucket. The harness path
    // follows the actual chest cross sections; a straight diagonal between
    // endpoints would disappear through the torso. Belt hand follows road
    // steering side, not the painted flank seen from camera.
    inline void RoadSuit(FMesh& M,FVector Head,bool Rhd,bool Hero)
    {
        const FVector Up=FVector::UpVector;
        const double Side=Rhd?1.:-1.;
        const double Rise=Hero ? Head.Z-25.3 : 79.;
        const double Station=Hero ? Head.X+1.4 : -36.;
        const double SeatHeight=Hero ? 44. : 45.;
        struct FLevel{double Z,Fore,Back,Width,Offset;};
        const FLevel Chest[]={{SeatHeight-6.,8.,9.,12.,3.5},{SeatHeight-.3,10.8,10.5,16.1,2.3},
            {SeatHeight+4.2,11.54,10.2,15.3,1.1},{SeatHeight+7.1,10.1,10.3,14.7,.46},
            {SeatHeight+9.1,11.2,10.2,15.,.22},{SeatHeight+13.4,10.7,10.1,15.6,.08},
            {Rise-15.,11.4,10.26,16.1,-.1},{Rise-10.,11.52,10.1,17.43,-.55},
            {Rise-5.5,10.3,9.84,17.86,-.61},{Rise-1.4,9.45,9.14,17.3,-.81},
            {Rise+2.1,8.45,8.61,16.49,-1.81},{Rise+4.71,7.26,7.41,14.26,-2.16},
            {Rise+6.8,6.78,6.19,9.08,-2.88}};
        constexpr int32 Count=UE_ARRAY_COUNT(Chest);
        const auto Body=[&](int J,double A,double Extra)
        {
            const auto& C=Chest[J];
            const double U=FMath::Cos(A),V=FMath::Sin(A);
            const double Front=Station+C.Offset+FMesh::Round(U,.81)*((U>=0.?C.Fore:C.Back)+Extra);
            const double Across=Head.Y+FMesh::Round(V,.81)*(C.Width+Extra);
            return FVector(Front,Across,C.Z+.38*U*V);
        };
        M.Skin(Count,32,[&](int J,double A){return Body(J,A,0.);},Shell);
        M.Skin(3,32,[&](int J,double A){return Body(J+1,A,.21);},Gusset,false);
        M.Skin(4,32,[&](int J,double A){return Body(J+8,A,.15);},Foam,false);
        const FVector Collar(Station-2.77,Head.Y,Rise+5.1);
        const FVector Neck=Head-Up*6.95;
        M.Rod(Collar,Neck,6.73,Gusset,22,.97);
        M.Oval(Collar,{8.43,8.55,4.73},Fold,24);
        M.Oval(Collar+Up*1.22,{8.52,8.26,3.17},Pad,25);
        for(double S:{-1.,1.})
        {
            M.Oval(FVector(Station-1.92,Head.Y+S*12.62,Rise-.84),{7.48,6.55,6.78},Shell,28);
            M.Patch(5,12,[&](int J,int I)
            {
                const double A=S*(.71+.11*I);
                return Body(J+5,A,.16);
            },Fold);
        }
        // Continuous woven black belt with a bright stitched edge.
        const auto Webbing=[&](int J,double T)
        {
            const double Progress=(Chest[J].Z-Chest[1].Z)/(Chest[Count-1].Z-Chest[1].Z);
            const double Angle=Side*FMath::Lerp(-.93,.98,Progress)+T*.156;
            return Body(J,Angle,.64);
        };
        M.Patch(Count-1,8,[&](int J,int I){return Webbing(J+1,I/3.5-1.);},Gusset);
        for(int I=1;I<Count-1;++I)
        {
            M.Rod(Webbing(I,.85),Webbing(I+1,.85),.083,Pad,7);
            M.Rod(Webbing(I,-.85),Webbing(I+1,-.85),.083,Pad,7);
        }
        const FVector End=Webbing(1,0.);
        M.Oval(End,{1.44,2.58,2.49},Gusset,14);
        M.Oval(End+FVector(1.,0.,.66),{.68,1.71,.97},{167,37,35,152},12);
    }

    inline FMesh Sleeve(bool Upper,FColor Accent)
    {
        FMesh M;
        // Nominal length 25 cm with bias-cut cloth, raised welt and cuff.
        // Cross-sections meet inside the crook. An overhanging end cap would
        // kink at the inside of the elbow when the driver winds on lock.
        struct FRow {double At,W,H,V;};
        static constexpr FRow Bicep[]={
            {-5.3,1.2,1.5,0.},{-4.6,3.3,3.6,0.},{-2.7,5.4,5.6,0.},
            {0.,6.0,6.5,.25},{3.,6.23,6.49,.51},{6.6,6.1,6.25,.7},
            {8.9,5.88,5.96,.8},{11.2,5.79,6.12,.77},{14.1,5.56,5.74,.64},
            {17.8,5.12,5.35,.50},{18.6,5.39,5.51,.42},{19.5,4.94,5.07,.28},
            {21.8,5.14,5.28,.19},{23.2,4.87,5.03,.10},{25.5,4.78,4.82,0.},
            {27.3,4.27,4.31,-.07},{28.7,3.09,2.97,-.12},{29.4,1.27,1.17,-.09}};
        static constexpr FRow Radius[]={
            {-4.0,1.,1.,0.},{-3.,3.25,3.33,0.},{-1.,4.36,4.33,0.},{1.1,4.73,4.70,0.},
            {3.3,4.55,4.58,.02},{4.5,4.98,4.93,.14},{6.4,4.80,4.68,.25},
            {7.6,4.92,4.64,.30},{9.6,4.51,4.43,.40},{12.3,4.38,4.02,.36},
            {14.4,4.15,3.95,.24},{15.3,4.17,3.98,.15},{16.7,3.88,3.74,.11},
            {18.5,3.69,3.63,.05},{23.3,3.24,3.35,0.},{25.6,2.88,3.08,0.}};
        const auto* Rows=Upper?Bicep:Radius;
        const auto Surface=[&](int J,double A)
        {
            const auto& R=Rows[J];
            const double U=FMath::Cos(A),V=FMath::Sin(A);
            const double Pleat=FMath::Sin(A*3.+.135*R.At)*.16;
            return FVector(R.At+U*V*.86,R.W*U+U*Pleat,R.H*V+R.V+V*Pleat);
        };
        M.Skin(Upper?UE_ARRAY_COUNT(Bicep):UE_ARRAY_COUNT(Radius),20,Surface,Shell);
        // One continuous cloth strip; the upper and lower edges share the
        // exact sleeve sections so that folds do not float off the garment.
        const auto Stripe=[&](int Start,int End,FColor Colour,double Offset=1.014)
        {
            M.Skin(End-Start+1,20,[&](int J,double A){
                const FVector P=Surface(Start+J,A);
                return FVector(P.X,P.Y*Offset,P.Z*Offset);
            },Colour,false);
        };
        if(Upper)
        {
            Stripe(4,6,Accent);
            Stripe(10,11,Fold);
        }
        else
        {
            Stripe(4,5,Fold);
            M.Loft({{16.41,4.22,-3.99,4.28},{16.77,4.33,-4.16,4.31},{18.42,4.14,-3.94,4.10},
                    {21.81,3.62,-3.55,3.67},{24.1,3.44,-3.34,3.42},{26.12,3.08,-3.09,3.12}},Gusset,.94,20);
            M.Loft({{17.2,4.34,-4.18,4.34},{17.51,4.29,-4.14,4.29}},Piping,.94,20);
            M.Loft({{20.35,3.97,-3.84,3.99},{21.96,3.72,-3.65,3.81}},Accent,.94,20);
            M.Loft({{22.0,3.72,-3.63,3.76},{22.64,3.65,-3.59,3.69}},Pad,.94,20);
        }
        return M;
    }

    inline void Fingers(FMesh& M,int K,double S,FColor Base,bool Paddle)
    {
        const double H=2.81-K*1.85;
        // Curl tight around the wheel. An extended index finger continues
        // laterally onto the shift blade, while the lower fingers retain grip.
        const double End=Paddle ? 1.58 : 2.94-.15*FMath::Abs(K-1);
        const auto At=[&](double T,double A)
        {
            const double Arc=FMath::Lerp(-1.23,End,T);
            const double Taper=1.-.15*T-.38*RaceCrewMotion::Ease(.91,1.,T);
            const double U=Taper*.975*FMath::Cos(A);
            const double R=2.58+.10*FMath::Cos(3.*Arc)+U;
            return FVector(R*FMath::Sin(Arc),S*(.09+R*FMath::Cos(Arc)),
                H+.975*Taper*FMath::Sin(A)-.22+.19*FMath::Sin(Arc));
        };
        M.Skin(19,10,[&](int J,double A){return At(J/18.,A);},Base);
        if(Paddle)
        {
            M.Rod({2.67,0.,H},{3.55,-3.18*S,H-.18},.87,Foam,12,.92);
            M.Oval({3.55,-3.18*S,H-.18},{.82,.91,.78},Gusset,12);
        }
        // The finger welt sits on the outside, away from the rubber rim.
        M.Skin(3,10,[&](int J,double A){
            const FVector P=At((J+7.)/18.,A);
            return P+FVector(.048*FMath::Cos(A),0.,.061*FMath::Sin(A));
        },K==0?Pad:Fold,false);
    }

    inline FMesh Glove(double S,FColor Accent,bool Paddle)
    {
        FMesh M;
        M.Loft({{-7.2,2.74,-2.94,2.82,-.19*S},{-6.25,3.28,-3.30,3.19,-.14*S},
                {-5.27,3.31,-3.68,3.57,.01*S},{-3.48,3.35,-4.01,4.04,.30*S},
                {-2.15,2.91,-4.04,4.10,.70*S},{-1.29,1.75,-3.91,3.87,1.56*S},
                {-.22,1.16,-3.42,3.26,2.05*S}},Shell,.80,22);
        M.Loft({{-7.4,2.93,-3.09,3.05,-.20*S},{-6.94,3.11,-3.21,3.19,-.14*S},
                {-6.3,3.38,-3.44,3.34,-.14*S}},Gusset,.82,20);
        // Dorsal knuckle shield, sewn-in chevrons and thumb saddle follow
        // the outside contour rather than placing a ball at the grip.
        M.Loft({{-6.2,.99,-2.20,2.19,2.02*S},{-4.76,1.34,-3.18,3.05,2.32*S},
            {-3.2,1.09,-3.69,3.49,2.77*S},{-1.98,.52,-3.22,3.08,3.14*S}},Pad,.82,16);
        for(int I=0;I<3;++I)
        {
            const double H=1.61-I*1.54;
            M.Rod({-5.21,3.19*S,H+.20},{-3.71,3.81*S,H-.31},.155,Accent,9,.72);
        }
        M.Rod({-4.02,-1.64*S,.18},{-3.09,-2.41*S,2.83},1.31,Shell,15,.88);
        M.Oval({-3.02,-2.36*S,2.69},{1.18,1.23,1.51},Shell,16);
        M.Rod({-3.12,-2.32*S,2.77},{-2.31,-3.14*S,4.04},1.14,Foam,14,.94);
        M.Oval({-2.32,-3.15*S,4.07},{1.07,1.04,1.13},Foam,16);
        M.Rod({-4.09,-2.40*S,2.65},{-3.33,-3.25*S,4.07},.126,Piping,10);
        for(int K=Paddle?1:0;K<4;++K) Fingers(M,K,S,K==3 ? Fold : Shell,false);
        return M;
    }

    inline FMesh IndexFinger(double S)
    {
        FMesh M;
        Fingers(M,0,S,Shell,true);
        return M;
    }

    inline FMesh PaddleBlade(double S)
    {
        FMesh M;
        // Pivot is at the control hub, seven centimetres inside the grip.
        M.Loft({{-.28,1.84,-1.6,1.55,2.83*S},{-.09,2.34,-1.97,2.06,3.04*S},
            {.28,2.28,-1.81,2.01,3.04*S}},Fold,.45,14);
        M.Rod({0.,0.,0.},{0.,2.69*S,0.},.79,Pad,12,.75);
        return M;
    }

    struct FArm
    {
        TWeakObjectPtr<UProceduralMeshComponent> Upper,Lower,Palm,Finger,Blade;

        void Bind(AActor* Owner,UMaterialInterface* Mat,double S,FColor Accent,bool Paddle)
        {
            Accent.A=219;
            Upper=Sleeve(true,Accent).Install(Owner,Mat);
            Lower=Sleeve(false,Accent).Install(Owner,Mat);
            Palm=Glove(S,Accent,Paddle).Install(Owner,Mat);
            if(Paddle)
            {
                Finger=IndexFinger(S).Install(Owner,Mat);
                Blade=PaddleBlade(S).Install(Owner,Mat);
            }
        }
        void Pose(const FTransform& Wheel,const FVector& Contact,const FVector& Shoulder,
                  const FVector& Pole,double S,double UpperCm,double LowerCm,
                  double Pull,double Curl,double Reach=0.,FVector Knob=FVector::ZeroVector)
        {
            FVector Centre=Wheel.TransformPosition(Contact);
            FQuat Q=Wheel.GetRotation();
            if(Reach>0.)
            {
                // Arc around the spoke, not through it. Right-hand drive swaps
                // the reaching side without mirroring the whole human.
                const double Lift=4.*Reach*(1.-Reach);
                Centre=FMath::Lerp(Centre,Knob+FVector(-1.,-.35*S,1.),Reach)+FVector(-6.5,S*4.,4.1)*Lift;
                Q=FQuat::Slerp(Q,FQuat(FRotator(6.,S*11.,S*36.)),Reach);
            }
            const FVector Wrist=Centre+Q.RotateVector(FVector(-5.83,-.14*S,-.20));
            const auto Arm=RaceAnatomy::Arm(Shoulder,Wrist,Pole,UpperCm,LowerCm);
            const auto Segment=[](UProceduralMeshComponent* Part,FVector A,FVector B,double Cm)
            {
                if(!Part) return;
                const FQuat Frame=FRotationMatrix::MakeFromXY(B-A,FVector::RightVector).ToQuat();
                Part->SetRelativeTransform(FTransform(Frame,A,FVector(Cm/25.,1.,1.)));
            };
            Segment(Upper.Get(),Arm.Root,Arm.Joint,UpperCm);
            Segment(Lower.Get(),Arm.Joint,Arm.Tip,LowerCm);
            if(auto* Part=Palm.Get()) Part->SetRelativeLocationAndRotation(Centre,Q);
            if(auto* Part=Finger.Get())
            {
                const FVector Pivot(-1.6,2.08*S,2.81);
                const FQuat CurlQ(FVector::UpVector,-S*FMath::DegreesToRadians(8.1*Curl));
                Part->SetRelativeLocationAndRotation(Centre+Q.RotateVector(Pivot-CurlQ.RotateVector(Pivot)),Q*CurlQ);
            }
            if(auto* Part=Blade.Get())
            {
                const FQuat Tilt(FVector::UpVector,S*FMath::DegreesToRadians(10.6*Pull));
                Part->SetRelativeLocationAndRotation(Centre+Q.RotateVector({2.5,-7.*S,2.74}),Q*Tilt);
            }
        }
    };
}
