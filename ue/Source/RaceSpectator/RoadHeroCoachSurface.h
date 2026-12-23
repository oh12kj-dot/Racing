#pragma once
// Included in RoadArt. Invented interchange-free coachworks use centimetres
// about the axle midpoint. Only construction primitives are shared.
enum class HeroRoadModel { R8, Gtr };

struct FHeroFitment
{
    double Axle, FrontTrack, RearTrack, FrontRadius, RearRadius, FrontHalf, RearHalf;
};
inline FHeroFitment HeroFitment(HeroRoadModel Model)
{
    // R8: 20-inch package. GT-R: regular Premium, not wider T-spec.
    return Model==HeroRoadModel::R8 ? FHeroFitment{132.5,164.5,160.5,32.75,34.55,12.25,15.25}
                                   : FHeroFitment{139.,159.,160.,35.60,35.375,12.75,14.25};
}
struct FHeroDriverPose { FVector Grip,Helmet,Elbow; double ElbowSpan; };
inline FHeroDriverPose HeroDriverRig(HeroRoadModel Model)
{
    return Model==HeroRoadModel::R8 ?
        FHeroDriverPose{{28.,-36.2,74.3},{-32.,-36.2,102.5},{-7.,-36.2,62.},18.5} :
        FHeroDriverPose{{33.,-38.,83.3},{-35.,-38.,113.},{-10.,-38.,69.},19.};
}
inline bool HeroRoadView(HeroRoadModel Model,bool Passenger,FVector& Eye,FVector& Target)
{
    const bool R8=Model==HeroRoadModel::R8;
    const double Y0=R8?36.2:38.;
    Eye=Passenger?FVector(R8?-24.:-27.,Y0,R8?101.7:112.5):
        HeroDriverRig(Model).Helmet+FVector(5.2,0.,.45);
    Target=FVector(320.,Passenger?Y0-18.:Eye.Y,R8?63.:69.);
    return true;
}
#include "RoadR35Measured.h"
#include "RoadR8Measured.h"
namespace HeroRoad
{
    inline const FColor Satin(103,111,119,128), Seal(27,31,36,135), Alcantara(63,67,72,203),
        Lower(35,40,46,176), Stitch(96,99,98,195), Chrome(181,189,197,120),
        DarkRed(86,21,29,144), RedOff(139,29,45,142), RedGlow(249,49,49,9),
        BrightRed(221,55,59,19), GlassTint(125,150,172,60), RoadScreen(13,19,26,111),
        Display(137,181,207,44), Net(40,45,50,171), LampWhite(186,198,205,50);

    struct FStation { double X,W,Sill,Belt,Mid; };
    struct FCanopy { double X,TopX,Foot,Top,Height; };
    struct FProfile
    {
        const FStation* Side;
        const FCanopy* Rail;
        int32 StationCount,RailCount,RearGlassEnd,FrontGlassStart,SideGlassBegin,SideGlassEnd;
        double FrontExt,RearExt,FrontRoll,RearRoll;
    };
    // Buck stations, cm from the axle midpoint. The 4S upper rail was
    // re-laid from Audi's side and end elevations (99.3 / 265 / 78.6).
    // The windscreen reaches out over the front axle. The R35 does
    // the opposite: short, upright screen behind a long convex bonnet.
    // The glass edge and hidden cowl share the same terminal station.
    inline constexpr FStation R8Side[]={
        {-205.6,87.4,20.8,70.2,73.8},{-194.,93.1,14.4,79.7,81.7},
        {-178.,95.7,12.5,84.4,85.5},{-154.,96.9,13.0,86.6,85.9},
        {-132.5,97.,13.7,86.75,84.8},{-110.,95.5,14.,86.2,83.6},
        {-86.,93.7,13.2,85.7,83.3},{-61.,92.4,12.9,85.1,83.8},
        {-32.,90.9,13.1,84.8,84.1},{0.,89.7,13.3,84.45,84.5},
        {37.,89.4,13.7,84.1,85.0},{68.,90.8,14.,83.65,85.1},
        {97.,95.0,14.4,84.15,85.4},{124.,96.96,14.5,84.9,85.4},
        {139.,96.9,14.5,84.35,83.7},{157.,95.9,14.6,81.1,79.9},
        {181.,94.,15.,75.9,74.4},{202.,91.4,15.3,69.8,68.9},
        {219.4,88.74,15.85,61.7,62.15}
    };
    inline constexpr FCanopy R8Roof[]={
        {-170.,-170.,65.2,64.7,87.06},{-152.,-146.,70.,54.1,94.55},
        {-133.,-119.,73.,51.9,101.8},{-111.,-87.,75.,53.,110.55},
        {-94.,-61.,76.25,56.3,117.05},{-32.,-32.,77.3,60.1,122.1},
        {-8.,-7.,77.9,62.4,123.76},{27.,23.,78.,63.6,123.25},
        {54.,54.,76.,64.4,117.65},{88.,85.,74.3,66.8,105.4},
        {124.,124.,72.4,72.,85.68}
    };
    inline constexpr FStation GtrSide[]={
        {-228.1,84.55,24.0,90.8,94.9},{-216.,89.6,16.9,98.6,101.9},
        {-197.,93.,15.6,102.7,106.35},{-175.,94.1,14.5,104.34,107.99},
        {-139.,94.74,13.9,103.94,105.3},{-110.,93.6,13.65,102.3,102.9},
        {-87.,92.9,13.4,101.2,101.6},{-58.,92.3,13.2,99.7,100.4},
        {-18.,91.1,13.05,97.5,98.9},{10.,90.95,13.1,96.4,98.1},
        {45.,91.4,13.4,94.9,97.4},{70.,92.4,13.6,93.7,96.8},
        {98.,93.9,13.6,92.2,94.6},{120.,94.6,13.65,91.3,91.8},
        {139.,94.75,13.6,88.95,87.9},{166.,93.15,13.0,82.4,81.4},
        {193.,90.3,12.65,73.6,72.75},{213.,88.9,12.2,67.55,66.21},
        {226.65,84.1,12.45,66.9,65.77}
    };
    inline constexpr FCanopy GtrRoof[]={
        {-165.,-165.,68.,67.5,108.41},{-140.,-141.,71.,59.1,115.3},
        {-114.,-116.,74.1,55.4,122.5},{-82.,-86.,76.2,56.9,131.0},
        {-49.,-56.,77.6,59.8,135.1},{-37.,-39.,78.5,61.9,136.2},
        {-19.,-21.,78.65,63.45,137.0},{-5.,-6.,78.3,64.6,136.7},
        {9.,9.,77.9,65.15,134.4},{38.,37.,75.7,67.4,121.3},
        {70.,70.,72.9,72.5,96.96}
    };
    inline FProfile Profile(HeroRoadModel M)
    {
        return M==HeroRoadModel::R8 ?
            FProfile{R8Side,R8Roof,UE_ARRAY_COUNT(R8Side),UE_ARRAY_COUNT(R8Roof),4,8,4,10,11.58,4.21,18.,13.} :
            FProfile{GtrSide,GtrRoof,UE_ARRAY_COUNT(GtrSide),UE_ARRAY_COUNT(GtrRoof),4,8,2,10,8.58,3.99,17.,14.};
    }

