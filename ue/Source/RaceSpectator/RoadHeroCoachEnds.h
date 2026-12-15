#pragma once
namespace HeroRoad
{
    enum class EPort { Mesh, Frame, Cooler, Curtain, Vent, MainLamp, BladeLamp, RunningCells, TailStrip, TailRing, R8Tailpipe, GtrTailpipes, Diffuser, Plate };
    struct FPort
    {
        EPort Type;
        double Low,High,Tilt,Shape;
        // For the polygonal grille and the light blade, not round lamps.
        double Shoulder=.0, Kick=.0;
    };

    struct FCoachEnds
    {
        const FCoachSkin& Skin;
        FMesh& M;
        FMesh& Stop;
        FOpticalHardware& Lamps;
        FVector& Plate;
        explicit FCoachEnds(const FCoachSkin& A,FMesh& B,FMesh& C,FOpticalHardware& D,FVector& E):
            Skin(A),M(B),Stop(C),Lamps(D),Plate(E){}
        static FVector2D Bounds(FPort P,double S)
        {
            // The two sides end in a real rounded tangent. Shape=2 is
            // circular, 4-12 is the faceted radiator/vent with a round corner.
            const double U=2.*S-1.;
            const double H=(P.High-P.Low)*.5;
            const double C=(P.High+P.Low)*.5+P.Tilt*U;
            // A high-order grille superellipse sampled in X leaves a very
            // steep jump at each corner. Bound its slope and retain the
            // true rounded tangents on the Nissan optical bores.
            const bool Grille=P.Type==EPort::Mesh||P.Type==EPort::Vent;
            const double R=Grille?
                1.-.986*FMath::Pow(FMath::Abs(U),P.Shape*2.27):
                FMath::Pow(FMath::Max(.00002,1.-FMath::Pow(FMath::Abs(U),P.Shape)),1./P.Shape);
            // Keep the long straight sections of the 4S facelift and
            // the two cooling duct knees. Their grille, light and recess
            // all use these same curves; an ellipse rounds off both corners.
            if(P.Type==EPort::Frame)
            {
                const double T=FMath::Abs(U);
                return {.180-.011*T+.465*Sat((T-.792)/.208),
                        .851-.025*T-.183*Sat((T-.684)/.316)};
            }
            if(P.Type==EPort::BladeLamp)
            {
                const double T=P.Tilt>0.?S:1.-S;
                return {.823-.122*Sat(T/.253)+.030*T+.023*Sq(Sq(T)),
                        .830+.150*T-.009*Ease((T-.957)/.043)};
            }
            if(P.Type==EPort::Cooler)
            {
                const double T=P.Tilt>0.?S:1.-S;
                return {.212+.015*T+.304*Sat((T-.788)/.212),
                        .223+.359*Sat(T/.261)+.087*T-.047*Ease((T-.936)/.064)};
            }
            if(P.Type==EPort::Curtain)
            {
                const double T=P.Tilt>0.?S:1.-S;
                return {.143-.085*T,.151+.330*Sat(T/.82)-.291*Sat((T-.82)/.18)};
            }
            const double End=Ease((FMath::Abs(U)-.698)/.302);
            // Corner bevels taper to the tip just like the port itself.
            // Without R the upper and lower boundaries crossed near H=0.
            return {C-R*(H-P.Shoulder*End),C+R*(H-P.Kick*End)};
        }
        using Ports=std::initializer_list<FPort>;
        // One continuous boundary between the grille and headlamp rows.
        // Split coordinates are evaluated in the *same* longitudinal die
        // for both sides of the join, including the grille's raised corners.
        static double R8Split(double U)
        {
            return .864-.176*Sat((FMath::Abs(U)-.399)/.195);
        }
        enum class EBand { Straight, Below, Above };
        void Zone(bool Front,double Left,double Right,Ports Interiors,FColor Paint,double Floor=0.,double Cap=1.,
                  EBand Band=EBand::Straight)
        {
            const bool Ring=Interiors.size() && Interiors.begin()->Type==EPort::TailRing;
            const int32 RadiusSamples=Front&&Interiors.size()>0&&Cap-Floor>.4?27:12;
            const int32 W=Ring?33:Band!=EBand::Straight?FMath::Clamp(int32((Right-Left)*78.)+1,12,93):FMath::Clamp(int32(FMath::Abs(Right-Left)*49.)+1,RadiusSamples,51);
            const int32 H=Ring?6:(Cap-Floor<.4?7:12);
            const auto Param=[&](int K){return .5-.5*FMath::Cos(PI*K/(W-1.));};
            const auto End=[&](double S,double V){return FVector(Front?Skin.Front:Skin.Rear,FMath::Lerp(Left,Right,S),V);};
            const auto Bottom=[&](double S){return Band==EBand::Above?R8Split(FMath::Lerp(Left,Right,S)):Floor;};
            const auto Top=[&](double S){return Band==EBand::Below?R8Split(FMath::Lerp(Left,Right,S)):Cap;};
            if(Interiors.size()==0) {
                Skin.Sheet(M,EPressFace::End,H,W,[&](int J,int K){
                    return End(Param(K),FMath::Lerp(Bottom(Param(K)),Top(Param(K)),J/double(H-1)));
                },Paint);
                return;
            }
            const FPort* Last=nullptr;
            for(const FPort& P:Interiors)
            {
                Skin.Sheet(M,EPressFace::End,H,W,[&](int J,int K){
                    const double S=Param(K);
                    const double Low=Last?Bounds(*Last,S).Y:Bottom(S);
                    const double High=Bounds(P,S).X;
                    return End(S,FMath::Lerp(Low,High,J/double(H-1)));
                },Paint);
                Cut(Front,Left,Right,P,W);
                Last=&P;
            }
            Skin.Sheet(M,EPressFace::End,H,W,[&](int J,int K){
                const double S=Param(K);
                return End(S,FMath::Lerp(Bounds(*Last,S).Y,Top(S),J/double(H-1)));
            },Paint);
        }

