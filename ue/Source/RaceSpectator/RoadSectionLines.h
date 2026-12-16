#pragma once

// Original bucks for the closed cars in RoadArt, in centimetres from the
// midpoint between tyre centres (+X towards the nose). Z is the centre sheet
// before bonnet relief, Ridge the wing rise above it, Span the half-width
// before the door die/rocker return. Wheel openings stay in axle coordinates.
// A tall arch no longer forces the *entire* bonnet up or the trunk out.
namespace BodyBuck
{
    // The trailing envelope angles up from the back of each wheel well.
    // Bend the assembled undertray and the surrounding skin together: the
    // old horizontal floor showed under the raised outside of the bumper.
    // From/To are distances aft of the axle midpoint; the two Z limits keep the motion uniform
    // over a tailpipe or fade it out below one, clear of plates and lamps.
    struct FDeparture
    {
        double From,To,Rise,Low,High;
        constexpr bool Valid() const
        {
            // max d(smoothstep)/dt = 1.5. Preserve a positive Jacobian.
            return From<To && Rise>0. && High-Low>1.5*Rise;
        }
        void Form(FMesh& Mesh,int32 End) const
        {
            for(int32 I=0;I<End;++I)
            {
                FVector& P=Mesh.P[I];
                if(-P.X<=From || P.Z>=High) continue;
                const double T=FMath::Clamp((-P.X-From)/(To-From),0.,1.);
                const double U=FMath::Clamp((High-P.Z)/(High-Low),0.,1.);
                const double A=T*T*(3.-2.*T),B=U*U*(3.-2.*U);
                P.Z+=Rise*A*B;
                // Inverse transpose of the same shear, retaining the
                // smooth die normals across the material boundaries.
                const double Dx=-Rise*6.*T*(1.-T)*B/(To-From);
                const double Dz=1.-Rise*A*6.*U*(1.-U)/(High-Low);
                FVector& N=Mesh.N[I];
                N=FVector(N.X*Dz-N.Z*Dx,N.Y*Dz,N.Z).GetSafeNormal();
            }
        }
    };
    inline constexpr FDeparture Departure[]={
        {154.,207.,3.2,16.,24.},     // A90
        {157.,203.,7.21,12.,25.8},   // RZ34
        {166.,234.,3.72,14.,21.7},   // S650
        {166.,209.,6.43,31.5,48.},   // G87
        {152.,186.,1.83,12.,15.8},   // 982
        {164.,196.,2.11,15.,21.5},   // 4S
        {169.,219.,6.74,14.,25.6},   // R35
        {164.,210.,8.43,30.5,47.8},  // FL5
        {156.,204.,4.31,12.8,21.}    // ZN8
    };
    static_assert([]{ for(const auto& D:Departure) if(!D.Valid()) return false; return true; }());

    struct FMark
    {
        double X,Z,Ridge,Span;
        // Require every ordinate, especially Span. A missing half-width
        // would otherwise silently produce a zero-width cross-section.
        constexpr FMark(double Q,double H,double Rise,double Half)
            : X(Q),Z(H),Ridge(Rise),Span(Half) {}
    };
    struct FSection { double Z,Ridge,Span; };