    // Piecewise cubic, monotone in each interval: no wild fender ripple
    // between control stations. Slopes reduce to zero at a real extremum.
    template<typename Sample>
    inline double Cubic(double T,int32 Count,Sample F)
    {
        T=FMath::Clamp(T,0.,double(Count-1));
        const int32 I=FMath::Min(int32(T),Count-2);
        const double U=T-I,A=F(I),B=F(I+1),D=B-A;
        const double A0=I?A-F(I-1):D,B0=I+2<Count?F(I+2)-B:D;
        return BodyBuck::Segment(A,B,BodyBuck::Slope(A0,D),BodyBuck::Slope(B0,D),U);
    }
    struct FCoachSkin
    {
        HeroRoadModel Model;
        FProfile P;
        FHeroFitment F;
        FColor Paint;
        double Rear,Front,BayRear,BayFront,RearSpan,FrontSpan;
        explicit FCoachSkin(HeroRoadModel In,FColor Colour):
            Model(In),P(Profile(In)),F(HeroFitment(In)),Paint(Colour),
            Rear(P.Side[0].X),Front(P.Side[P.StationCount-1].X),
            BayRear(P.Rail[0].X),BayFront(P.Rail[P.RailCount-1].X)
        {
            RearSpan=P.Rail[0].Foot/WidthAt(Station(BayRear),1.);
            FrontSpan=P.Rail[P.RailCount-1].Foot/WidthAt(Station(BayFront),1.);
        }
        bool R8() const { return Model==HeroRoadModel::R8; }
        // Fine enough that soft shadows do not comb along the shoulder.
        static constexpr int SideRows=42;
        FStation Station(double Q) const
        {
            const BodyBuck::TStation<FStation> At(P.Side,P.StationCount,Q);
            return {Q,At.Read(&FStation::W),At.Read(&FStation::Sill),At.Read(&FStation::Belt),At.Read(&FStation::Mid)};
        }
        double ArchZ(double Q,const FStation& S) const
        {
            const bool FrontAx=Q>0.;
            const double Hub=FrontAx?F.FrontRadius:F.RearRadius;
            const double R=Hub+(FrontAx?4.85:R8()?4.27:4.73);
            const double D=FMath::Abs(Q-(FrontAx?F.Axle:-F.Axle));
            if(D>=R+3.4) return S.Sill;
            const double Upper=Hub+FMath::Sqrt(FMath::Max(0.,R*R-D*D));
            const double Foot=Ease((R+3.4-D)/5.);
            return FMath::Lerp(S.Sill,Upper,Foot);
        }
        double WidthAt(const FStation& S,double V) const
        {
            // At the tire the fender sits on the axle track, then rolls
            // softly into the hood/quarter rather than having a hard tube.
            const double Round=V>=.56? .84*Sq((V-.56)/.44):2.6*Sq((.56-V)/.56);
            const double SillTuck=3.75*Bell(S.X/82.)*Sq(1.-V);
            const double UpperDoor=(R8()?2.58:1.5)*Bell((V-(R8()?.468:.55))/(R8()?.185:.215))*
                Bell((S.X-(R8()?-8.:-20.))/(R8()?75.:85.));
            const double Corner=R8()?0.:
                Ease((Rear+56.-S.X)/56.)*(3.14*Ease((.49-V)/.49)+
                    2.93*Ease((V-.77)/.23)-.72*Bell((V-.68)/.14));
            // The blade/door transition is a concavity pinched between two
            // light-catching rails. The GT-R's sill kicks up behind it.
            const double Waist=Ease((S.X+110.)/46.)*Ease((101.-S.X)/57.);
            const double Crease=R8()?2.03*Bell((V-.812+.049*Ease((S.X+60.)/134.))/.061)
                    -1.27*Bell((V-.39)/.24)+1.16*Bell((V-.178)/.071):
                1.47*Bell((V-.826+.076*Ease((S.X+110.)/193.))/.060)-1.53*Bell((V-.41)/.201)
                    +2.69*Bell((V-.249+.102*Ease((S.X+88.)/124.))/.068);
            return S.W-Round-SillTuck-UpperDoor-Corner+Waist*Crease;
        }
        double NoseX(bool IsFront,double U) const
        {
            return (IsFront?Front:Rear)+(IsFront?P.FrontExt:-P.RearExt)*
                FMath::Pow(1.-Sq(FMath::Abs(U)),IsFront?.80:.94);
        }
        double TipSweep(bool IsFront,double U,double V) const
        {
            const double A=FMath::Abs(U);
            if(IsFront)
            {
                // Roll the entire outer bumper, not only the top half:
                // a vertical squared-off ram used to remain below each lamp.
                const double Knee=Ease((A-.576)/.424);
                const double Base=(R8()?7.32:9.6)*Knee;
                const double Top=(R8()?17.76:31.5)*Ease((A-(R8()?.362:.477))/(R8()?.638:.523));
                return -FMath::Lerp(Base,Top,Ease((V-(R8()?.415:.448))/(R8()?.554:.536)));
            }
            // A rolled rear corner set in behind the tail lamp lens, and a
            // lower carbon ledge that turns into the quarter instead of a box.
            if(R8())
                return 5.8*Ease((A-.64)/.36)*Ease((V-.59)/.41)+4.3*Ease((.39-V)/.39)*A*A;
            const double Return=Ease((A-.47)/.53);
            return (2.1+5.6*Ease((A-.863)/.137))*Ease((V-.59)/.41)*Return+5.2*Ease((.58-V)/.58)*(.36+.64*A*A)-
                (1.-A*A)*1.57*Bell((V-.665)/.112)+
                2.32*Ease((V-.787)/.213)*(1.-A*A);
        }
        // A single continuous tooling surface in x / half-width / height.
        // Previously Deck, Side and Face met with three unrelated normals,
        // and the light-sensitive ridge ran across the nose like a box lid.
        // Form the rolls before cutting any lights or radiator mouths, so
        // all three panels, plus the recessed hardware, share the same die.
        FVector Surface(double Q,double U,double V,bool UseMeasure=true) const
        {
            const bool FrontEnd=Q>0.;
            const double FrameDraw=UseMeasure&&R8()&&FrontEnd&&Q>Front-27.?
                R8Measured::SingleframeProjection(U,V)*Ease((Q-Front+27.)/27.):0.;
            const double Reach=FrontEnd?Front:-Rear;
            const double Distance=Reach-FMath::Abs(Q);
            const double Corner=Ease((FMath::Abs(Q)-F.Axle-41.)/18.);
            const FPress Die=R8()?FPress{17.8,12.8,.137,.131,.195}:
                                      FrontEnd?FPress{17.2,16.4,.152,.132,.169}:FPress{17.2,10.4,.081,.091,.165};
            // The R8 nose already has a swept plan profile and a physical
            // shoulder roll. A second parametric corner roll moves the
            // fitted stations and doubles the bend above the outer lamp.
            if(!R8()||!FrontEnd)
                RollEdge(Reach,Die,.077*Corner,Q,U,V);
            else
            {
                // Carry the shoulder radius forward over the door and front
                // wing, and hand over to the swept nose behind the lamps.
                // Ending it at Q=0 stepped the door and left a square wing.
                double Q1=Q,U1=U,V1=V;
                RollEdge(Reach,Die,0.,Q1,U1,V1);
                const double Hold=1.-Ease((Q-92.)/82.);
                U=FMath::Lerp(U,U1,Hold); V=FMath::Lerp(V,V1,Hold);
            }
            const double A=FMath::Abs(U);
            const FStation S=Station(Q);
            const double Lip=Ease(1.-(Reach-FMath::Abs(Q))/(FrontEnd?P.FrontRoll:P.RearRoll));
            const double Run=Ease(1.-(Reach-FMath::Abs(Q))/(FrontEnd?52.:29.));
            const double FaceBow=(FrontEnd?R8()?.92:.77:1.35)*FMath::Sin(PI*V)*(1.-A*A);
            // On the R35 keep the swept light tip ahead of the arch. A
            // normalized height has wildly different physical values either
            // side of the wheel opening. Start the longitudinal sweep only
            // on the unbroken nose, with a tangent at the wheel-side join.
            const double FromWheel=Sat((Q-183.)/(Front-183.));
            const double FrontRun=FromWheel<.091?Sq(FromWheel)/.182:FromWheel-.0455;
            double X0=Q+(NoseX(FrontEnd,U)-(FrontEnd?Front:Rear))*Lip+
                TipSweep(FrontEnd,U,V)*(!R8()&&FrontEnd?FrontRun/.9545:Run)+
                (FrontEnd?1.:-1.)*FaceBow*Lip;
            const double C=FMath::Lerp(S.Mid,S.Belt,FMath::Pow(A,R8()?2.5:3.));
            double Offset=0.;
            if(Q>BayFront) {
                const double Edge=Ease((Q-BayFront)/19.)*Ease((Front-Q)/17.);
                const double Blade=Ease((Q-BayFront)/(Front-BayFront));
                const double Power=R8()?.745-.211*Blade:.65-.227*Blade;
                Offset=R8()?Edge*.37*Bell(A/.369):
                    Edge*(-.68*Bell((A-Power)/.108)+1.85*Bell((A-.828)/.157)+1.05*Bell(A/.369));
                if(!R8()) Offset-=.51*Bell((A-.414-.0011*(Q-160.))/.082)*Bell((Q-167.)/18.6);
            }
            const double Crest=C+Offset*Ease((1.-A)*7.1);
            double Z0=FMath::Lerp(ArchZ(Q,S),Crest,V);
            // V is relative to the local wheel opening. On the arch
            // crown V=0 is a shoulder, not a rolled-under rocker panel.
            const double BodyHeight=Sat((Z0-S.Sill)/(Crest-S.Sill));
            double Y0=U*WidthAt(S,BodyHeight);
            if(Distance<52. && FrontEnd) {
                // Outboard headlight tips chase the arch, the middle plane
                // turns under the hood edge. Compression ends before the hub.
                const double Wing=Ease((A-(R8()?.335:.374))/(R8()?.568:.512));
                Z0+=Run*V*(R8()?FMath::Lerp(-1.46,1.12,Wing):FMath::Lerp(-1.02,8.86,Wing));
                Y0-=U*Run*Ease((A-.64)/.36)*(R8()?2.71:3.53)*Ease((.627-V)/.607);
                if(!R8())
                    X0-=Lip*.72*Ease((A-.39)/.61)*Ease((.71-V)/.65);
                if(!R8())
                {
                    // Once the leading shoulder has swept back, evaluate its
                    // crown in physical x, not compressed hood-parameter x.
                    const double High=Ease((A-.637)/.297)*Ease((Q-164.)/26.)*Ease((V-.615)/.361);
                    const double Crown=84.14-.34*(X0-166.)+.00078*Sq(X0-166.);
                    Z0=FMath::Lerp(Z0,FMath::Lerp(S.Sill,Crown,V),High);
                    // Triangulated Premium side trim centres, cm:
                    // lip side (205.9,82.6,22.4), running outer (200.1,87.4,42.8).
                    // Continue this lower-corner return into the SIDE, not
                    // just the fascia, to keep the wheel-side seam sealed.
                    const double Wrap=Ease((A-.768)/.232)*Ease((Q-177.)/(Front-177.));
                    const double Return=1.-Ease((V-.14)/.66);
                    X0-=Wrap*(3.8+6.2*Return);
                    Y0+=FMath::Sign(U)*Wrap*(1.7+2.9*Return);
                }
            }
            if(!FrontEnd && Distance<41.) {
                const double Tuck=Ease((A-.48)/.52);
                const double Below=Ease((.405-V)/.396);
                // Return the diffuser ends into the body instead of
                // finishing on two square vertical posts beside the pipes.
                X0+=Run*Sq(A)*(R8()?4.46:2.3)*Below;
                Y0-=U*Run*Tuck*Below*(R8()?3.84:4.52);
                Z0+=Run*Tuck*Below*(R8()?3.27:3.82);
                if(R8()) {
                    X0+=Run*2.14*Bell((V-.598)/.182)*Bell(A/.64);
                    Z0+=Run*(1.55-2.84*Sq(A))*V;
                } else {
                    // Continuous pressed return below the GT-R's two pairs
                    // of circular lamps, including the recessed plate box.
                    const double Ledge=.615-.042*Ease((A-.437)/.422);
                    const double Edge=Ease((.425+.081*(V-.492)-A)/.16)
                        *Ease((V-.348)/.077)*Ease((.632-V)/.034);
                    X0+=Run*(4.26*Edge+1.81*Bell((V-Ledge)/.081)
                        -1.20*Bell((V-.448)/.137)*Bell((A-.724)/.214));
                    X0+=Run*.64*Ease((V-.843)/.157)*Tuck;
                    Z0-=Run*2.94*Sq(A)*V;

                    // The 2024 tail panel is pressed around two *circular*
                    // reflector buckets, not a UV decal wrapped over a rolled
                    // shoulder. Keep the lens land metric in rear elevation.
                    // Blend the land into the surrounding stamped quarter, lip
                    // and deck. Recess, optic stack and brake ring all share it.
                    const double Land=Run*Ease((V-.562)/.091)*Ease((A-.276)/.11);
                    Y0=FMath::Lerp(Y0,U*FMath::Lerp(S.W,85.,Run),Land);
                    Z0=FMath::Lerp(Z0,FMath::Lerp(S.Sill,S.Mid,V),Land);
                }
            }
            if(UseMeasure&&R8()&&FrontEnd)
            {
                // Use the longitudinal fit in the centre of the nose.
                // At the outer wing the fit's short fixed-to-end span folds
                // the reflection above the lamp. Sweep that entire section
                // continuously from the axle instead.
                const double WingBlend=Ease((A-.45)/.44);
                const double Sweep=Ease((Q-F.Axle)/(Front-F.Axle));
                const double WingX=X0-8.4*Sweep;
                const double Fixed=F.Axle+F.FrontRadius+5.65;
                double CentreX=X0;
                if(WingBlend<1. && X0>Fixed && Q>Fixed)
                {
                    const double OldEnd=Surface(Front,U,V,false).X;
                    if(OldEnd>Fixed+.05)
                    {
                        const double NewEnd=R8Measured::ReturnFloor(
                            OldEnd+R8Measured::Retreat(A,V),Fixed+7.3,6.6);
                        const double Range=OldEnd-Fixed;
                        const double T=Sat((X0-Fixed)/Range);
                        CentreX=Fixed+(X0-Fixed)/(1.+T*(Range/(NewEnd-Fixed)-1.));
                    }
                }
                X0=FMath::Lerp(CentreX,WingX,WingBlend);
            }
            const auto& Fit=BodyBuck::GlassFit[R8()?5:6];
            FVector Formed=(FrontEnd?Fit.Front:Fit.Rear).Dress({X0,Y0,Z0},
                Q-(FrontEnd?BayFront:BayRear),U,FrontEnd?FrontSpan:RearSpan,V,S.Mid,Crest,FrontEnd);
            if(UseMeasure&&R8()&&FrontEnd)
            {
                Formed.X+=FrameDraw;
                Formed.Z-=R8Measured::CowlDrop(Formed.X)*Ease((V-.56)/.40);
            }
            // Roll the visible corners inward behind the full-width arches.
            // Face, side, seams and recessed optics all use this same surface.
            if(R8()||!FrontEnd)
            {
                const double EndBlend=Ease((FMath::Abs(Q)-F.Axle-42.)/(FrontEnd?45.:47.));
                const double ReturnBlend=Sq(Sq(A))*EndBlend;
                const double Crown=Ease((V-.52)/.48);
                const double FloorBlend=1.-Ease(V/.46);
                // A width scale preserves the ordering of the cross-section
                // samples. Subtracting width at the outer columns bunched
                // the front wing and produced a second reflection ridge.
                Formed.Y*=1.-EndBlend*(.021+.031*Crown+.026*FloorBlend);
                Formed.X+=(FrontEnd?-1.:1.)*ReturnBlend*(R8()?3.8:5.1);
                Formed.Z-=ReturnBlend*(R8()?3.7:3.3)*Crown;
                // The apparent 90-degree edge came from the high, wide
                // side sections showing behind the nominal end face. Roll
                // those sections by physical height, including at the axle.
                // Hand over between the two shoulder dies along the door.
                // Switching at Q=0 left a 2.8 cm step halfway down it.
                const double Fore=Ease((Q+70.)/140.),Half=FMath::Abs(Formed.Y);
                const double ShoulderRise=R8()?FMath::Lerp(Ease((Formed.Z-66.)/20.),Ease((Formed.Z-58.)/32.),Fore):
                    Ease((Formed.Z-81.)/22.);
                const double ShoulderWidth=R8()?FMath::Lerp(Ease((Half-72.)/25.),Ease((Half-63.)/35.),Fore):
                    Ease((Half-72.)/25.);
                const double Quarter=R8()?1.:Ease((-Q-88.)/52.);
                Formed.Y-=FMath::Sign(U)*ShoulderRise*ShoulderWidth*Quarter*(R8()?11.8:12.5);
                if(!R8())
                {
                    Formed.Z-=2.7*Run*Ease((V-.90)/.10);
                    // Raise the complete tail-lamp land. The same surface
                    // drives the openings, lenses and brake emitters.
                    const double LampLand=Ease((V-.61)/.16)*Ease((A-.25)/.16);
                    Formed.Z+=Run*LampLand*(4.0+1.4*Ease((A-.50)/.28));
                }
            }
            return Formed;
        }
        FVector Side(double Q,double V,double Sign,double Inset=0.) const
        {
            return Surface(Q,Sign,V)-Y*(Sign*Inset);
        }
        FVector Deck(double Q,double U) const { return Surface(Q,U,1.); }