        void Cut(bool Front,double Left,double Right,FPort P,int32 Steps)
        {
            const double Dir=Front?1.:-1.;
            const double Mid=.5*(Left+Right);
            const auto Pnt=[&](double Q,double T,double D,double Inlay=1.){
                const FVector2D B=Bounds(P,Q);
                const double U=FMath::Lerp(Left,Right,Q);
                const double V=FMath::Lerp(B.X,B.Y,T);
                return Skin.Face(Front,FMath::Lerp(Mid,U,Inlay),FMath::Lerp(.5*(P.Low+P.High),V,Inlay),D);
            };
            const bool Head=P.Type==EPort::MainLamp||P.Type==EPort::BladeLamp;
            const bool DRL=P.Type==EPort::RunningCells;
            const bool Tail=P.Type==EPort::TailStrip || P.Type==EPort::TailRing;
            const bool Twin=P.Type==EPort::GtrTailpipes;
            const bool Outlet=P.Type==EPort::R8Tailpipe||Twin;
            const bool License=P.Type==EPort::Plate;
            const bool Honey=P.Type==EPort::Frame||P.Type==EPort::Cooler||P.Type==EPort::Curtain;
            const double Depth=Head?(Skin.R8()?8.6:8.95):Tail?4.55:DRL?3.76:Outlet?11.75:License?2.48:
                P.Type==EPort::Vent&&Skin.R8()?4.66:P.Type==EPort::Curtain?5.72:17.7;
            const int32 Edge=2*Steps;
            M.Patch(5,Edge,[&](int J,int K){
                // Start from the two curve segments sampled by the outer
                // skin. Using its exact edge avoids teeth along the lens.
                const double A=(Dir>0.?1.:-1.)*K;
                const int32 K0=(int32(A)+Edge)%Edge;
                const bool Top=K0>=Edge/2;
                const int D0=Top?(Edge-1-K0):K0;
                const double T=.5-.5*FMath::Cos(PI*D0/(Edge*.5-1.));
                constexpr double Ratio[]={1.,.998,.968,.875,.847};
                constexpr double Step[]={0.,.057,.115,.40,1.};
                return Pnt(T,Top?1.:0.,Depth*Step[J],Ratio[J]);
            },Outlet?Satin:Seal,true);
            // Discrete openings are cavities, not dark decals. Back panels
            // are at their real depth; reflective hardware can sit in front.
            const auto Fill=[&](FMesh& Into,double D,double Scale,FColor Tone){
                Into.Patch(7,Steps,[&](int J,int K){
                    const double Q=.5-.5*FMath::Cos(PI*(Front?K:Steps-1-K)/(Steps-1.));
                    const double Crown=(Head||Tail)&&D<.6?.47*4.*Q*(1.-Q)*4.*(J/6.)*(1.-J/6.):0.;
                    return Pnt(Q,J/6.,D-Crown,Scale);
                },Tone);
            };
            Fill(M,Depth, .847,License?Lower:(Outlet?Black:Inlet));
            if(Head)
            {
                const int32 Cells=Skin.R8()?2:4;
                for(int K=0;K<Cells;++K)
                {
                    const double Outer=(Skin.R8()?.407:.19)+K*(Skin.R8()?.346:.205);
                    const double Q=Mid>0.?Outer:1.-Outer;
                    const bool Primary=Skin.R8()?K==1:K==0||K==Cells-1;
                    const FVector C=Pnt(Q,Primary?.51:.46,Skin.R8()?3.7:4.45,.90);
                    const FVector A=(X*Dir+Y*(Mid*.49)+Z*(Skin.R8()?.21:.34)).GetSafeNormal();
                    Lamps.Projector(M,C,A,Skin.R8()?(Primary?2.69:1.76):(Primary?2.32:1.25));
                    const double Side=FMath::Sign(Mid);
                    M.Line(C-Z*2.6-Y*(Side*2.7),C-Z*1.45+Y*(Side*2.32),Dir*X,.29,Chrome);
                }
                // Audi's hard contour and Nissan's swept upper light blade
                // are structural light guides under the external cover.
                if(Skin.R8())
                {
                    // A cold, passive light guide across the upper edge turns
                    // down at the OUTER end, beside the large projector.
                    // These are silver-backed passive light guides; the
                    // headlight does not become a daytime point source.
                    const auto Blade=[&](double U,double V,double D){
                        return Pnt(Mid>0.?U:1.-U,V,D,.949);
                    };
                    const auto GuideEdge=[&](double U){
                        return .821+.052*Ease((U-.122)/.326);
                    };
                    for(int K=0;K<32;++K)
                    {
                        const double A=.081+.86*K/32.,B=.081+.86*(K+1)/32.;
                        Lamps.Reflectors.Line(Blade(A,GuideEdge(A)-.037,1.90),Blade(B,GuideEdge(B)-.037,1.90),X,1.04,Satin);
                        M.Line(Blade(A,GuideEdge(A)+.024,1.72),Blade(B,GuideEdge(B)+.024,1.72),X,.639,LampWhite);
                    }
                    for(int K=0;K<9;++K)
                    {
                        const double A=K/9.,B=(K+1)/9.;
                        const auto Pt=[&](double T){return Blade(.941-.020*T,.897-.624*T,1.72+.11*T);};
                        M.Line(Pt(A),Pt(B),X,.617,LampWhite);
                    }
                    for(int K=0;K<13;++K)
                    {
                        const double U=.288+.036*K;
                        Lamps.Reflectors.Line(Blade(U,.371,2.11),Blade(U+.018,.62,2.45),X,.32,Satin);
                    }
                }
                else
                {
                    // A sloped chrome shelf sweeps over, and a return curls
                    // beneath, the projectors under the cover, not a decal.
                    const auto Blade=[&](double T,double V,double D){
                        return Pnt(Mid>0.?T:1.-T,V,D,.95);
                    };
                    M.Patch(4,27,[&](int J,int K){
                        const double T=.076+.855*K/26.;
                        const double H=.177-.058*T;
                        return Blade(T,.69+H*J/3.,2.17+.96*Sq(1.-J/3.));
                    },Chrome);
                    M.Patch(3,25,[&](int J,int K){
                        const double T=.10+.816*K/24.;
                        return Blade(T,.185+.055*J+.101*Sq(T),1.92+.37*J);
                    },Satin);
                    for(int K=0;K<28;++K) {
                        const double T=.093+.817*K/28.;
                        M.Line(Blade(T,.881-.074*T,1.92),Blade(T+.02915,.879-.074*T,1.92),X,.73,LampWhite);
                    }
                }
                Fill(Lamps.Polycarbonate,.39,.977,Ice);
                return;
            }
            if(DRL) {
                for(int J=0;J<2;++J) for(int K=0;K<3;++K)
                {
                    const double S=.24+.26*K+.068*(J-.5);
                    const FVector C=Pnt(S,.32+.38*J,1.56,.92);
                    M.Loft({{C.X-.98,.93,C.Z-.51,C.Z+.51,C.Y},
                        {C.X-.39,1.73,C.Z-.57,C.Z+.56,C.Y},{C.X,1.72,C.Z-.41,C.Z+.40,C.Y}},LampWhite,.64,12);
                }
                Fill(Lamps.Polycarbonate,.33,.97,Ice);
                return;
            }
            if(P.Type==EPort::TailStrip)
            {
                const auto Bar=[&](FMesh& Mesh,FColor Tone,double D){
                    for(int I=0;I<40;++I) {
                        const double A=.038+.924*I/40.,B=.038+.924*(I+1)/40.;
                        Mesh.Line(Pnt(A,.62,D,.88),Pnt(B,.62,D,.88),-X,.84,Tone);
                        if(I%4==0 && I>0) Mesh.Line(Pnt(B,.59,D,.87),Pnt(B,.28,D+.15,.87),-X,.42,Tone);
                    }
                };
                Bar(M,RedOff,1.65);Bar(Stop,BrightRed,1.44);
                for(int I=0;I<9;++I) {
                    const double S=.15+.08*I;
                    M.Line(Pnt(S,.25,2.55,.86),Pnt(S+.045,.31,2.55,.86),-X,.54,I<4?DarkRed:Satin);
                }
                Fill(Lamps.Garnet,.30,.985,FColor(90,28,39,62));
                return;
            }
            if(P.Type==EPort::TailRing)
            {
                // Scale both axes in the bore. The inner and outer 2024 R35
                // lenses have different diameter and slightly different axes.
                constexpr int32 N=64;
                const auto PortCurve=[&](int K,double R,double D){
                    const double A=2.*PI*K/N;
                    const double U=Mid+.5*(Right-Left)*R*FMath::Cos(A);
                    const double V=.5*(P.Low+P.High)+.5*(P.High-P.Low)*R*FMath::Sin(A);
                    return Skin.Face(false,U,V,D);
                };
                const auto Ring=[&](FMesh& Out,double D,FColor Tone){
                    Out.Patch(4,N,[&](int J,int K){
                        const double R[]={.904,.865,.795,.754},Z0[]={-.12,0.,.02,.23};
                        return PortCurve(-K,R[J],D+Z0[J]);
                    },Tone,true);
                };
                // The distinct inner return and clear centre matter more
                // than increasing emission. Draw the concentric hardware
                // on the same metric land as the circular aperture and lens.
                M.Patch(4,N,[&](int J,int K){
                    const double R[]={.999,.984,.954,.913},D[]={.014,-.042,.03,.66};
                    return PortCurve(-K,R[J],D[J]);
                },Seal,true);
                M.Patch(4,N,[&](int J,int K){
                    const double R[]={.754,.718,.634,.298},D[]={1.55,1.66,1.78,2.26};
                    return PortCurve(-K,R[J],D[J]);
                },DarkRed,true);
                M.Patch(3,32,[&](int J,int K){
                    return PortCurve(-2*K,.299-.052*J,2.24-.22*J);
                },Satin,true);
                M.Patch(3,32,[&](int J,int K){
                    return PortCurve(-2*K,.196-.091*J,1.8-.115*J);
                },Lower,true);
                // Individual sidelight facets, not a flat solid circle.
                for(int I=0;I<32;++I)
                {
                    M.Line(PortCurve(2*I,.632,1.717),PortCurve(2*I,.729,1.573),-X,.158,RedOff);
                }
                Ring(M,1.16,RedOff); Ring(Stop,.99,BrightRed);
                for(int K=0;K<20;++K)
                {
                    const double A=2.*PI*K/20.;
                    const double Q=.50+.24*FMath::Cos(A);
                    const double V=.5+.27*FMath::Sin(A);
                    if(FMath::Sin(A)<.21)
                        M.Line(Pnt(Q,V,2.4,.85),Pnt(Q+.025,V+.040,2.38,.85),-X,.37,
                            K%3==0?Satin:DarkRed);
                }
                Lamps.Garnet.Patch(5,N,[&](int J,int K){
                    const double R=.987-.161*J;
                    return PortCurve(-K,R,.23-.39*(1.-R*R));
                },FColor(108,41,52,58),true);
                Lamps.Polycarbonate.Patch(3,32,[&](int J,int K){
                    return PortCurve(-2*K,.343-.168*J,-.116-.019*J);
                },Ice,true);
                return;
            }
            if(Outlet)
            {
                const int32 N=Twin?2:1;
                for(int I=0;I<N;++I)
                {
                    const FVector C=Pnt(N==1?.50:.28+.44*I,.46,4.51,.934);
                    const double Ry=Twin?6.0:11.8,Rz=Twin?5.38:7.2;
                    const auto Rim=[&](double H,double D,int K){
                        const double A=2.*PI*K/64.;
                        const double E=Twin?.95:.80;
                        return C+FVector(-D,-Ry*H*FMesh::Round(FMath::Cos(A),E),Rz*H*FMesh::Round(FMath::Sin(A),E));
                    };
                    Lamps.Reflectors.Patch(8,64,[&](int J,int K){
                        const double R[]={1.075,1.016,.994,.973,.883,.827,.812,.793};
                        const double Z0[]={-1.58,-.39,.0,.53,.69,.4,-.22,-5.4};
                        return Rim(R[J],Z0[J],K);
                    },Satin,true);
                    M.Patch(5,64,[&](int J,int K){return Rim(.80-.04*J,-4.13-J*.72,K);},Black,true);
                    M.Oval(C+X*7.83,{.28,Ry*.65,Rz*.65},Inlet,28);
                }
                return;
            }
            if(License)
            {
                // Trapezoidal well above the black valance. Use a shorter
                // isolator than the mouth to leave a visible painted return.
                const FVector C=Pnt(.5,.495,1.37,.94);
                // One small, shape-matched plate bed, not a cube attached
                // above the rear lights. The neutral RaceSpectator number is
                // marked on its face by the common registration renderer.
                M.Loft({{C.X-1.24,15.5,C.Z-6.0,C.Z+6.,0.},{C.X-.71,16.55,C.Z-6.56,C.Z+6.56,0.},
                    {C.X+.67,16.8,C.Z-6.70,C.Z+6.70,0.}},Bright,.42,30);
                Plate=C-X*1.32;
                return;
            }

            if(Honey || (!Skin.R8()&&P.Type==EPort::Diffuser))
            {
                // Project a constant-pitch hex core into each mouth, clipping
                // real cells to the hard perimeter. Mapping the vertical pitch
                // to local port height used to collapse whole rows at the tip.
                const bool Small=P.Type!=EPort::Frame;
                const double Pitch=Small?3.96:5.30;
                const double Rx=Pitch*.5/84.65,Ry=Pitch*.57735/(Front?46.2:70.9);
                const double DepthOfCore=P.Type==EPort::Curtain?1.91:3.07;
                const double Inset=P.Type==EPort::Curtain?.894:.944;
                const int HalfCount=int((Right-Left)/(4.*Rx))+2;
                const double Center=.5*(P.High+P.Low);
                for(int Row=-6;Row<=6;++Row) for(int Col=-HalfCount;Col<=HalfCount;++Col)
                {
                    const double U=Mid+(2.*Col+(Row&1))*Rx,V=Center+Row*1.5*Ry;
                    const auto Node=[&](int I){
                        const double A=PI/2.+I*PI/3.;
                        return FVector(U+2.*Rx*.57735*FMath::Cos(A),V+Ry*FMath::Sin(A),0.);
                    };
                    const auto Inside=[&](FVector Point){
                        const double T=.5+(Point.X-Mid)/((Right-Left)*Inset);
                        if(T<0.||T>1.) return false;
                        const auto B=Bounds(P,T);
                        const double H=Center+(Point.Y-Center)/Inset;
                        return H>=B.X && H<=B.Y;
                    };
                    for(int J=0;J<3;++J)
                    {
                        FVector A=Node(J),B=Node(J+1);
                        const bool InA=Inside(A),InB=Inside(B);
                        if(!InA&&!InB) continue;
                        if(InA!=InB)
                        {
                            FVector C=InA?A:B,Outside=InA?B:A;
                            for(int L=0;L<7;++L)
                            {
                                const FVector T=(C+Outside)*.5;
                                if(Inside(T)) C=T;
                                else Outside=T;
                            }
                            if(InA) B=C;
                            else A=C;
                        }
                        if((A-B).SizeSquared()<.000008) continue;
                        M.Line(Skin.Face(Front,A.X,A.Y,DepthOfCore),Skin.Face(Front,B.X,B.Y,DepthOfCore),
                            Dir*X,Small?.288:.393,FColor(47,52,56,120));
                    }
                }
                return;
            }
            if(P.Type==EPort::Mesh)
            {
                // Each diagonal used to be drawn twice with gaps at the
                // intersections. Tile each edge once on a shared hex pitch.
                const int32 NX=FMath::Max(3,int32(FMath::Abs(Right-Left)*23.));
                const int32 NY=(P.High-P.Low>.36)?9:5;
                for(int32 J=0;J<NY;++J) for(int32 K=0;K<NX;++K)
                {
                    const double U=(K+.50+.5*(J&1))/NX,V=(J+.58)/(NY+.16);
                    if(U>.973||U<.027) continue;
                    const double A=.57735027/NX,B=.66666667/(NY+.16);
                    const auto At=[&](int H){
                        const double Angle=H*PI/3.+PI*.5;
                        return Pnt(U+A*FMath::Cos(Angle),Sat(V+B*FMath::Sin(Angle)),4.38,.897);
                    };
                    for(int H=0;H<3;++H) M.Line(At(H),At(H+1),Dir*X,Skin.R8()?.38:.32,Net);
                }
            }
            else if(P.Type==EPort::Diffuser || P.Type==EPort::Vent)
            {
                const int Count=P.Type==EPort::Vent?10:12;
                for(int K=0;K<Count;++K)
                {
                    const double U=.07+.86*K/(Count-1.);
                    const FVector A=Pnt(U,.205,5.70,.91),B=Pnt(U,.81,8.0,.92);
                    M.Rod(A,B,P.Type==EPort::Vent?.44:.51,Lower,8,.65);
                }
            }
        }