    // Shape-preserving Hermite interpolation. Non-uniform landmark spacing
    // matters here: the last 15 cm of the car can turn more than an entire
    // door. Keep a single tangent at every joint; never overshoot a crest.
    inline double Slope(double A,double B)
    {
        return A*B>0. ? 2.*A*B/(A+B) : 0.;
    }
    inline double Segment(double A,double B,double MA,double MB,double U)
    {
        const double D=B-A;
        return A+U*(MA+U*((3.*D-2.*MA-MB)+U*(-2.*D+MA+MB)));
    }
    // Evaluate tangents in physical x. A cubic in station *index*
    // has a jump in dZ/dx at every unevenly spaced survey section.
    template<typename Row> struct TStation
    {
        const Row* Marks;
        int32 Count,I=0;
        double Length,U;
        TStation(const Row* In,int32 N,double Q):Marks(In),Count(N)
        {
            while(I+2<Count && Q>Marks[I+1].X) ++I;
            Length=Marks[I+1].X-Marks[I].X;
            U=FMath::Clamp((Q-Marks[I].X)/Length,0.,1.);
        }
        double Read(double Row::*Attr) const
        {
            const Row& A=Marks[I];
            const Row& B=Marks[I+1];
            const double D=(B.*Attr-A.*Attr)/Length;
            const double DA=I ? Slope(D,(A.*Attr-Marks[I-1].*Attr)/(A.X-Marks[I-1].X)) : D;
            const double DB=I+2<Count ? Slope(D,(Marks[I+2].*Attr-B.*Attr)/(Marks[I+2].X-B.X)) : D;
            return Segment(A.*Attr,B.*Attr,DA*Length,DB*Length,U);
        }
    };
    struct FRun
    {
        const FMark* Marks;
        int32 Count;
        template<int32 N>
        constexpr FRun(const FMark (&In)[N]):Marks(In),Count(N) { static_assert(N>=2); }

        constexpr bool Valid() const
        {
            for(int32 I=0;I<Count;++I) {
                if(!(Marks[I].Span>0. && Marks[I].Z>0.)) return false;
                if(I>0 && !(Marks[I].X>Marks[I-1].X)) return false;
            }
            return true;
        }
        FSection At(double Q) const
        {
            const TStation<FMark> P(Marks,Count,Q);
            return {P.Read(&FMark::Z),P.Read(&FMark::Ridge),P.Read(&FMark::Span)};
        }
    };