        // Exact chord already emitted by Shell's outer-wing rows.
        // A cooler support column can insert many additional vertices, which
        // must lie on these same chords, rather than sampling the continuous
        // die again and leaving a visible zipper through the bumper paint.
        void R8WingEnd(double U,double V,FVector& Point,FVector& Normal) const
        {
            constexpr int Bands=SideRows;
            const double Index=Sat(V)*Bands;
            const int K=FMath::Min(int(Index),Bands-1);
            const double A=double(K)/Bands,B=double(K+1)/Bands;
            const auto N=[&](double H){
                const FVector Along=Surface(Front,U,H)-Surface(Front-.091,U,H);
                const FVector Height=Surface(Front,U,FMath::Min(1.,H+.0013))
                    -Surface(Front,U,FMath::Max(0.,H-.0013));
                return (FVector::CrossProduct(Height,Along)*FMath::Sign(U)).GetSafeNormal();
            };
            Point=FMath::Lerp(Surface(Front,U,A),Surface(Front,U,B),Index-K);
            Normal=FMath::Lerp(N(A),N(B),Index-K).GetSafeNormal();
        }

        // The measured R35 headlamp begins over the front wing, not on
        // the vertical bumper face. Author both sides of the rollover as
        // one continuous strip for the fascia, lamp and bonnet apertures.
        double NoseBandTop() const { return R8()?1.:1.95; }
        double NoseBandDeckStart() const { return R8()?Front:Front-103.; }
        FVector NoseBand(double U,double V,double Recess=0.) const
        {
            if(R8()) return Face(true,U,V,Recess);
            // A single tangent arc across the bumper-to-bonnet rollover:
            // below it follow the fascia, above it the measured wing. A
            // sharp switch at V=1 would add an unintended crease under the lens.
            const double Dq=(Front-NoseBandDeckStart())/(NoseBandTop()-1.);
            const double T=Sat((V-.90)/.20);
            const double Along=V>=1.10?(V-1.)*Dq:.10*Dq*Sq(T);
            const double Rise=V<=.90?V:1.-.10*Sq(1.-T);
            const FVector Point=Surface(Front-Along,U,Rise)+R35Measured::Correction(U,V);
            if(Recess==0.) return Point;
            // A liner turns towards the back of the wing on the bonnet,
            // instead of tunnelling horizontally through the lens cover.
            const double Bend=R8()?0.:Ease((V-.87)/.39);
            return Point-Recess*(X*(1.-Bend)+Z*Bend).GetSafeNormal();
        }