        void R8Front(FColor Paint)
        {
            // Front elevation measured against Audi 4S Coupe (until
            // 2024): grille shoulder at 34 cm, widest corner at 49 cm,
            // lamps sweeping from 40 to 83 cm either side of centre.
            Zone(true,-.585,.585,{{EPort::Frame,.178,.847,0.,2.}},Paint,0.,1.,EBand::Below);
            Zone(true,-.117,.117,{{EPort::Vent,.881,.916,0.,5.2}},Paint,0.,1.,EBand::Above);
            for(double S:{-1.,1.})
            {
                const auto R=[&](double L,double R0,Ports P,EBand Band){
                    Zone(true,S>0.?L:-R0,S>0.?R0:-L,P,Paint,0.,1.,Band);
                };
                R(.117,.134,{},EBand::Above);
                R(.134,.361,{{EPort::Vent,.878,.916,-S*.004,4.7}},EBand::Above);
                R(.361,.475,{},EBand::Above);
                R(.475,.988,{{EPort::BladeLamp,.701,.975,S*.01,2.}},EBand::Above);
                R(.988,1.,{},EBand::Above);
                R(.585,.621,{},EBand::Below);
                R(.621,.967,{{EPort::Cooler,.214,.639,S*.01,2.}},EBand::Below);
                R(.967,.970,{},EBand::Below);
                R(.970,.998,{{EPort::Curtain,.115,.442,S*.01,2.}},EBand::Below);
                R(.998,1.,{},EBand::Below);
                // The thin satin splitter follows the rolled front hem and
                // sweeps back under each cheek, with a return into the sill.
                M.Patch(5,64,[&](int J,int K){
                    const double U=(S>0.?K:63-K)/63.;
                    const double Bevel[]={.0,.009,.020,.043,.051}, D[]={-.073,-.583,-.781,-.575,-.053};
                    return Skin.Face(true,S*U,.055+.040*Ease((U-.474)/.105)+
                        .089*Ease((U-.876)/.098)+Bevel[J],D[J]);
                },Satin);
            }
        }
        void GtrFront(FColor Paint)
        {
            Zone(true,-.618,.618,{{EPort::Mesh,.053,.495,0.,9.6},{EPort::Mesh,.673,.869,0.,6.9,.012,.021}},Paint);
            for(double S:{-1.,1.}) {
                const auto R=[&](double L,double R0,Ports P){Zone(true,S>0.?L:-R0,S>0.?R0:-L,P,Paint);};
                R(.618,.645,{});
                R(.645,.988,{{EPort::Vent,.062,.213,-S*.021,4.5},{EPort::RunningCells,.342,.465,-S*.016,4.9},
                    {EPort::MainLamp,.638,.904,S*.092,2.62,.019,.04}});
                R(.988,1.,{});
                M.Patch(6,20,[&](int J,int K){
                    const double T=(S>0.?K:19-K)/19.,W=.011+.019*Ease(T);
                    const double Q=157.+21.2*T;
                    return Skin.Deck(Q,S*(.403+.032*T+W*(J/2.5-1.)))+Z*.16;
                },Seal);
                for(int K=0;K<4;++K) {
                    const double Q=163.+K*3.43, V=.417+.004*K;
                    M.Line(Skin.Deck(Q,S*(V-.016))+Z*.184,Skin.Deck(Q,S*(V+.016))+Z*.184,Z,.31,Net);
                }
            }
        }
        void R8Rear(FColor Paint)
        {
            constexpr double Upper=.755,LowerEdge=.389;
            Zone(false,-.979,.979,{{EPort::Mesh,.398,.733,0.,8.9}},Paint,LowerEdge,Upper);
            Zone(false,-1.,-.979,{},Paint,LowerEdge,Upper);
            Zone(false,.979,1.,{},Paint,LowerEdge,Upper);
            const FVector C=Skin.Face(false,0.,.57,4.08);
            M.Loft({{C.X-.69,15.9,C.Z-6.41,C.Z+6.41,0.},{C.X-.21,17.25,C.Z-7.05,C.Z+7.05,0.},
                {C.X+.54,17.29,C.Z-7.12,C.Z+7.12,0.}},Bright,.39,32);
            Plate=C-X*.745;
            const auto Strip=[&](FMesh& Out,double Width,double Half,double Depth,FColor Tone){
                Out.Patch(3,31,[&](int J,int K) {
                    return Skin.Face(false,Width*(K/15.-1.),.932+Half*(J-1),-Depth);
                },Tone);
            };
            Strip(M,.223,.022,.156,Seal);
            Strip(M,.206,.014,.204,RedOff);
            Strip(Stop,.202,.012,.236,BrightRed);
            Zone(false,-.291,.291,{{EPort::Diffuser,.034,.311,0.,7.1}},Carbon,0.,LowerEdge);
            Zone(false,-.274,.274,{},Paint,Upper,1.);
            for(double S:{-1.,1.}) {
                const auto R=[&](double L,double R0,Ports P,FColor Tone,double A,double B){Zone(false,S>0.?L:-R0,S>0.?R0:-L,P,Tone,A,B);};
                R(.274,.980,{{EPort::TailStrip,.790,.973,-S*.017,7.45}},Paint,Upper,1.);
                R(.980,1.,{},Paint,Upper,1.);
                R(.291,.598,{},Carbon,0.,LowerEdge);
                R(.598,.967,{{EPort::R8Tailpipe,.04,.354,S*.026,4.6}},Carbon,0.,LowerEdge);
                R(.967,1.,{},Paint,0.,LowerEdge);
            }
        }
        void GtrRear(FColor Paint)
        {
            Zone(false,-.501,.501,{{EPort::Diffuser,.047,.288,0.,6.2}},Carbon,0.,.363);
            constexpr double Belt=.619;
            Zone(false,-.247,.247,{{EPort::Plate,.376,.602,0.,5.1}},Paint,.363,Belt);
            Zone(false,-.247,.247,{},Paint,Belt,1.);
            for(double S:{-1.,1.}) {
                const auto R=[&](double L,double R0,Ports P,double A,double B){Zone(false,S>0.?L:-R0,S>0.?R0:-L,P,Paint,A,B);};
                // The flush peak of the bumper divides the tail lamps and
                // lower valance without filling over the four tailpipes.
                Zone(false,S>0.?.501:-.546,S>0.?.546:-.501,{},Carbon,0.,.363);
                R(.247,.546,{},.363,Belt);
                Zone(false,S>0.?.546:-.973,S>0.?.973:-.546,{{EPort::GtrTailpipes,.032,.327,S*.021,5.8}},Carbon,0.,.363);
                R(.546,.973,{},.363,Belt);
                R(.973,1.,{},0.,Belt);
                // Circular bores are dimensioned together with the lens
                // land in FCoachSkin: 85 cm per lateral unit, 70.9 vertically.
                const auto Ring=[&](double Centre,double Radius,double Height){
                    const double V=(Height-24.)/70.9,H=Radius/70.9;
                    R((Centre-Radius)/85.,(Centre+Radius)/85.,{{EPort::TailRing,V-H,V+H,0.,2.}},Belt,1.);
                };
                R(.247,33.75/85.,{},Belt,1.);
                Ring(42.1,8.35,77.15);
                R(50.45/85.,52.90/85.,{},Belt,1.);
                Ring(63.4,10.5,78.64);
                R(73.9/85.,1.,{},Belt,1.);
                // The compound rear quarter returns into the bumper skin
                // under a narrow panel seam; not a cut across the actual ring.
                for(int I=0;I<26;++I)
                {
                    const auto A=[&](double T){
                        return Skin.Side(-179.-46.1*T,.478+.078*Ease(T),S)-Y*(S*.015)+Y*(S*.085);
                    };
                    M.Line(A(I/26.),A((I+1)/26.),S*Y,.117,Seal);
                }
                // Follow the crease under both circular lamps and around
                // the plate recess; keep the outer ring unobstructed.
                const auto Line=[&](double T){
                    const double U=.252+.736*T;
                    return Skin.Face(false,S*U,.382-.028*Ease((T-.465)/.164)+.046*Ease((T-.55)/.136),-.102);
                };
                for(int I=0;I<40;++I) M.Line(Line(I/40.),Line((I+1)/40.),-X,.292,Seal);
                for(int I=0;I<25;++I) {
                    const auto At=[&](int J){return Skin.Face(false,S*J*.0158,.800-.009*Sq(J/25.),-.083);};
                    M.Line(At(I),At(I+1),-X,.331,Seal);
                }
            }
        }
    };