    // A90: pulled-in waist rising into the two rear shoulders. Keep the
    // central ducktail separate from the two outer highlight lines.
    inline constexpr FMark Supra[]={
        {-234.25,89.6,.15,85.3},{-215.,91.1,1.8,88.7},{-189.,93.6,3.2,91.3},
        {-164.,97.,4.5,92.9},{-133.,97.1,6.55,93.25},{-105.,94.1,6.4,92.3},
        {-78.,92.,3.45,89.4},{-37.,90.8,1.26,86.8},{5.,90.7,.88,86.5},
        {51.,92.25,2.28,88.7},{83.,89.75,4.72,91.6},{118.,85.7,6.75,93.25},
        {143.,82.1,5.83,92.8},{167.,77.3,4.17,90.96},{187.,72.5,1.93,88.86},
        {202.98,68.6,.52,87.1}
    };
    // Z: long barrel bonnet and a straight rising belt below a falling roof.
    inline constexpr FMark Zed[]={
        {-227.52,92.9,.5,86.6},{-215.,95.24,.7,88.1},{-192.,96.72,1.58,89.6},
        {-157.,96.5,2.57,91.55},{-127.5,95.64,3.5,92.25},{-98.,94.7,3.26,91.9},
        {-64.,93.4,2.3,90.05},{-19.,92.7,1.18,88.7},{26.,92.76,1.4,88.25},
        {57.,93.86,2.42,89.26},{91.,91.8,3.4,91.15},{127.5,87.64,4.19,92.25},
        {151.,84.6,3.64,91.9},{174.,78.9,3.26,90.7},{199.,71.1,2.18,88.25},
        {213.29,66.6,1.21,86.6}
    };
    // Fastback: straight high wing rail, spring out into the rear quarter,
    // a short kick at the end of the deck and a low horizontal leading edge.
    inline constexpr FMark Fastback[]={
        {-253.61,97.65,.5,90.9},{-233.,100.8,1.4,92.4},{-209.,102.4,2.27,93.3},
        {-183.,103.5,2.69,94.65},{-151.,102.1,3.5,95.79},{-126.,100.,3.6,95.69},
        {-87.,98.1,2.7,93.94},{-53.,97.,1.99,92.2},{-6.,96.25,1.82,91.61},
        {47.,96.82,1.9,92.8},{78.,96.7,2.27,93.73},{112.,95.61,2.9,95.41},
        {135.95,93.8,3.15,95.8},{162.,90.67,3.0,95.34},{187.,85.1,1.84,93.67},
        {214.,80.6,.79,92.65},{236.46,78.14,.33,91.27}
    };
    // G87: square, flared wings, near-level boot, notchback rear light.
    inline constexpr FMark Two[]={
        {-236.32,101.68,.47,86.9},{-217.,103.51,1.4,89.4},{-196.,104.94,1.46,92.},
        {-165.,105.98,1.86,94.22},{-137.35,102.13,3.41,94.35},{-107.,99.42,3.52,93.96},
        {-78.,98.4,1.94,90.7},{-45.,97.25,1.31,88.69},{12.,96.95,1.27,88.18},
        {44.,96.71,1.52,89.66},{74.,96.04,1.86,91.95},{110.,94.49,3.16,94.14},
        {137.35,91.97,3.73,94.35},{164.,88.91,3.04,93.92},{185.,84.94,2.06,91.8},
        {205.,78.93,1.11,89.22},{222.25,76.25,.48,87.23}
    };
    // 982: between the high lamp crowns the centre of the bonnet is low.
    // The rear screen runs into the engine cover, not a separate high boot.
    inline constexpr FMark Cayman[]={
        {-217.21,78.34,.18,81.8},{-203.,80.33,.36,84.2},{-181.,84.13,1.25,86.78},
        {-153.,88.,2.75,89.4},{-124.,89.2,3.72,90.05},{-98.,88.3,3.18,89.35},
        {-68.,86.,2.69,86.7},{-32.,84.2,2.14,83.24},{17.,83.6,2.3,82.21},
        {54.,84.12,3.14,84.5},{84.,85.16,5.07,87.82},{112.,81.3,8.45,89.96},
        {124.,79.64,8.94,90.05},{153.,75.37,7.72,89.11},{175.,68.45,6.27,86.45},
        {198.,58.5,4.64,84.23},{223.75,50.12,1.83,81.85}
    };
    // FL5: long, thin cant rails; rear glass lands ahead of the wing feet.
    inline constexpr FMark Civic[]={
        {-231.292,95.,.76,89.5},{-211.,99.4,1.2,91.72},{-191.,107.6,1.83,93.09},
        {-177.,112.21,1.81,94.6},{-153.,109.38,2.36,94.96},{-136.75,103.5,2.4,95.08},{-103.,101.1,1.4,94.82},
        {-71.,99.3,1.09,92.41},{-32.,98.3,1.18,91.22},{18.,97.35,1.34,90.97},
        {55.,96.94,1.4,91.59},{94.,95.12,2.4,94.37},{117.,92.92,3.,94.95},
        {136.75,90.8,3.23,95.08},{164.,87.36,3.19,94.38},{191.,82.45,2.16,92.96},
        {214.,78.21,.98,91.63},{230.67,75.8,.56,89.75}
    };
    // ZN8: broad arch peaks and a rounded fall from bonnet to grille,
    // swept-up tail below the lip of the boot.
    inline constexpr FMark EightSix[]={
        {-220.65,87.64,.49,83.95},{-204.,90.,1.18,85.1},{-191.,94.98,1.54,86.3},
        {-162.,98.01,3.58,88.36},{-128.75,93.8,5.15,89.12},{-105.,92.35,4.4,88.45},
        {-76.,90.85,3.26,85.43},{-38.,89.48,1.72,83.73},{9.,88.6,1.18,83.18},
        {43.,88.25,2.,84.04},{77.,88.25,3.13,86.45},{101.,85.89,5.14,88.36},
        {128.75,81.22,5.56,89.12},{151.,78.68,5.28,88.48},{175.,73.56,4.44,86.78},
        {191.,69.55,3.21,85.02},{209.996,64.71,2.29,83.47}
    };
    static_assert(FRun(Supra).Valid() && FRun(Zed).Valid() && FRun(Fastback).Valid()
        && FRun(Two).Valid() && FRun(Cayman).Valid() && FRun(Civic).Valid() && FRun(EightSix).Valid());
}