        template<class Param>
        void Sheet(FMesh& M,EPressFace Type,int Rows,int Columns,Param Coord,FColor Colour) const
        {
            FormPanel(M,Front,-Rear,[&](double Q,double U,double V){
                return Surface(Q,U,V);
            },Type,Rows,Columns,Coord,Colour);
        }
        double RailVal(double T,double FCanopy::*M) const
        {
            return Cubic(T,P.RailCount,[&](int32 I){ return P.Rail[I].*M;});
        }
        double RailIndex(double Q) const
        {
            int32 I=0;
            while(I<P.RailCount-2 && P.Rail[I+1].X<Q) ++I;
            double L=I,H=I+1.;
            for(int J=0;J<21;++J) {
                const double Mid=(L+H)*.5;
                if(RailVal(Mid,&FCanopy::X)<Q) L=Mid; else H=Mid;
            }
            return (L+H)*.5;
        }
        double FootU(double Q) const
        {
            return RailVal(RailIndex(Q),&FCanopy::Foot)/WidthAt(Station(Q),1.);
        }
        FVector Canopy(double T,double U,double Inset=0.) const
        {
            const double Side=U<0.?-1.:1.;
            const double A=FMath::Abs(U);
            constexpr double Header=.705;
            const double Q=RailVal(T,&FCanopy::X);
            const double Foot=RailVal(T,&FCanopy::Foot);
            const double Top=RailVal(T,&FCanopy::Top);
            const double RoofX=RailVal(T,&FCanopy::TopX);
            const double RoofZ=RailVal(T,&FCanopy::Height);
            const FVector Bond=Deck(Q,Side*Foot/WidthAt(Station(Q),1.));
            // Carry the sweep continuously from the roof to the sill.
            // Previously both ends were flat and the glass bulged only
            // halfway up; this made a second reflection across the pane.
            const auto& Fit=BodyBuck::GlassFit[R8()?5:6];
            const double End=P.RailCount-1.;
            const double Forward=Ease((T-P.FrontGlassStart+2.)/2.);
            const double Back=Ease((P.RearGlassEnd+2.-T)/2.);
            const double AtCowl=Ease((T-P.FrontGlassStart)/(End-P.FrontGlassStart));
            const double AtHatch=Ease(1.-T/P.RearGlassEnd);
            const double NearEnd=Ease(T/1.67)*Ease((End-T)/1.43);
            const double Along=Fit.Front.Sweep*AtCowl-Fit.Rear.Sweep*AtHatch;
            const double Ratio=FMath::Lerp(1.,Sq(Top/Foot),AtCowl+AtHatch);
            const double Bow=Along*Ratio+Forward*Fit.Brow*(1.-AtCowl)-Back*Fit.Crown*(1.-AtHatch);
            const double Cant=FMath::Lerp((T>P.FrontGlassStart?Fit.Front.Drop:Fit.Rear.Drop)*Ratio,
                R8()?4.03:4.18,NearEnd);
            if(A<=Header) {
                const double R=Sq(A/Header);
                const double RoofReach=RoofX+Along-Bow*R;
                const double CowlDelta=R8()?R8Measured::CowlDrop(RoofReach):0.;
                return {RoofReach,Side*Top*A/Header,
                    RoofZ-Cant*R*(1.-.32*NearEnd*(1.-R))-Inset-CowlDelta};
            }
            const double V=(A-Header)/(1.-Header);
            const double RoofLip=RoofX+Along-Bow;
            const double CowlDelta=R8()?R8Measured::CowlDrop(RoofLip):0.;
            return {FMath::Lerp(RoofLip,Bond.X,V),
                // Land on the deck itself, not on the nominal rail: the rolled
                // shoulder draws the deck edge inboard of that figure.
                Side*(FMath::Lerp(Top,FMath::Abs(Bond.Y),V)+NearEnd*(R8()?1.23:1.65)*4.*V*(1.-V)-Inset),
                FMath::Lerp(RoofZ-Cant-CowlDelta,Bond.Z,V)+NearEnd*3.8*V*(1.-V)};
        }