    inline void MirrorPods(const FCoachSkin& S0,FMesh& M,FColor Paint)
    {
        const bool R8=S0.R8();
        for(double S:{-1.,1.})
        {
            const double Q=R8?66.:70.;
            const auto A=S0.Deck(Q,S*.946);
            const FVector C=A+FVector(-4.2,S*(R8?6.65:8.8),R8?8.5:9.3);
            M.Loft({{A.X-5.6,1.75,A.Z-3.21,A.Z+2.61,A.Y},
                {A.X-1.15,3.46,A.Z-3.62,A.Z+3.61,A.Y},{A.X+6.15,1.96,A.Z-2.11,A.Z+1.76,A.Y}},Seal,.62,19);
            M.Rod(A-Y*S*.31,C+FVector(1.34,-S*5.9,-3.11),2.20,Seal,18,.78);
            constexpr int32 N=60;
            const auto Ring=[&](int I,double Ru,double D){
                const double T=S*2.*PI*I/N;
                const double U=FMesh::Round(FMath::Cos(T),R8?.73:.62)*Ru;
                const double V=FMesh::Round(FMath::Sin(T),R8?.76:.68)*Ru;
                return C+FVector(D-U*2.72,S*(R8?9.6:10.05)*U,(R8?4.98:5.47)*(V*(1.-.14*Sq((U+1.)*.5))+.15*U));
            };
            const int32 Hull=M.P.Num();
            M.Patch(8,N,[&](int J,int K){
                const double R[]={.92,.995,1.,.969,.79,.60,.3,.05},
                    X0[]={-3.58,-2.64,-.96,1.37,3.66,5.02,5.83,6.15};
                return Ring(K,R[J],X0[J]);
            },R8?Satin:Paint,true);
            // Close the skin on its own bound edge rather than covering
            // the opening with a separate speck visible in the mirror.
            const int32 End=M.P.Num();
            M.Vertex(C+X*6.176,X,R8?Satin:Paint);
            for(int K=0;K<N;++K) M.Tri(End,Hull+7*N+K,Hull+7*N+(K+1)%N);
            M.Patch(5,N,[&](int J,int K){
                const double R[]={.92,.916,.868,.831,.804},X0[]={-3.58,-3.93,-4.08,-3.98,-3.63};
                return Ring(-K,R[J],X0[J]);
            },Seal,true);
            const int32 First=M.P.Num();
            M.Patch(6,N,[&](int J,int K){
                const double R=.804*(1.-J/6.);
                return Ring(-K,R,-3.87+.24*Sq(R/.804));
            },FColor(91,112,125,118),true);
            const int32 Pole=M.P.Num();
            M.Vertex(C-X*3.87,(-X-Y*(S*.27)).GetSafeNormal(),FColor(91,112,125,118));
            for(int K=0;K<N;++K) M.Tri(Pole,First+5*N+K,First+5*N+(K+1)%N);
        }
    }