        FVector Face(bool IsFront,double U,double V,double Recess=0.) const
        {
            return Surface(IsFront?Front:Rear,U,V)-X*(IsFront?Recess:-Recess);
        }

        void GroundAndWells(FMesh& M) const
        {
            // Underside does not bridge the four tire envelopes.
            M.Loft({{Rear+.7,54.,18.5,22.1},{-F.Axle-23.,54.7,13.,16.},
                {-F.Axle+27.,57.,12.1,15.9},{0.,70.,11.7,14.8},
                {F.Axle-31.,56.5,12.5,14.8},{F.Axle+26.,55.5,13.7,16.7},
                {Front-(R8()?12.1:1.1),56.2,16.1,19.8}},Carbon,.7,28);
            for(double Sign:{-1.,1.}) for (int Ax=0;Ax<2;++Ax)
            {
                const double Centre=Ax?F.Axle:-F.Axle;
                const double Radius=Ax?F.FrontRadius:F.RearRadius;
                const double Start=Centre-Radius-7.95,End=Centre+Radius+7.95;
                M.Patch(5,72,[&](int J,int K){
                    const double Q=FMath::Lerp(Start,End,Sign>0.?K/71.:1.-K/71.);
                    const double T=J/4.;
                    const FVector A=Side(Q,0.,Sign);
                    // The liner starts behind the rolled lip and keeps the
                    // same outer arch profile deeper in the wheel house.
                    return FVector(A.X,FMath::Lerp(A.Y-Sign*.02,Sign*48.4,T),A.Z+.78*Ease(T));
                },Lower);
                M.Patch(5,58,[&](int J,int K){
                    const double Q=FMath::Lerp(Start,End,(Sign>0.?57-K:K)/57.);
                    const FVector A=Side(Q,0.,Sign);
                    return FVector(A.X,Sign*48.4,FMath::Lerp(13.07,A.Z+.78,J/4.));
                },Lower);
            }
        }

        // The lower blade is a convex sail *next to* a deep black inlet.
        // It must end before the wheel arch starts rolling up: using the
        // arch-normalised height beyond that point kinks its trailing edge.
        FVector BladeUV(double Q,double T) const
        {
            const double RearLip=Ease((Q+88.2)/5.5);
            const double Shut=Ease((-40.5-Q)/4.9);
            const double Rise=Ease((Q+88.2)/12.)*Ease((-40.5-Q)/13.);
            const double End=(1.-RearLip*Shut);
            const double Bottom=.157+.068*Ease((-Q-57.)/25.)+.11*Sq(End);
            const double Top=.922-.019*Ease((-Q-51.)/31.)-.081*Sq(End);
            const double V=FMath::Lerp(Bottom,Top,T);
            const double Q0=Q+Rise*((.51-T)*7.54-1.29*FMath::Sin(PI*T));
            const double Lip=Ease((Q+84.8)/23.);
            const double Fold=Ease((Q+62.2)/3.35);
            const double Mouth=7.83-1.92*Ease((Q+57.)/13.);
            const double Depth=FMath::Lerp(-1.34-1.79*Lip,Mouth,Fold);
            const double Rim=Ease(FMath::Min(T,1.-T)*8.76);
            return FVector(Q0,V,Depth*RearLip*Shut*Rim);
        }
        FVector BladeEdge(double Q,double T,double Sign) const
        {
            const FVector B=BladeUV(Q,T);
            return Side(B.X,B.Y,Sign,B.Z);
        }
        void BladePanel(FMesh& M,double A,double B,double Sign,int Segment,int Samples) const
        {
            const auto Xat=[&](int K) {
                return FMath::Lerp(A,B,(Sign>0.?Samples-1-K:K)/double(Samples-1));
            };
            for(bool Upper:{false,true}) {
                // Preserve the door/shoulder normals all the way to the
                // lip while sharing exactly the metal-to-paint boundary.
                Sheet(M,EPressFace::Side,14,Samples,[&](int J,int K) {
                    const double Q=Xat(K),T=Upper?1.:0.;
                    const FVector E=BladeUV(Q,T);
                    const double Blend=Upper?1.-J/13.:J/13.;
                    return FVector(FMath::Lerp(Q,E.X,Blend),Sign,FMath::Lerp(T,E.Y,Blend));
                },Paint);
            }
            const auto Band=[&](int Rows,double Low,double High,FColor C) {
                M.Patch(Rows,Samples,[&](int J,int K){
                    return BladeEdge(Xat(K),FMath::Lerp(Low,High,J/double(Rows-1)),Sign);
                },C);
            };
            Band(4,0.,.045,Paint);
            Band(20,.045,.954,Segment==2?Paint:Segment==3?Satin:Inlet);
            Band(4,.954,1.,Paint);
        }
        void Shell(FMesh& M,FMesh& GlazingMesh) const
        {
            GroundAndWells(M);
            static constexpr double R8Cuts[]={-205.6,-177.,-88.2,-84.8,-62.2,-58.85,-40.5,91.,219.4};
            static constexpr double GtrCuts[]={-228.1,-176.,-38.,69.5,78.,100.,105.5,116.,226.65};
            const auto& Cuts=R8()?R8Cuts:GtrCuts;
            for(double Sign:{-1.,1.})
            {
                for(int Segment=0;Segment<8;++Segment)
                {
                    const bool InletRun=!R8()&&Segment>=3&&Segment<=6;
                    const int32 N=FMath::Max(5,int32((Cuts[Segment+1]-Cuts[Segment])*.735)+1);
                    const auto Q=[&](int K){return FMath::Lerp(Cuts[Segment],Cuts[Segment+1],K/double(N-1));};
                    if(R8()&&Segment>=2&&Segment<=5) {
                        BladePanel(M,Cuts[Segment],Cuts[Segment+1],Sign,Segment,FMath::Max(N,10));
                        continue;
                    }
                    const auto Port=[&](double X0){
                        // GT-R's narrow vent sits immediately behind the front wheel.
                        const double T=Ease((X0-71.9)/9.9)*Ease((112.-X0)/8.9);
                        const double U=Ease((X0-75.)/35.);
                        const double C=.403+.385*U;
                        return FVector(C-.038*T-.005,C+.074*T+.005,T);
                    };
                    const auto Band=[&](int Part,double Depth,FColor Colour,double A0=0.,double B0=1.){
                        const int32 Rows=Part!=1?24:B0-A0>.63?12:4;
                        M.Patch(Rows,N,[&](int J,int K){
                            const double T=FMath::Lerp(A0,B0,J/double(Rows-1));
                            const double A=Q(Sign>0.?N-1-K:K); const FVector B=Port(A);
                            const double V=!InletRun?T:Part==0?T*B.X:Part==1?FMath::Lerp(B.X,B.Y,T):FMath::Lerp(B.Y,1.,T);
                            const double Dug=Part==1 ? Depth*B.Z*Ease(FMath::Min(T,1.-T)*6.2) :0.;
                            return Side(A,V,Sign,Dug);
                        },Colour);
                    };
                    if(!InletRun) {
                        Sheet(M,EPressFace::Side,SideRows+1,N,[&](int J,int K){
                            return FVector(Q(K),Sign,J/double(SideRows));
                        },Paint);
                        continue;
                    }
                    const double Inset=1.46;
                    Band(0,0.,Paint);
                    Band(1,Inset,Paint,0.,.11);
                    Band(1,Inset,Seal,.11,.875);
                    Band(1,Inset,Paint,.875,1.);
                    Band(2,0.,Paint);
                }
                if(R8()) {
                    for(int J=0;J<7;++J) for(int I=0;I<10;++I) {
                        const double Q=-57.66+J*1.94;
                        const FVector A=BladeEdge(Q,.129+I*.074,Sign);
                        const FVector B=BladeEdge(Q,.129+(I+1)*.074,Sign);
                        M.Line(A+Y*Sign*.23,B+Y*Sign*.23,Sign*Y,.42,Net);
                    }
                } else {
                    const FVector A=Side(98.6,.756,Sign,.92),B=Side(107.3,.806,Sign,.91);
                    M.Rod(A,B,.31,Satin,10,.66);
                }
                // The sill folds under the body. Its outer face is a separate
                // carbon extrusion on the Nissan and a bright blade on the Audi.
                const auto Sill=[&](double T,double V) {
                    const double Q=FMath::Lerp(R8()?-88.:-94.,R8()?87.:93.,T);
                    const double Tip=Sq(Sq(2.*T-1.));
                    return Side(Q,(.018+.082*V+.074*Tip*V),Sign) +
                        Y*(Sign*((R8()?1.52:2.17)*FMath::Sin(PI*V)-.22))-
                        Z*((1.-V)*(R8()?1.35:2.28));
                };
                M.Patch(6,51,[&](int J,int K) {
                    return Sill((Sign>0.?50-K:K)/50.,J/5.);
                },Carbon);
                if(R8())
                {
                    // Satin insert begins under the door's trailing edge
                    // and follows the short rocker ahead of the rear tyre.
                    M.Patch(4,31,[&](int J,int K){
                        const double U=(Sign>0.?30-K:K)/30.;
                        const double T=FMath::Lerp(.02,.39,U);
                        const double V=.23+J*(.016+.022*Ease(U/.09)*Ease((1.-U)/.16));
                        return Sill(T,V)+Y*(.093*Sign);
                    },Satin);
                }
                else
                {
                    M.Patch(3,81,[&](int J,int K){
                        const double T=(Sign>0.?80-K:K)/80.;
                        return Sill(T,.176+.040*J)+Y*(.086*Sign);
                    },FColor(174,20,34,87));
                }
                // Lay the shut over the *same* contoured door; a series of
                // straight chords with the leading end buried broke into dots.
                const auto Door=[&](double Q0,double Q1,double V0,double V1){
                    const int Samples=FMath::Abs(Q1-Q0)>49.?55:34;
                    const auto At=[&](double T){
                        return Side(FMath::Lerp(Q0,Q1,T),FMath::Lerp(V0,V1,T),Sign,-.155);
                    };
                    for(int I=0;I<Samples;++I) M.Line(At(I/double(Samples)),At((I+1.)/Samples),Sign*Y,.338,Seal);
                };
                if(R8()) {
                    Door(81.,90.,.18,.994);Door(81.,-36.,.18,.213);
                    Door(-36.,-39.,.213,.273);Door(-39.,-38.,.273,.899);Door(-38.,-59.,.899,.996);
                } else {
                    Door(63.,67.,.191,.997);Door(63.,-59.,.191,.202);
                    Door(-59.,-64.,.202,.244);Door(-64.,-67.,.244,.993);
                }
                const auto Hood=[&](double T){
                    if(R8()) return Deck(FMath::Lerp(BayFront,Front,T),Sign*(.817-.285*Ease(T)))+Z*.129;
                    const FVector2D Tip=R35Measured::HoodSideTip;
                    const double EndQ=Front-(Tip.Y-1.)*(Front-NoseBandDeckStart())/.95;
                    const double Q=FMath::Lerp(BayFront,EndQ,T);
                    const double U=Sign*FMath::Lerp(.790,Tip.X,Ease(T));
                    if(Q<NoseBandDeckStart()) return Deck(Q,U)+Z*.129;
                    return NoseBand(U,1.+.95*(Front-Q)/(Front-NoseBandDeckStart()),-.094);
                };
                for(int J=0;J<55;++J) M.Line(Hood(J/55.),Hood((J+1.)/55.),Z,.317,Seal);
                for(int K=0;R8()&&K<11;++K)
                {
                    const auto Link=[&](double T){
                        return Face(true,Sign*(R8()?.532:.603),1.-(R8()?.141:.297)*T,-.104);
                    };
                    M.Line(Link(K/11.),Link((K+1.)/11.),X,.216,Seal);
                }
                const FVector Pull=Side(R8()?-46.:-64.,R8()?.939:.895,Sign);
                M.Rod(Pull-X*4.4,Pull+X*3.45,.66,Seal,14,.66);
                M.Rod(Pull-X*3.4+Y*(Sign*.37),Pull+X*2.55+Y*(Sign*.37),.42,R8()?Satin:Chrome,12,.81);
                const auto DeckRun=[&](double A,double B,bool Bay){
                    const int32 N=FMath::Max(3,int32((B-A)*.63)+1);
                    // The quarter between canopy and arch is narrow. Spend
                    // the density on the pressed hood, not on the glass edge.
                    const int32 Width=Bay?10:26;
                    Sheet(M,EPressFace::Deck,N,Width,[&](int J,int K){
                        const double Q=FMath::Lerp(A,B,J/double(N-1));
                        const double Inner=Bay?FootU(Q):0.;
                        return FVector(Q,Sign*FMath::Lerp(Inner,1.,K/double(Width-1)),1.);
                    },Paint);
                };
                DeckRun(Rear,BayRear,false);DeckRun(BayRear,BayFront,true);DeckRun(BayFront,NoseBandDeckStart(),false);
            }
            CanopyShell(M,GlazingMesh);
        }