    inline void TailWingAndFloor(const FCoachSkin& Skin,FMesh& M,FMesh& Stop,FColor Paint)
    {
        const bool R8=Skin.R8();
        const double X0=R8?-191.:-212.2,Half=R8?68.3:76.3,Z0=R8?93.1:108.7;
        const double Feet=R8?44.:67.7;
        for(double S:{-1.,1.})
        {
            if(!R8)
            {
                // The Premium wing grows out of a broad curved plinth
                // on each quarter, not two narrow racing struts.
                M.Skin(12,32,[&](int J,double C){
                    const double T=J/11.,Out=Ease(T);
                    const double Chord=10.78-3.62*Bell((T-.59)/.30);
                    const double X0P=X0+7.54-8.31*Out+Chord*FMesh::Round(FMath::Cos(C),.70);
                    const double Width=7.8-4.24*Bell((T-.58)/.34);
                    const double Y0=S*(Feet-4.16+4.16*Out)+Width*FMesh::Round(FMath::Sin(C),.71);
                    const FVector Seat=Skin.Deck(X0P,Y0/Skin.Station(X0P).W);
                    return FVector(X0P,Y0,FMath::Lerp(Seat.Z-1.02,
                        Z0+.11-1.74*FMath::Cos(C)+1.55*Sq(Y0/Half),T));
                },Paint);
                continue;
            }
            const auto A=Skin.Deck(X0+7.6,S*(Feet/Skin.Station(X0+7.6).W));
            const FVector B(X0-2.81,S*Feet,Z0-.78);
            M.Skin(6,24,[&](int J,double C){
                const double T=J/5.;
                const FVector P=FMath::Lerp(A-Z*.37,B,T);
                return P+FVector(3.72*FMath::Cos(C)*(1.-.42*T),1.53*FMath::Sin(C)*(1.-.20*T),0.);
            },R8?Carbon:Paint);
        }
        M.Skin(51,38,[&](int J,double A) {
            const double S=-1.+2.*J/50.;
            const double Chord=(R8?9.8:12.6)*(1.-.15*FMath::Pow(FMath::Abs(S),3.));
            return FVector(X0+(R8?2.28:-2.95)*S*S+Chord*FMath::Cos(A),Half*S,
                Z0+(R8?.98-.83*Sq(S):1.90-.39*Sq(S))*FMath::Sin(A)-1.84*FMath::Cos(A)+(R8?1.65:1.55)*Sq(S));
        },R8?Carbon:Paint);
        if(!R8)
        {
            const FVector A(X0-12.63,-20.3,Z0+1.74),B(X0-12.63,20.3,Z0+1.74);
            M.Line(A,B,-X,1.21,Seal);
            M.Line(A-X*.048,B-X*.048,-X,.71,RedOff);
            Stop.Line(A-X*.095,B-X*.095,-X,.69,BrightRed);
        }
        // Undertray starts under the vehicle and returns into the bumper.
        // Individually shaped strakes fade out into the rake, not a shelf.
        M.Skin(40,16,[&](int32 J,double A){
            const double U=-1.+2.*J/39.;
            return FVector(Skin.Rear+19.8+23.9*FMath::Cos(A)+5.2*Sq(U),U*(R8?71.5:74.8),
                16.5-4.9*FMath::Cos(A)+.82*FMath::Sin(A)+3.3*Sq(U));
        },Carbon);
        for(double U:{-.63,-.31,.31,.63})
        {
            const double Y0=U*(R8?67.:68.);
            M.Patch(5,24,[&](int J,int K){
                const double T=K/23.,V=J/4.;
                return FVector(FMath::Lerp(Skin.Rear-.83*Skin.P.RearExt,Skin.Rear+20.7,T),
                    Y0+(V-.5)*1.28+1.32*Sq(T)*U,
                    FMath::Lerp(11.04+4.15*Sq(T),17.8+3.44*Sq(T),V)+2.24*Sq(U));
            },Carbon);
        }
    }
}