        void CanopyShell(FMesh& M,FMesh& GlazingMesh) const
        {
            CabinMirror(M,Canopy(P.FrontGlassStart+.11,0.),R8()?5:6);
            BodyBuck::ParkedWipers(M,[&](double V,double U){
                return Canopy(FMath::Lerp(P.RailCount-1.11,double(P.FrontGlassStart),V),.672*U);
            },false);
            const auto Band=[&](FMesh& Out,int I,double TA,double TB,auto Range,FColor Tint){
                Out.Patch(8,13,[&](int J,int K){
                    const double T=I+FMath::Lerp(TA,TB,J/7.);
                    const FVector2D B=Range(T);
                    return Canopy(T,FMath::Lerp(B.X,B.Y,B.Y>B.X?1.-K/12.:K/12.));
                },Tint);
            };
            const auto Strip=[&](FMesh& Out,int I,double A,double B,double L,double H,FColor Tint){
                Band(Out,I,A,B,[&](double){return FVector2D(L,H);},Tint);
            };
            const auto BackGlassEdge=[&](double T){
                // C-pillar surrounds stay visibly pronounced on the GT-R,
                // but the glass seal follows the same compound roof return
                // instead of stepping from one solid stripe to another.
                return .584+.098*Ease((T-.42)/2.8);
            };
            const auto QuarterTop=[&](double T){
                const double RearFade=(R8()?.172:.169)*Bell((T-P.SideGlassBegin-.049)/(R8()?.64:.665));
                return (R8()?.741:.747)+RearFade+.166*Ease((T-8.64)/.87);
            };
            for(int32 I=0;I<P.RailCount-1;++I)
            {
                const double Re=I==0?.17:0., Fr=I==P.RailCount-2?.89:1.;
                const bool RearWindow=I<P.RearGlassEnd, FrontWindow=I>=P.FrontGlassStart;
                if(RearWindow||FrontWindow) {
                    const auto Edge=[&](double T){return FrontWindow?.672:BackGlassEdge(T);};
                    // One unbroken pane across the centreline, with tangent
                    // normals across station boundaries rather than two
                    // independently faceted half-panes per rail segment.
                    const int32 Base=GlazingMesh.P.Num();
                    constexpr int32 N=35;
                    for(int32 J=0;J<8;++J) {
                        const double T=I+FMath::Lerp(Re,Fr,J/7.);
                        for(int32 K=0;K<N;++K) {
                            const double U=Edge(T)*(1.-2.*K/(N-1.));
                            const FVector Along=Canopy(T+.001,U)-Canopy(T-.001,U);
                            const FVector Across=Canopy(T,U+.001)-Canopy(T,U-.001);
                            GlazingMesh.Vertex(Canopy(T,U),FVector::CrossProduct(Along,Across).GetSafeNormal(),GlassTint);
                        }
                    }
                    BodyBuck::PaneIndices(GlazingMesh,Base,8,N);
                    for(double Sign:{-1.,1.}) {
                        Band(M,I,Re,Fr,[&](double T){return FVector2D(Sign*Edge(T),Sign*(Edge(T)+.017));},Seal);
                        Band(M,I,Re,Fr,[&](double T){return FVector2D(Sign*(Edge(T)+.017),Sign*.711);},Paint);
                        if(Re>0.) Strip(M,I,0.,Re,0.,Sign*.711,Paint);
                        if(Fr<1.) Strip(M,I,Fr,1.,0.,Sign*.711,Paint);
                    }
                } else Strip(M,I,0.,1.,-.711,.711,Paint);
                for(double Sign:{-1.,1.})
                {
                    const bool Quarter=I>=P.SideGlassBegin && I<P.SideGlassEnd;
                    if(!Quarter) {
                        Strip(M,I,0.,1.,Sign*.711,Sign,R8()&&I==P.SideGlassBegin-1?FColor(76,84,90,128):Paint);
                        continue;
                    }
                    const int32 BColumn=R8()?5:4;
                    const double A=I==P.SideGlassBegin?(R8()?.103:.261):I==BColumn?(R8()?.116:.354):0.;
                    const double B=I==BColumn-1?(R8()?.927:.829):I==P.SideGlassEnd-1?(R8()?.33:.282):1.;
                    Band(M,I,0.,1.,[&](double T){return FVector2D(Sign*.711,Sign*(QuarterTop(T)-.011));},Paint);
                    Band(M,I,0.,1.,[&](double T){return FVector2D(Sign*(QuarterTop(T)-.011),Sign*QuarterTop(T));},Seal);
                    Strip(M,I,0.,1.,Sign*.965,Sign*.976,Seal);
                    Strip(M,I,0.,1.,Sign*.976,Sign,Paint);
                    if(A>0.) Band(M,I,0.,A,[&](double T){return FVector2D(Sign*QuarterTop(T),Sign*.965);},
                         I==BColumn?Seal:Paint);
                    if(B<1.) Band(M,I,B,1.,[&](double T){return FVector2D(Sign*QuarterTop(T),Sign*.965);},
                         I==BColumn-1?Seal:Paint);
                    Band(GlazingMesh,I,A,B,[&](double T){return FVector2D(Sign*QuarterTop(T),Sign*.965);},GlassTint);
                }
            }
            // Project the ceramic border back onto the curved pane.
            // Do not tint the whole rear window or hide the R8 engine bay.
            for(double T0:{.17, double(P.RearGlassEnd)-.119,
                           double(P.FrontGlassStart), double(P.RailCount-1)-.214}) {
                const bool Back=T0<P.RearGlassEnd;
                M.Patch(3,29,[&](int J,int K){
                    const double T=T0+.051*J;
                    return Canopy(T,(1.-K/14.)*(Back?BackGlassEdge(T):.679),.127);
                },Seal);
            }
            if(!R8()) for(int J=0;J<11;++J) {
                const double T=.572+.282*J;
                const auto Point=[&](int K) {
                    return Canopy(T,BackGlassEdge(T)*(K/9.-1.),.132);
                };
                for(int K=0;K<18;++K) M.Line(Point(K),Point(K+1),Z,.088,FColor(79,64,49,116));
            }
            // Join the glass/deck extremities to close the cowl and rear
            // quarter; do not fill the cabin between the seats.
            for(double T:{0.,double(P.RailCount-1)}) {
                M.Patch(4,40,[&](int J,int K){
                    const double U=-1.+2.*K/39.;
                    const double Q=RailVal(T,&FCanopy::X);
                    // At |u|=1 both positions coincide. A small pressed foot
                    // ends below the cowl, not in a row of zero normals.
                    const FVector Edge=Canopy(T,U);
                    const double Span=Edge.Y/WidthAt(Station(Q),1.);
                    return FMath::Lerp(Deck(Q,Span)-Z*.32,Edge,J/3.);
                },Seal);
            }
        }
    };
}
