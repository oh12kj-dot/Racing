#pragma once

// Included inside RoadArt after RoadProductionDetail.h. Original badge-free
// Japanese FL5 and ZN8 geometry, axle midpoint origin, measurements in cm.
constexpr FShape CivicGr86Dimensions[]={
    {136.75,230.67,231.292,95.08,140.48,32.08,32.08, 94.,180.,29.,106.,63.,BodyBuck::Civic},
    {128.75,209.996,220.65,89.12,128.0,31.46,31.46, 77.,152.,15.,84.,56.,BodyBuck::EightSix}
};

struct FCivicGr86Coach
{
    const bool Civic;
    const FShape& D;
    const FColor Paint;
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos=FVector::ZeroVector;
    explicit FCivicGr86Coach(bool bCivic,FColor Tint)
        :Civic(bCivic),D(CivicGr86Dimensions[bCivic?0:1]),Paint(Tint) {}

    FVector Skin(double Q,double U,double V=1.) const
    {
        DressCorner(D,Civic?5:6,Q,U,V);
        const double A=FMath::Abs(Q),B=FMath::Abs(U);
        const bool Front=Q>0.;
        const double E=Front?D.Nose:D.Tail;
        const double Run=E-D.Axle-35.;
        const double Travel=Sat((A-D.Axle-35.)/Run);
        const double Over=Ease(Travel);
        // The former front/rear branch moved the rocker by 4.5 mm at Q=0.
        // With normals from the forming tangents this read as a vertical
        // dent on both doors. Blend heights as well as lateral displacement.
        const double Ahead=Ease((Q+61.)/122.);
        const double Arch=Bell((Q-D.Axle)/(Civic?51.:48.))+
                          Bell((Q+D.Axle)/(Civic?51.:48.));
        // Match the long pressed shoulder, not separate recessed rectangles
        // on individual doors. A single shallow lengthwise falloff avoids
        // bright vertical bars where the side relief used to switch in/out.
        const double Aero=Bell(Q/(Civic?111.:95.));
        const BodyBuck::FSection Loft=D.Sections.At(Q);
        const double ShoulderRadius=Front?(Civic?.218:.224):(Civic?.17:.19);
        const double Crown=Loft.Ridge*Bell((B-(Civic?.791:.764))/ShoulderRadius)
            -(Civic?6.32:5.52)*Sq(Sq(B))+(Civic?1.22:1.79)*Bell(B/.465)
            *Bell((Q-136.)/65.)*Ease((E-Q)/43.);
        // The ZN8 shoulder curls up into the short ducktail, whereas the
        // FL5 starts its long, chamfered hatch fall under the wing feet.
        const double TailRolloff=Front?0.:Civic ? 1.63*Bell((Q+212.)/16.)*(1.-Sq(B)) :
            (5.91*Bell((Q+215.2)/12.9)+2.42*Bell((Q+194.)/18.))*(1.-.87*Sq(B));
        const double Crease=Civic
            ? 1.28*Bell((V-.844+.033*Ease((Q+98.)/204.))/.056)*Aero
                +1.16*Bell((V-.171-.070*Ease((-Q-26.)/72.))/.074)*Aero
                -1.14*Bell((V-.419)/.28)*Aero
            : -1.49*Bell((V-.469+.061*Ease((Q+91.)/174.))/.236)*Aero
                +2.33*Bell((V-.151-.164*Ease((-Q-14.)/66.))/.078)*Aero
                -.64*Bell((Q-75.)/25.)*Bell((V-.645)/.32);
        // A flat belt under the Civic rear door kicks up only at the fixed
        // triangular quarterlight; the centre of the hatch stays high.
        const double ShoulderFall=(Civic?6.49:2.54)
            *Bell((Q+(Civic?161.:149.))/(Civic?32.:34.))*Ease((B-.52)/.31);
        // On the FL5 the lower rear door rises off the rocker, and the
        // return behind the front wheel catches a second, shorter highlight.
        const double SillRise=Civic?Ease((-Q-51.)/49.):0.;
        const double Flute=Civic?Ease((V-.08)/.12)*Ease((.58-V)/.13):0.;
        const double OuterReturn=Civic?
            (1.94*Bell((V-.073-.116*SillRise)/.069)-1.28*Bell((V-.043)/.042))*SillRise
            +Flute*(1.45*Bell((Q-96.-8.9*V)/4.52)-2.08*Bell((Q-87.1-13.9*V)/3.58)):0.;
        const double Y0=Loft.Span+OuterReturn
            -(Civic?6.9:6.3)*Sq(1.-V)-(Civic?2.7:4.1)*Sq(Sq(V))+Crease +
            1.14*Arch*Bell((V-.63)/.18);
        // The old smoothstep x return could turn back on itself between
        // the arch and the nose on the 86. Bound the draw and its slope;
        // retain the original vertical taper and the final fascia position.
        const double Advance=1.028*Travel*Travel/(Travel+.028);
        const double Roll=(Civic?8.2:12.0)*Sq(B)+(Civic?14.9:20.5)*Sq(Sq(B))
            +(Civic?4.5:6.5)*Sq(1.-V)+2.3*Sq(V);
        const double LampSweep=Front?
            (Civic?6.44:11.8)*Ease((B-(Civic?.437:.502))/.412)*Ease((V-.417)/.525):
            (Civic?5.65:7.2)*Bell((B-.86)/.23)*Bell((V-.762)/.269);
        const double FaceNatural=Front
            ? (Civic?2.53:3.67)*Bell((B-.73)/.23)*Bell((V-.48)/.234)
                +(Civic?.69:.84)*Bell((V-.577)/.125)*Bell((B-.801)/.174)
                -(Civic?.88:1.14)*Bell((V-(Civic?.159:.288))/(Civic?.075:.074))
                    *Bell((B-.721)/.104)
            : (Civic?5.3:4.77)*Bell((V-.61)/.21)*Bell(B/.83)
                +(Civic?3.18:3.36)*Bell((V-(Civic?.759:.682))/.041)*Bell(B/.712)
                -(Civic?2.06:2.02)*Bell((V-.457)/.082)*Bell((B-.74)/.189);
        const double Draw=Advance*DrawLimit(Roll+LampSweep+FaceNatural,.867*Run);
        // Longitudinal crease and hood/bumper die meet on the same parametric
        // rails, not panels with different projected positions.
        const double Lower=FMath::Lerp(Civic?12.9:13.3,Civic?12.45:13.0,Ahead);
        // A flat blade on the Civic, a high outer lamp corner on the 86.
        // A Gaussian over the lens midpoint formerly pinched both tips down.
        const double LampHeight=Front?Over*(Civic?3.78:10.83)*Ease((B-.421)/.505):0.;
        const double ApronLift=Front?0.:Over*(Civic?2.92:7.35)*Bell((B-.674)/.185)*Bell((V-.225)/.152);
        const double Height=Loft.Z+Crown+TailRolloff+LampHeight-ShoulderFall;
        const double Z0=FMath::Lerp(Lower,Height,V)+ApronLift;
        const FVector Pt=BodyBuck::JoinGlass({Q+(Front?-Draw:Draw),U*Y0,Z0},
            Civic?7:8,D,Q,U,V,.889,Loft.Z,Height);
        return Front?Pt:LicenseReturn(Pt,D,Civic?5:6,Over);
    }

    double ArchHeight(double R,double A) const
    {
        return R+(R+(Civic?4.24:4.02))*FMath::Sin(A)+(Civic?.58:.78)*Sq(Sq(FMath::Sin(A)));
    }
    void Shell()
    {
        constexpr double Aperture=.889;
        const auto Deck=[&](double Left,double Right,double U,double V,int Rows,int Cols) {
            PressPanel(*this,EPressFace::Deck,Rows,Cols,[&](int J,int K){
                return FVector(FMath::Lerp(Right,Left,J/double(Rows-1)),FMath::Lerp(U,V,K/double(Cols-1)),1.);
            },Paint);
        };
        Deck(-D.Tail,-D.Hatch,-1.,1.,22,43);
        if(Civic)
        {
            // Recessed heat-extractor opening in the bonnet stamping.
            const double L=108.6,R=137.8,W=.259;
            Deck(D.Cowl,L,-1.,1.,21,41); Deck(R,D.Nose,-1.,1.,32,41);
            Deck(L,R,-1.,-W,17,22); Deck(L,R,W,1.,17,22);
            M.Patch(8,27,[&](int J,int K){
                return Skin(FMath::Lerp(L,R,J/7.),W*(K/13.-1.))-Z*(2.18+.38*J/7.);
            },Inlet);
            for(double S:{-1.,1.})
            {
                M.Patch(4,22,[&](int J,int K){
                    const double T=J/3.;
                    return Skin(FMath::Lerp(L,R,K/21.),S*W*(1.-.085*T))-Z*(T*2.46);
                },Carbon);
                M.Patch(4,25,[&](int J,int K){
                    const double T=J/3., U=W*(K/12.-1.);
                    return Skin(S>0.?R-T*.88:L+T*.88,U)-Z*(T*2.46);
                },Black);
            }
            for(int J=0;J<5;++J)
                M.Patch(3,23,[&](int I,int K){
                    const double U=K/11.-1.;
                    return Skin(L+2.+5.45*J+I*.94,.232*U)-Z*(.71+.62*I+.35*Sq(U));
                },Hide);
        }
        else Deck(D.Cowl,D.Nose,-1.,1.,46,51);
        for(double S:{-1.,1.})
        {
            Deck(-D.Hatch,D.Cowl,S>0.?Aperture:-1.,S>0.?1.:-Aperture,71,9);
            // End each arch at hub height; all panels share that row.
            // Sweeping a negative polar angle back through the body or
            // stretching one column from sill to hub folds the skin.
            const auto Rise=[&](double Q,double H) {
                const double Low=Skin(Q,S,0.).Z;
                return FVector2D(Q,Sat((H-Low)/(Skin(Q,S).Z-Low)));
            };
            const auto Side=[&](auto Point,int N,double Hub) {
                const auto At=[&](int K,double H) {
                    const FVector2D V=Point(S>0.?K:N-1-K);
                    return FVector(V.X,S,H<0.?V.Y*(1.+H):FMath::Lerp(V.Y,1.,H));
                };
                if(Hub==0.) {
                    PressPanel(*this,EPressFace::Side,22,N,[&](int J,int K){return At(K,1.-J/21.);},Paint);
                    PressPanel(*this,EPressFace::Side,8,N,[&](int J,int K){return At(K,-J/7.);},Paint);
                    return;
                }
                PressArch(*this,N,[&](int K){return At(K,0.);});
                // Wrap past the tyre sweep and close the inboard wall. The
                // previous short strip let green infield show over the tyre.
                const auto Liner=[&](int K,double T) {
                    const FVector B=At(K,0.);
                    const FVector P=Skin(B.X,S,B.Z);
                    const double Open=Ease(T*3.);
                    return FVector(P.X+(P.X-Hub)*.044*Open,FMath::Lerp(P.Y,43.*S,T),P.Z+2.14*Open);
                };
                M.Patch(7,N,[&](int J,int K){return Liner(K,J/6.);},Inlet);
                M.Patch(3,N,[&](int J,int K){
                    const FVector P=Liner(K,1.);
                    return FVector(P.X,P.Y,FMath::Lerp(P.Z,11.94,J*.50));
                },Inlet);
                for(int Edge:{0,N-1}) M.Patch(7,8,[&](int J,int K) {
                    const double T=Edge?K/7.:1.-K/7.;
                    const FVector V=At(Edge,-T);
                    const FVector P=Skin(V.X,S,V.Z),Top=Liner(Edge,J/6.);
                    return FVector(Top.X,FMath::Lerp(P.Y,43.*S,J/6.),P.Z+
                        (Top.Z-(V.X>0.?D.FrontR:D.RearR))*(1.-T));
                },Inlet);
            };
            double Last=-D.Tail;
            for(int K=0;K<3;++K)
            {
                const bool Rear=K==0;
                const double R=Rear?D.RearR:D.FrontR;
                const double C=Rear?-D.Axle:D.Axle;
                const double Arc=R+(Civic?4.24:4.02);
                const double End=K==2?D.Nose:C-Arc;
                const int SpanCount=Civic && K==1?113:41;
                Side([&](int I){
                    const double Q=FMath::Lerp(Last,End,I/double(SpanCount-1));
                    return Rise(Q,FMath::Lerp(D.RearR,D.FrontR,Ease((Q+52.)/104.)));
                },SpanCount,0.);
                if(K==2) break;
                Side([&](int I){
                    const double T=UE_DOUBLE_PI*I/68.;
                    return Rise(C-Arc*FMath::Cos(T),ArchHeight(R,T));
                },69,C);
                Last=C+Arc;
                for(int I=0;I<68;++I)
                {
                    const double T=UE_DOUBLE_PI*I/68.;
                    const auto Rim=[&](double A) {
                        const double Q=C-Arc*FMath::Cos(A);
                        const double Z0=Skin(Q,S,0.).Z,H=Skin(Q,S).Z-Z0;
                        return Skin(Q,S,Sat((ArchHeight(R,A)-Z0)/H)+.004)+S*Y*.087;
                    };
                    M.Rod(Rim(T),Rim(T+UE_DOUBLE_PI/68.),.23,Paint,6);
                }
            }
            const auto Seam=[&](double A,double B,int N,FColor Tone) {
                M.Patch(2,N,[&](int I,int K){
                    const double H=.104+.88*K/(N-1.);
                    // The trailing door follows the wheel opening, not a
                    // straight segment that crosses the exposed tyre.
                    const double Q=Civic&&B<-120.?
                        -95.5-4.3*Ease((H-.28)/.33)-24.6*Ease((H-.603)/.357):
                        !Civic&&A<0.? -35.1-27.9*Ease((H-.126)/.62)+3.8*Ease((H-.719)/.242):
                        FMath::Lerp(A,B,H);
                    const double X1=Q+.385*I;
                    const double Z1=H+(Civic&&B<-120.?.094*Ease((.396-H)/.292):0.);
                    return Skin(X1,S,Z1)+S*Y*.123;
                },Tone);
            };
            Seam(Civic?82.:60.,Civic?92.:66.,38,Black);
            if(Civic) {
                Seam(-19.9,-24.2,36,Black);
                Seam(-102.,-139.,34,Black);
            } else Seam(-75.,-89.,30,Black);
            const auto Hood=[&](int I) {
                const double T=I/61.;
                const double Q=FMath::Lerp(D.Cowl,D.Nose-3.2,T);
                return Skin(Q,S*(Civic?.752-.117*Ease(T):.697-.236*Ease(T)))+Z*.132;
            };
            for(int I=0;I<61;++I) M.Line(Hood(I),Hood(I+1),Z,.313,Black);
            for(double Q:{Civic?-6.1:-41.,-103.3})
            {
                if(!Civic && Q<-90.) continue;
                const FVector C=Skin(Q,S,Civic?.814:.78);
                M.Loft({{C.X-7.8,1.29,C.Z-1.05,C.Z+1.16,C.Y-.56*S},
                    {C.X-4.9,1.18,C.Z-1.22,C.Z+1.26,C.Y+.16*S},
                    {C.X+5.8,1.21,C.Z-.76,C.Z+1.32,C.Y+.10*S},
                    {C.X+8.6,1.02,C.Z-.63,C.Z+.63,C.Y-.74*S}},Paint,.55,14);
            }
            M.Patch(5,49,[&](int J,int K) {
                const double T=J/4., Q=FMath::Lerp(-D.Axle+36.,D.Axle-35.,K/48.);
                const double Ramp=FMath::Sin(K*UE_DOUBLE_PI/48.);
                return Skin(Q,S,.026+T*.056)+S*Y*(1.22*Ramp*(.33+.67*(1.-T)))-Z*(.6*(1.-T));
            },Civic?Carbon:Black);
            if(Civic)
            {
                M.Patch(8,43,[&](int J,int K) {
                    const double H=K/42.,T=J/7.;
                    const double Q=FMath::Lerp(-99.,-47.,H);
                    return Skin(Q,S,.051+T*(.021+.092*Ease(1.-H)))+S*Y*(.19+.89*Ease(1.-H)*(1.-T));
                },Carbon);
            }
            else
            {
                M.Patch(4,25,[&](int J,int K) {
                    const double T=K/24.;
                    const double Q=85.54-15.21*T+3.88*Bell((T-.128)/.212)+(J/3.-.5)*(4.76-3.13*T);
                    return Skin(Q,S,.818-.643*T)+S*Y*(.19+.42*FMath::Sin(J*UE_DOUBLE_PI/3.));
                },Carbon);
                for(int I=0;I<11;++I)
                {
                    const double T=I/10.;
                    const double Q=85.54-15.21*T+3.88*Bell((T-.128)/.212);
                    const double W=1.9-1.38*T;
                    M.Rod(Skin(Q-W,S,.818-.643*T)+S*Y*.54,
                          Skin(Q+W,S,.818-.643*T)+S*Y*.54,.13,Hide,6);
                }
            }
            MirrorAssembly(M,Civic?1:4,Skin(Civic?57.7:36.9,S,.977),S,Paint);
        }
        M.Loft({{-D.Tail+9.,54.,12.7,16.},{-D.Axle,59.,12.7,17.},{0.,76.,13.2,18.},
            {D.Axle,52.,12.7,16.},{D.Nose-17.,57.,12.9,16.5}},Carbon,.24,16);
    }

    FVector Roof(double Station,double U) const
    {
        const double Q=FMath::Lerp(-D.Crown,D.Brow,Station);
        // Roll both screen headers into the roof before laying out
        // the pillars; use the same corner samples at every junction.
        const double Peak=Civic?.469:.518;
        const double Fall=Station<Peak ? (Civic?4.64:5.3)*Sq((Peak-Station)/Peak)
            : (Civic?6.91:4.7)*Sq((Station-Peak)/(1.-Peak));
        const double Sweep=BodyBuck::GlassFit[Civic?7:8].Header(Station,U);
        const double Roll=(Civic?3.61:4.31)*Sq(U)+(Civic?2.66:3.08)*Sq(Sq(U));
        return {Q+Sweep,U*(D.Eave+(Civic?2.9:3.7)*FMath::Sin(Station*UE_DOUBLE_PI)),
            D.Height-Fall-Roll};
    }
    FVector Glazing(bool Front,double V,double U) const
    {
        const FVector Base=Skin(Front?D.Cowl:-D.Hatch,U*.889);
        const double T=Front?1.:0.;
        return FMath::Lerp(Base,Roof(T,U),V)+Z*BodyBuck::GlassFit[Civic?7:8].Rise(V,T);
    }
    void Canopy()
    {
        M.Patch(27,39,[&](int J,int K){return Roof(1.-J/26.,K/19.-1.);},Paint);
        CabinMirror(M,Glazing(true,.952,0.)-Z*.27,Civic?7:8);
        for(bool Front:{false,true})
        {
            const double W=Front?.964:Civic?.909:.819;
            const double Start=Front?.035:Civic?.054:.066,End=Front?.979:.962;
            const auto Pane=[&](double U,double V){return Glazing(Front,V,U);};
            BodyBuck::LaminatedPane(Glass,24,47,[&](double V,double U){
                return Pane((Front?1.:-1.)*W*U,FMath::Lerp(Start,End,V))-Z*.27;
            });
            for(double S:{-1.,1.})
            {
                M.Patch(22,7,[&](int J,int K){
                    return Pane(S*FMath::Lerp(W,1.,K/6.),J/21.);
                },Paint);
                for(int J=0;J<22;++J)
                    M.Rod(Pane(S*W,J/22.),Pane(S*W,(J+1)/22.),.61,Black,6);
            }
            // Each seal meets the same 47 samples as the recessed glass.
            // The previous full-width, flush strip stopped 2.7 mm above it.
            for(int Endcap:{0,1})
                M.Patch(4,47,[&](int J,int K) {
                    const double A=J/3.;
                    const double V=Endcap?FMath::Lerp(End,1.,A):FMath::Lerp(0.,Start,A);
                    return Pane((Front?1.:-1.)*W*(K/23.-1.),V)-Z*(.27*(Endcap?1.-A:A));
                },Black);
            if(!Front&&Civic) RearStop(M,Stop,[&](double V,double U){
                return Pane(U,V)-Z*.279;
            },.915,.237);
            if(!Front) for(int K=1;K<=10;++K)
                M.Patch(2,35,[&](int J,int I) {
                    return Pane(W*.953*(I/17.-1.),.067+K*.073+J*.0019)-Z*.37;
                },FColor(84,55,52,145));
            if(Front) BodyBuck::ParkedWipers(M,[&](double V,double U){
                return Pane(W*U,FMath::Lerp(Start,End,V))-Z*.27;
            },true);
        }
        for(double S:{-1.,1.})
        {
            const auto Side=[&](double H,double T){
                const FVector Foot=Skin(FMath::Lerp(-D.Hatch,D.Cowl,T),S*.889);
                const FVector Top=Roof(T,S);
                return FMath::Lerp(Foot,Top,H)+S*Y*(Civic?1.1:2.4)*4.*H*(1.-H)*4.*T*(1.-T)+
                    Z*BodyBuck::GlassFit[Civic?7:8].Rise(H,T);
            };
            const auto Border=[&](int Column,double H) {
                if(Column==0) return 0.;
                const double V=.064+.852*H;
                const double X0=Side(V,0.).X,X1=Side(V,1.).X;
                const auto Lane=[&](double Q){return Sat((Q-X0)/(X1-X0));};
                const double Passenger=Civic?-26.8-6.46*H:-56.1-4.47*H;
                if(Column==1)
                {
                    const double Corner=Civic?.274:.39;
                    const double Tip=Civic?-151.:-100.;
                    const double Root=H<Corner?(Civic?-117.:-81.):(Civic?-94.:-72.);
                    const double A=H<Corner?H/Corner:(1.-H)/(1.-Corner);
                    const double R=1.-FMath::Pow(1.-A,Civic?1.28:1.76);
                    return Lane(FMath::Max(X0+4.3,FMath::Lerp(Root,Tip,R)));
                }
                if(Column==2) return Lane(Passenger-(Civic?5.26:1.96));
                if(Column==3) return Lane(Passenger+(Civic?5.26:1.96));
                if(Column==4) {
                    const double Post=FMath::Lerp(Civic?76.:56.,Civic?18.4:5.4,H);
                    return Lane(FMath::Min(X1-4.3,Post+2.74*H*(1.-H)));
                }
                return 1.;
            };
            for(int Band=0;Band<5;++Band)
            {
                const bool Window=Band==1||Band==3;
                auto& Target=Window?Glass:M;
                const int N=Band==3?39:Band==1?19:Band==0?21:9;
                Target.Patch(24,N,[&](int J,int K) {
                    const double H=.064+.852*J/23.,V=S<0.?K/double(N-1):1.-K/double(N-1);
                    return Side(H,FMath::Lerp(Border(Band,J/23.),Border(Band+1,J/23.),V))
                         -(Window?S*.83:0.)*Y;
                },Window?Ice:Band==2?Black:Paint);
            }
            for(bool Upper:{false,true}) M.Patch(4,66,[&](int J,int K) {
                return Side(Upper?.916+.084*J/3.:.064*J/3.,K/65.);
            },Paint);
            // Follow just the daylight opening with the lower gasket; on
            // neither car should a black line run across the entire C-post.
            M.Patch(3,44,[&](int J,int K){
                const double T=FMath::Lerp(Border(1,0.),Border(4,0.),K/43.);
                return Side(.024+J*.020,T)+S*Y*.053;
            },Black);
            // Close the return onto the *recessed* door glass, rather than
            // suspending a pipe in the gap. Rim and pane use the same rows.
            for(int Band:{1,3}) {
                const int N=Band==3?39:19;
                for(int End:{0,1}) {
                    M.Patch(3,N,[&](int J,int K){
                        const double U=FMath::Lerp(Border(Band,End),Border(Band+1,End),K/double(N-1));
                        return Side(.064+.852*End,U)-Y*(S*.415*J);
                    },Black);
                    M.Patch(3,24,[&](int J,int K){
                        const double H=K/23.;
                        return Side(.064+.852*H,Border(Band+End,H))-Y*(S*.415*J);
                    },Black);
                    for(int I=0;I<23;++I) {
                        const auto Gasket=[&](double H){
                            return Side(.064+.852*H,Border(Band+End,H));
                        };
                        M.Rod(Gasket(I/23.),Gasket((I+1)/23.),.43,Black,6);
                    }
                }
            }
            if(Civic) {
                // The rear door ends *inside* the side aperture. A small
                // fixed quarter pane and its inclined guide follow it.
                M.Patch(20,5,[&](int J,int K){
                    const double H=J/19.,V=.064+.852*H;
                    const double A=Side(V,0.).X,B=Side(V,1.).X;
                    const double Q=-111.9+20.5*H+K*1.31;
                    const double T=FMath::Max(Border(1,H)+.001,(Q-A)/(B-A));
                    return Side(V,T)-S*Y*.29;
                },Black);
            }
        }
        if(!Civic)
        {
            const FVector A=Roof(.176,0.);
            M.Loft({{A.X-7.,.54,A.Z,A.Z+4.88},{A.X-1.,1.88,A.Z-.25,A.Z+3.95},
                    {A.X+4.16,.61,A.Z-.38,A.Z+.64}},Paint,.51,12);
        }
    }
    // One formed skin with a bent, open air curtain. The Civic slot runs
    // under the painted cheek and up the outside; the 86 slot starts above
    // its vane. Treating either as a complete hole with a second body-colour
    // tile placed in front left a dark four-sided frame around the cheek.
    void AirCurtain(double Sign,double Inside,double Belt)
    {
        const auto Corner=[&](int Col,int Row) {
            static constexpr double HondaV[5][5]={
                {0.,0.,0.,0.,0.},{.092,.091,.094,.105,.109},
                {.139,.141,.211,.244,.244},{.864,.871,.876,.882,.879},{1.,1.,1.,1.,1.}};
            static constexpr double ToyotaV[5][5]={
                {0.,0.,0.,0.,0.},{.075,.075,.074,.073,.072},
                {.742,.739,.688,.664,.664},{.813,.813,.87,.844,.84},{1.,1.,1.,1.,1.}};
            const double V=Civic?HondaV[Row][Col]:ToyotaV[Row][Col];
            const double U=Col==0?0.:Col==1?(Civic?.095:.048):
                Col==2?(Civic?.619+.234*V:.771-.193*V):
                Col==3?(Civic?.831+.105*V:.936-.082*V):1.;
            return FVector2D(U,V);
        };
        const auto Coord=[&](int C,int R,double T,double H){
            const auto Edge=[&](int I) {
                const FVector2D A=Corner(C,I),B=Corner(C+1,I);
                return FVector2D(FMath::Lerp(A.X,B.X,T),FMath::Lerp(A.Y,B.Y,T));
            };
            const FVector2D A=Edge(R),B=Edge(R+1);
            const double U=FMath::Lerp(A.X,B.X,H);
            return FVector(D.Nose,Sign*FMath::Lerp(Inside,1.,U),Belt*FMath::Lerp(A.Y,B.Y,H));
        };
        const auto Open=[&](int C,int R) {
            return (C==2&&(R==1||R==2))||(C==1&&R==(Civic?1:2));
        };
        constexpr int Width[]={5,15,7,8};
        for(int C=0;C<4;++C) for(int R=0;R<4;++R) {
            const int N=Width[C],H=(Civic?R==2:R==1)?16:6;
            const auto UV=[&](int J,int K) {
                return Coord(C,R,(Sign>0.?K:N-1-K)/double(N-1),J/double(H-1));
            };
            if(!Open(C,R)) {
                PressPanel(*this,EPressFace::End,H,N,UV,Paint);
                continue;
            }
            const auto Back=[&](int J,int K,double Depth) {
                const FVector A=UV(J,K);
                return Skin(A.X,A.Y,A.Z)-X*Depth;
            };
            M.Patch(H,N,[&](int J,int K){return Back(J,K,5.72);},Inlet);
            for(int D0:{-1,1}) {
                if(!Open(C,R+D0)) M.Patch(4,N,[&](int J,int K) {
                    return Back(D0<0?0:H-1,D0<0?K:N-1-K,5.72*J/3.);
                },Black);
                if(!Open(C+D0,R)) M.Patch(4,H,[&](int J,int K) {
                    const bool Right=D0*Sign>0.;
                    return Back(Right?K:H-1-K,Right?N-1:0,5.72*J/3.);
                },Carbon);
            }
        }
    }
    void Fascia(bool Front)
    {
        const double Q=Front?D.Nose:-D.Tail,S=Front?1.:-1.;
        const double RearSplit=Civic?.365:.328;
        const double LightBase=Civic?.703:.665;
        // A continuous body-colour return outside the diffuser. On the
        // Civic it wraps around the central triple tips; on the 86 it
        // arches over the two separate outlets and dips under the plate.
        const auto Height=[&](double U,double V){
            if(Front)
            {
                // The FL5 brow continues into both corner lenses. One
                // shallow rising tool face, not three separate bubbles.
                if(!Civic) return V;
                const double A=FMath::Abs(U);
                const double Rise=.071*Ease((A-.319)/.642)+.017*Bell((A-.854)/.37);
                const double Tip=.385*Ease((A-.826)/.164)*(V-.796)
                    *Ease((V-.637)/.061)*Ease((1.-V)/.09);
                return V+Rise*Ease((V-.658)/.132)*Ease((1.-V)/.105)-Tip;
            }
            if(V>=LightBase) return V;
            const double W=FMath::Abs(U);
            const double Lower=Civic?.329-.197*Ease((W-.475)/.294):
                .235+.134*Ease((W-.299)/.236)-.249*Ease((W-.749)/.247);
            return V<=RearSplit?V*Lower/RearSplit:
                FMath::Lerp(Lower,LightBase,(V-RearSplit)/(LightBase-RearSplit));
        };
        const auto At=[&](double U,double V,double Dp=0.) {
            return Skin(Q,U,Height(U,V))-S*X*Dp;
        };
        enum EPort{Painted,Grille,Headlamp,Taillamp,Outlet};
        const auto Tile=[&](double L,double R,double D0,double D1,EPort Kind,FColor Surround) {
            const auto P=[&](double U,double V,double Dp=0.) {
                return At(FMath::Lerp(L,R,.5+.5*U),FMath::Lerp(D0,D1,.5+.5*V),Dp);
            };
            if(Kind==Painted)
            {
                const int Rows=!Front&&D0>0.?21:13;
                const int Cols=R-L>1.5?85:41;
                PressPanel(*this,EPressFace::End,Rows,Cols,[&](int J,int K) {
                    const double U=FMath::Lerp(L,R,K/double(Cols-1));
                    return FVector(Q,U,Height(U,FMath::Lerp(D0,D1,J/double(Rows-1))));
                },Surround);
                return;
            }
            const bool Lamp=Kind==Headlamp || Kind==Taillamp;
            const double Side=L+R>0.?1.:-1.;
            const double Power=Kind==Outlet?(Civic?.448:.642):Kind==Grille?(Civic?.18:.23):
                Kind==Headlamp?(Civic?.284:.366):Civic?.295:.244;
            const auto Tool=[&](double U,double V) {
                const double T=U*Side;
                double U0=U,V0=V;
                if(Kind==Headlamp)
                {
                    U0=Side*(Civic?.956*T+.033*V:.884*T+.072*V);
                    if(Civic)
                    {
                        // Grille and optics share their outer surround.
                        // Slight lift at the shoulder without pulling the
                        // inner corners away from the centre grille.
                        U0=Side*(.987*T+.011*V);
                        V0=.046+.062*T+V*(.862-.118*Sq(T));
                    }
                    else {
                        // Lower sill advances almost horizontally; only the
                        // upper edge rises into the wheel-arch highlight.
                        const double Rise=Ease((T+.98)/1.67);
                        V0=-.416+.078*T-.084*Rise+(1.+V)*(.377+.243*Rise);
                    }
                }
                else if(Kind==Taillamp)
                {
                    // Separate hatch blades (FL5) and a chamfered C-shaped
                    // 86 unit. Keep the white indicator inside the same die.
                    if(Civic) {
                        U0=Side*(.926*T-.051*V);
                        V0=.102+.136*Sq(T)+.091*T+V*(.572+.138*T-.172*Sq(T));
                    } else {
                        U0=Side*(.847*T-.15*V+.182*V*Ease((T+.95)/1.76));
                        V0=.096+.132*T+.587*V*(1.-.079*T)+.052*Sq(T);
                    }
                }
                else if(Kind==Grille)
                {
                    const bool Upper=D0>.1;
                    U0*=Civic?(Upper?.984:.908)*(1.-(Upper?.006:.084)*V):.854*(1.-.042*V);
                    V0=(Civic?(Upper?.858:.816):.754)*V+(Civic?(Upper?-.011:.013):.043);
                    if(Civic&&Upper) V0+=.044*Sq(U);
                }
                else { U0*=Civic?.703:.59; V0=V*.723-.103; }
                return FVector2D(FMath::Clamp(U0,-.992,.992),FMath::Clamp(V0,-.992,.992));
            };
            const auto Inner=[&](double U,double V,double Depth=0.) {
                const auto A=Tool(U,V);
                return P(A.X,A.Y,Depth);
            };
            const auto Ring=[&](int K,FVector2D& XY,FVector2D& Rect) {
                const double A=S*2.*UE_DOUBLE_PI*K/64.;
                const double U=FMath::Cos(A),V=FMath::Sin(A);
                const double W=FMath::Max(FMath::Abs(U),FMath::Abs(V));
                Rect={U/W,V/W};
                XY=ApertureRay(U,V,Power);
            };
            // Interpolate in tooling coordinates. A straight chord between
            // the aperture and panel boundary dented the body and introduced
            // visible rectangular normal seams at each corner of each lamp.
            PressPanel(*this,EPressFace::End,12,64,[&](int J,int K) {
                FVector2D A,B; Ring(K,A,B);
                const FVector2D C=Tool(A.X,A.Y);
                const double U=FMath::Lerp(L,R,.5+.5*FMath::Lerp(B.X,C.X,J/11.));
                const double V=FMath::Lerp(D0,D1,.5+.5*FMath::Lerp(B.Y,C.Y,J/11.));
                return FVector(Q,U,Height(U,V));
            },Surround,true);
            M.Patch(5,64,[&](int J,int K){
                FVector2D A,B; Ring(K,A,B);
                const double Scale=1.-.032*J;
                return Inner(A.X*Scale,A.Y*Scale,J*(Lamp?1.52:1.89));
            },Kind==Grille?Hide:Black,true);
            M.Patch(5,64,[&](int J,int K){
                FVector2D A,B; Ring(K,A,B);
                const double Scale=.872*(1.-.248*J);
                return Inner(A.X*Scale,A.Y*Scale,Lamp?6.09:8.18);
            },Inlet,true);
            if(Lamp)
            {
                Optics.Lens(!Front,S*X,[&](double U,double V) {return Inner(U,V);},
                    Power,.095,Civic?.84:1.20,64);
                const auto Strip=[&](auto Path,bool bBrake,double Width,int Count,FColor Tint) {
                    for(int I=0;I<Count;++I) {
                        const FVector2D A=Path(I/double(Count)),B=Path((I+1)/double(Count));
                        const FVector P0=Inner(Side*A.X,A.Y,bBrake?2.8:3.33);
                        const FVector P1=Inner(Side*B.X,B.Y,bBrake?2.8:3.33);
                        M.Rod(P0,P1,Width,Tint,8);
                        if(bBrake) Stop.Rod(P0+S*X*.25,P1+S*X*.25,Width*.973,Hot,8);
                    }
                };
                if(Front&&Civic)
                {
                    // The light is one tapering cover over adjacent reflector
                    // facets; separate round projector rings read like holes.
                    for(int K=0;K<3;++K)
                    {
                        const double U=-.60+K*.389;
                        const auto Cell=[&](double S0,double T0,double Depth) {
                            return Inner(Side*(U+.153*S0+.028*T0),-.09+.397*T0,Depth);
                        };
                        M.Patch(7,13,[&](int J,int I) {
                            const double S0=I/6.-1., T0=J/3.-1.;
                            return Cell(S0,T0,3.79-1.41*Sq(T0)-.48*Sq(S0));
                        },FColor(113,121,130,120));
                        M.Patch(2,13,[&](int J,int I) {
                            const double S0=I/6.-1.;
                            return Cell(S0,J?-.11:-.38,2.55+.42*Sq(S0));
                        },FColor(161,163,166,116));
                    }
                    Strip([&](double T){
                        return FVector2D(-.921+1.848*T,.667+.105*T-.21*Ease((T-.889)/.111));
                    },false,.37,22,Ice);
                }
                else if(Front)
                {
                    const FVector C=Inner(Side*.248,-.019,3.7);
                    Optics.Projector(M,C,X+Side*Y*.35+Z*.20,3.74);
                    Optics.Projector(M,Inner(-Side*.419,-.116,3.1),X+Side*Y*.25+Z*.18,2.08);
                    Strip([&](double T){return FVector2D(-.861+1.616*T,
                        -.63+.1*Sq(T)+.181*Ease((T-.81)/.19));},false,.54,15,Ice);
                    Strip([&](double T){return FVector2D(.755+.091*FMath::Sin(T*UE_DOUBLE_PI),-.347+.883*T);},
                        false,.53,10,Ice);
                }
                else
                {
                    // The Civic has two active ribbons meeting in a long
                    // outer hook. The 86 has no red brow across the top.
                    if(Civic) Strip([&](double T){
                        return FVector2D(-.951+1.663*T,.608-.061*T-.082*Sq(T));
                    },true,.762,18,Ruby);
                    Strip([&](double T){
                        return FVector2D((Civic?.712:.804)+.064*FMath::Sin(T*UE_DOUBLE_PI)-.098*Sq(T),
                            (Civic?.466:.709)-(Civic?.956:1.173)*T);
                    },true,Civic?.87:.99,11,Ruby);
                    Strip([&](double T){
                        return FVector2D((Civic?.614:.706)-(Civic?1.352:1.532)*T,
                            (Civic?-.49:-.464)-.14*FMath::Sin(T*UE_DOUBLE_PI*.81));
                    },true,Civic?.735:.814,17,Ruby);
                    for(int K=0;K<7;++K) {
                        const double L0=-.727+.168*K;
                        M.Patch(4,4,[&](int J,int I){
                            return Inner(Side*(L0+I*.049),.07+.106*J-.054*L0,
                                3.55-.44*Sq(I/1.5-1.)-.126*J);
                        },K%2==0?FColor(136,142,148,119):FColor(92,98,110,122));
                        M.Line(Inner(Side*L0,.046,2.99),Inner(Side*(L0+.129),.039,2.99),-X,.25,Steel);
                    }
                }
            }
            if(Kind==Grille)
            {
                if(Front&&Civic&&D0==0.)
                {
                    // The radiator is visible through the lower grille.
                    // Fins sit behind the separate grille at a real depth.
                    for(int I=0;I<12;++I) M.Patch(3,32,[&](int J,int K) {
                        const double T=2.*K/31.-1.;
                        return Inner(.816*T,-.685+I*.121+J*.016,7.62-.27*(J==1));
                    },FColor(101,106,111,122));
                }
                for(int I=-3;I<=3;++I) for(int J=-10;J<10;++J) {
                    const double U=(J+.5*(I%2))/11.7,V=I/4.27;
                    if(FMath::Abs(U)>.89)continue;
                    const double Seg=.088,Rise=.133;
                    M.Rod(Inner(U-Seg,V,4.46),Inner(U-Seg*.56,V+Rise,4.46),.31,Hide,6);
                    M.Rod(Inner(U-Seg*.56,V+Rise,4.46),Inner(U+Seg*.48,V+Rise,4.46),.31,Hide,6);
                    M.Rod(Inner(U+Seg*.48,V+Rise,4.46),Inner(U+Seg,V,4.46),.31,Hide,6);
                }
                M.Patch(2,33,[&](int J,int K){return Inner(K/16.-1.,-.88+.068*J,1.04);},Black);
            }
        };

        if(Front)
        {
            const double Band=Civic?.637:.669;
            const double Low=Civic?.718:.714;
            Tile(-Low,Low,0.,Band,Grille,Paint);
            for(double Side:{-1.,1.}) AirCurtain(Side,Low,Band);
            if(Civic)
            {
                // One inset dark grille-and-headlamp surround between
                // two continuous stampings. All five spans meet on the
                // exact same formed boundaries. The three openings are
                // real wells; there is no floating strip across the lenses.
                constexpr double In=.471,Out=.964,Lo=.696,Hi=.897;
                Tile(-1.,1.,Band,Lo,Painted,Paint);
                Tile(-1.,1.,Hi,1.,Painted,Paint);
                Tile(-In,In,Lo,Hi,Grille,Black);
                Tile(-Out,-In,Lo,Hi,Headlamp,Black);
                Tile(In,Out,Lo,Hi,Headlamp,Black);
                Tile(-1.,-Out,Lo,Hi,Painted,Paint);
                Tile(Out,1.,Lo,Hi,Painted,Paint);
            }
            else
            {
                constexpr double Up=.553;
                Tile(-Up,Up,Band,1.,Painted,Paint);
                Tile(-1.,-Up,Band,1.,Headlamp,Paint);
                Tile(Up,1.,Band,1.,Headlamp,Paint);
            }
            M.Patch(6,51,[&](int J,int K){
                const double T=K/25.-1.;
                return At(T,.01+.044*J/5.,-.05)+X*(2.18*(1.-J/5.)*(1.-.33*Sq(T)));
            },Carbon);
            return;
        }

        const double Band=LightBase,W=Civic?.201:.422,Lower=RearSplit;
        Tile(-W,W,Band,1.,Painted,Paint);
        Tile(-1.,1.,Lower,Band,Painted,Paint);
        for(double Side:{-1.,1.})
            Tile(Side>0.?W:-1.,Side>0.?1.:-W,Band,1.,Taillamp,Paint);
        if(Civic) {
            Tile(-1.,-.375,0.,Lower,Painted,Carbon);
            Tile(-.375,.375,0.,Lower,Outlet,Carbon);
            Tile(.375,1.,0.,Lower,Painted,Carbon);
            for(double Side:{-1.,1.}) {
                const auto Vent=[&](double T,double W0){
                    const double U=.862+.044*T-.018*Sq(T);
                    const double Span=.011+.024*FMath::Sin(UE_DOUBLE_PI*T);
                    return At(Side*(U+Span*W0),.406+.214*T,-.262);
                };
                M.Patch(6,24,[&](int J,int K) {
                    return Vent(K/23.,J/2.5-1.);
                },Inlet);
                for(int I=0;I<16;++I) M.Line(Vent(.11+.039*I,.12)-X*.065,
                    Vent(.11+.039*(I+1),.12)-X*.065,-X,.76,Ruby);
                M.Patch(3,28,[&](int J,int K){
                    return At(Side*(.371+.524*K/27.),.714+.003*J+.073*Sq(K/27.),-.23);
                },Black);
                for(int I=0;I<3;++I) {
                    const double U=.307+.062*I;
                    M.Patch(4,9,[&](int J,int K) {
                        const double T=K/8.,D0=J/3.;
                        return At(Side*(U+.037*T),.046+.23*T,-.02)-X*(2.91*D0)+Z*(D0*(T-1.)*2.);
                    },Black);
                }
            }
        } else {
            Tile(-1.,-.402,0.,Lower,Outlet,Carbon);
            Tile(-.402,.402,0.,Lower,Painted,Carbon);
            Tile(.402,1.,0.,Lower,Outlet,Carbon);
            for(int J=-4;J<=4;++J) M.Patch(4,4,[&](int I,int K) {
                const double U=.047*J+.0131*(K-1.5);
                return At(U,.139+.031*I,-.341);
            },FMath::Abs(J)<=1?Ruby:Steel);
        }
        // Satin bridge under the 86 deck lip, below the upper stop
        // lamp. The Civic hatch has no red strip across the middle.
        if(!Civic) {
            M.Patch(5,53,[&](int J,int K) {
                const double U=(W+.046)*(K/26.-1.);
                return At(U,.888+J*.007-.035*Sq(U),-.334);
            },Black);
            const auto Blade=[&](FMesh& Out,double U0,double V0,double Depth,FColor Tone){
                Out.Patch(3,21,[&](int J,int K) {
                    return At(U0*(K/10.-1.),.971+V0*(J-1),-Depth);
                },Tone);
            };
            Blade(M,.186,.014,.153,Black);
            Blade(M,.167,.009,.196,Ruby);
            Blade(Stop,.164,.008,.228,Hot);
        }
        const auto Edge=[&](double T){
            if(Civic) return At(.614*T,.416+.019*Sq(T)+.253*Sq(Sq(T)),-.137);
            return At(.477*T,.652+.044*Sq(Sq(T)),-.238);
        };
        for(int K=0;K<84;++K) M.Line(Edge(K/42.-1.),Edge((K+1.)/42.-1.),-X,.318,Black);
        PlatePos=PlateSeat(M,D,Civic?5:6);
        // Stainless rolled-through tubes within the dark lower apron.
        for(int K=0;K<(Civic?3:2);++K)
        {
            const double U=Civic?(K-1)*.14:(K?1.:-1.)*.701;
            const FVector C=At(U,Lower*.449,Civic?-1.31:-1.47);
            const double R=Civic?(K==1?5.35:4.94):5.69;
            M.Patch(8,32,[&](int J,int I) {
                const double A=I*UE_DOUBLE_PI/16.;
                const double RP[]={.997,1.035,1.048,1.039,.91,.84,.81,.80};
                const double X0[]={2.5,.6,-.49,-1.09,-1.19,-.82,1.03,7.21};
                return C+X*X0[J]+(Y*FMath::Cos(A)+Z*FMath::Sin(A))*(R*RP[J]);
            },Steel,true);
            M.Rod(C+X*7.15,C+X*7.23,R*.798,Inlet,24);
        }
        if(Civic)
        {
            // Bond both feet into the exposed rear deck and lean them back
            // into the foil. A fixed-height stanchion used to run through the
            // hollow backlight and poke through the blade when the deck rose.
            for(double Side:{-1.,1.})
            {
                M.Skin(9,24,[&](int J,double Angle){
                    const double T=J/8.,S0=Ease(T);
                    const double C=FMesh::Round(FMath::Cos(Angle),.65);
                    const double W0=FMesh::Round(FMath::Sin(Angle),.77);
                    const double Width=1.32+1.83*Sq(1.-T);
                    const double FootU=(55.72+Width*W0)/90.;
                    const FVector Foot=Skin(-193.+C*6.53,Side*FootU);
                    const double U=Side*(55.72+Width*W0);
                    const FVector Tip(-208.6+C*5.1,U,124.52-.72*C);
                    return FMath::Lerp(Foot-Z*.88,Tip,T)+X*(1.56*(S0-T));
                },Black);
            }
            const auto Foil=[&](double T,double A) {
                const double Dd=FMath::Abs(T),Radius=FMesh::Round(FMath::Cos(A),.59);
                const double Q=-206.9-6.93*Sq(T)+(15.5-2.42*Sq(T))*Radius;
                return FVector(Q,T*(78.4-2.65*FMath::Sin(A)),
                    123.09+2.91*Sq(T)-1.43*Radius+(1.8+.72*Dd)*FMath::Sin(A));
            };
            M.Skin(39,24,[&](int J,double A){return Foil(J/19.-1.,A);},Black);
            for(double Side:{-1.,1.})
                M.Patch(4,30,[&](int J,int K) {
                    const auto Edge=Foil(Side,UE_DOUBLE_PI*K/29.);
                    return Edge+Y*Side*(J*.67)+Z*(J*.8);
                },Carbon);
        }
    }
    void Cabin()
    {
        const FColor Alc(33,34,38,223),Vinyl(44,43,47,184),Edge(70,69,72,145);
        const FColor Seat=Civic?FColor(163,21,27,205):FColor(44,44,48,204);
        const FColor Insert=Civic?FColor(142,17,22,234):FColor(68,67,70,215);
        const FColor Accent(Civic?126:141,22,27,148);
        // The wheel tub closes at |Y| = 43. Keep the footwell carpet
        // and the outboard cushion bolsters inboard of the tub; otherwise
        // on the Civic a red strip shows between the tyre and the arch.
        const double TubEnd=-D.Axle+D.RearR+7.;
        M.Loft({{-155.,41.4,14.,23.},{TubEnd,41.8,14.,21.},{-79.,69.,14.,21.},
                {0.,78.,15.,20.},{75.,64.,15.,21.}},Civic?Seat:Fabric,.35,20);
        // Rear cushion, two folding backs, cargo shelf beneath the hatch.
        const double Rear=Civic?-121.:-100.;
        M.Loft({{Rear-29.,40.7,21.,57.},{Rear-22.,41.5,23.,69.},{Rear-11.,41.6,24.,64.},
            {Rear,41.5,22.,43.},{Rear+19.,Civic?41.6:52.,23.,39.}},Alc,.55,19);
        for(double Side:{-1.,1.})
        {
            M.Loft({{Rear-24.,13.4,66.,87.,Side*35.},{Rear-12.,13.1,66.,84.,Side*35.}},Hide,.66,20);
            const double Y0=Side*37.;
            M.Loft({{-67.,17.,24.,43.01,Y0},{-54.,24.,25.,44.9,Y0},{-23.,22.67,22.,42.9,Y0},
                   {-6.,20.38,23.,40.8,Y0},{-1.8,18.6,26.,37.85,Y0}},Seat,.42,24);
            M.Patch(14,23,[&](int J,int K) {
                const double P=J/13.,R=K/11.-1.;
                return FVector(-56.+49.*P,Y0+14.82*R,40.4+1.52*FMath::Sin(P*UE_DOUBLE_PI)+.83*Sq(R));
            },Insert);
            // Cambered moulded back; the two shoulders are not disconnected rods.
            const auto Back=[&](double H,double U) {
                const double R=FMath::Abs(U);
                const double Z0=38.6+H*(Civic?70.:64.)-(Civic?5.4:3.94)*Sq(Sq(U))*Sq(H);
                const double SeatShape=(20.1-(Civic?9.7:11.4)*Sq(H)+
                    4.8*Bell((H-.715)/.21)-1.84*Bell((H-.29)/.17));
                return FVector(-50.-17.25*H+4.42*Sq(R)+2.19*Bell((R-.85)/.14),Y0+U*SeatShape,Z0);
            };
            M.Patch(25,25,[&](int J,int K) {
                return Back(J/24.,1.-K/12.);
            },Seat);
            M.Patch(25,25,[&](int J,int K) {
                const double H=J/24.,U=K/12.-1.;
                return Back(H,U)-X*((7.47+1.2*(1.-Sq(U)))*(1.-.39*Sq(H)));
            },Civic?FColor(51,37,43,129):Hide);
            for(double S:{-1.,1.})
                M.Patch(24,7,[&](int J,int K) {
                    const double H=J/23.,T=K/6.;
                    return Back(H,S)+S*Y*.64*FMath::Sin(T*UE_DOUBLE_PI*.5)-X*(T*7.47*(1.-.39*Sq(H)));
                },Seat);
            for(double H:{0.,1.})
                M.Patch(6,25,[&](int J,int K) {
                    const double V=K/12.-1.;
                    return Back(H,V)-X*(J/5.*(7.47+1.2*(1.-Sq(V)))*(1.-.39*Sq(H)));
                },Seat);
            M.Patch(23,19,[&](int J,int K) {
                return Back(.126+J/22.*.727,1.42*(.5-K/18.))+X*.22;
            },Insert);
            for(double S:{-1.,1.}) for(int J=0;J<18;++J)
            {
                const double H=.13+.716*J/18.;
                M.Rod(Back(H,S*.753)+X*.35,Back(H+.024,S*.753)+X*.35,.107,Accent,6);
            }
            const auto Door=[&](double Q,double H) {
                return Skin(Q,Side*.875,.214+.776*H)-Side*Y*(1.42+2.48*(1.-H));
            };
            M.Patch(13,44,[&](int J,int K){
                return Door(FMath::Lerp(Civic?-157.:-122.,D.Cowl,K/43.),J/12.);
            },Alc);
            M.Patch(7,41,[&](int J,int K) {
                const double T=K/40.;
                return Door(FMath::Lerp(Civic?-134.:-81.,45.,T),.27+J*.051+.13*T)+
                    FMath::Sin(UE_DOUBLE_PI*T)*(-Side)*Y*(.88+.32*J);
            },Civic?Hide:Accent);
            const FVector Handle=Door(14.,.775);
            M.Loft({{Handle.X-6.5,1.11,Handle.Z-1.12,Handle.Z+1.39,Handle.Y-Side*.38},
                    {Handle.X+5.9,1.37,Handle.Z-.63,Handle.Z+1.39,Handle.Y-Side*.38}},Steel,.48,15);
            const FVector Speaker=Door(38.,.11);
            M.Rod(Speaker-Side*Y*1.42,Speaker,8.6,Hide,22);
            for(int I=-3;I<=3;++I)
            {
                const double Span=7.5-.25*Sq(I);
                M.Line(Speaker-Side*Y*1.59+FVector(-Span,0.,I*1.82),
                       Speaker-Side*Y*1.59+FVector(Span,0.,I*1.82),-Side*Y,.37,Black);
            }
            for(int I=0;I<4;++I)
            {
                const FVector P=Door(6.5+I*2.98,.546);
                M.Oval(P-Side*Y*.82,{1.18,.75,.6},Black,12);
            }
        }
        M.Loft({{-D.Hatch+1.,54.,28.,77.},{Rear-31.,66.,26.,76.},{Rear-25.,64.,26.,68.}},Fabric,.3,24);

        const FColor DashSkin(38,39,42,187), DashLower(31,32,35,211);
        const FColor Inset(17,18,21,204), Satin(90,93,98,153);
        const auto Fascia=[&](double U,double H) {
            const double E=FMath::Abs(U);
            return FVector(22.9+5.17*Sq(E)+7.35*Sq(H-.56)+7.42*Sq(Sq(E)),
                U*(D.Width-10.9),49.83+33.89*H-2.96*Sq(E));
        };
        if(Civic)
            M.Patch(27,63,[&](int J,int K){return Fascia(1.-K/31.,J/26.);},DashSkin);
        else
            M.Patch(27,43,[&](int J,int K){return Fascia((21.-K)/31.,J/26.);},DashSkin);
        const auto Pad=[&](double T,double U) {
            return FMath::Lerp(Fascia(U,1.),Skin(D.Cowl,U*.889)-Z*.34,T)+
                Z*(1.28*4.*T*(1.-T)-.982*Bell((T-.657)/.19)*Ease((FMath::Abs(U)-.52)/.37));
        };
        M.Patch(18,63,[&](int J,int K){return Pad(J/17.,1.-K/31.);},DashSkin);
        for(double Side:{-1.,1.}) {
            M.Patch(4,27,[&](int J,int K){
                const double U=Side*(.133+.58*K/26.);
                return Pad(.773-.088*Sq(U)+J*.019,U)+Z*.104;
            },Inset);
            for(int K=0;K<18;++K) {
                const double U=Side*(.152+.032*K),T=.773-.088*Sq(U);
                M.Line(Pad(T,U)+Z*.134,Pad(T+.049,U)+Z*.134,Z,.223,Vinyl);
            }
        }
        for(int J=0;J<58;++J) {
            const auto Seam=[&](double T){
                return Fascia(-.158-.549*T,.44+.056*Sq(T))-X*.103;
            };
            M.Line(Seam(J/58.),Seam((J+.697)/58.),-X,.102,Accent);
        }
        M.Loft({{25.3,D.Width-11.2,47.1,53.2},{38.,D.Width-12.7,39.2,58.4},
            {60.,D.Width-13.4,18.7,65.98}},DashLower,.48,31);
        for(double Side:{-1.,1.})
        {
            // Soft cabin return closes the angled opening below the cowl and
            // wraps across the inner windscreen leg without body paint.
            M.Patch(Civic?15:27,26,[&](int J,int K) {
                const double T=K/25., H=J/(Civic?14.:26.);
                const FVector Inside=Fascia(Side,H);
                const FVector Out=Skin(FMath::Lerp(24.,D.Cowl,T),Side*.885,.29+.682*H)-Side*Y*.81;
                return FMath::Lerp(Inside,Out,T)+Side*Y*.8*4.*T*(1.-T);
            },DashSkin);
            M.Patch(18,8,[&](int J,int K) {
                const double H=J/17., U=FMath::Lerp(.948,1.,K/7.);
                return Glazing(true,H,Side*U)-Side*Y*(.81+.33*FMath::Sin(H*UE_DOUBLE_PI*.5))-Z*.66;
            },DashLower);
        }
        M.Loft({{21.4,13.4,72.5,87.,37.},{25.1,14.3,72.,91.46,37.},
            {38.2,15.15,71.92,92.05,37.},{42.8,14.91,73.2,91.01,37.}},DashSkin,.42,30);
        M.Patch(7,24,[&](int J,int K){
            const double T=K/23.-.5;
            return FVector(20.62+.15*Sq(T),37.+T*24.32,76.2+J*1.89);
        },Screen);
        M.Rod({33.,37.,73.1},{6.,37.,74.},4.68,DashLower,14);
        const double Hz=Civic?88.3:76.2, W=Civic?10.87:11.72, H=Civic?5.85:5.52;
        const double ScreenX=Civic?21.89:22.92;
        // Thin shaped bezel with a flat, subdued display surface.
        M.Loft({{ScreenX+.05,W*.986,Hz-H*.99,Hz+H*.99},{ScreenX+.48,W,Hz-H,Hz+H},
                {ScreenX+(Civic?2.37:4.2),W*.975,Hz-H-.11,Hz+H*.957}},Inset,.14,32);
        const auto Quad=[&](double U0,double U1,double H0,double H1,double Depth,FColor Tint) {
            M.Patch(2,2,[&](int J,int K) {
                return FVector(Depth,FMath::Lerp(U1,U0,double(J)),FMath::Lerp(H0,H1,double(K)));
            },Tint);
        };
        Quad(-W*.919,W*.919,Hz-H*.888,Hz+H*.888,ScreenX-.08,FColor(20,22,27,182));
        if(Civic)
        {
            M.Loft({{24.29,7.98,79.86,84.71},{26.45,7.45,78.86,85.45},
                    {34.04,7.55,79.36,84.55}},DashLower,.39,19);
            // Two rows of individually drawn launcher symbols and
            // compact legends on the recessed panel, not repeated dashes.
            const FColor Tiles[]={ {54,77,97,19},{98,66,59,19},{95,71,67,19},{55,86,69,19},
                 {52,70,87,19},{75,85,96,19},{62,75,93,19},{78,86,62,19} };
            for(int R=0;R<2;++R) for(int C=0;C<4;++C)
            {
                const double U=-7.59+C*3.84, V=Hz+2.06-R*3.72;
                Quad(U-1.75,U+1.75,V-1.63,V+1.58,ScreenX-.132,Tiles[R*4+C]);
                ConsoleArt::Launcher({M,{ScreenX-.185,U,V}},R*4+C,ConsoleArt::Porcelain);
            }
            for(int K=0;K<5;++K)
            {
                const FVector A(ScreenX-.204,-7.06+3.23*K,Hz-4.37);
                M.Line(A-Y*.25,A+Y*.25,-X,.118,Satin);
            }
            for(int K=0;K<3;++K)
            {
                const FVector A(ScreenX-.204,8.21,Hz+3.19-1.62*K);
                M.Line(A-Y*.28,A+Y*.28,-X,.144,Satin);
            }
            M.Rod({ScreenX-.66,8.21,Hz-2.56},{ScreenX-.14,8.21,Hz-2.56},.67,Satin,18);
            const auto Register=[&](double U,double V,double Depth) {return Fascia(U/(D.Width-10.9),V)-X*Depth;};
            M.Patch(8,69,[&](int J,int K){return Register(-65.+130.*K/68.,.626+.156*J/7.,.73);},Inset);
            for(int I=0;I<3;++I) for(int K=0;K<65;++K)
            {
                const double U=-62.8+K*1.93+.65*(I%2), V=.653+.043*I;
                M.Line(Register(U,V,.82),Register(U+.69,V+.018,.82),-X,.137,Satin);
                M.Line(Register(U+.69,V+.018,.82),Register(U+1.33,V,.82),-X,.137,Satin);
            }
            for(double U:{-54.,-17.,49.})
                M.Rod(Register(U-.63,.682,1.02),Register(U+.73,.718,1.12),.385,DashLower,13,.68);
            M.Patch(3,69,[&](int J,int K){return Register(-64.+128.*K/68.,.617+.008*J,.81);},Satin);
        }
        else
        {
            // The launch Japanese press car has a blank, optional head unit.
            Quad(-9.22,9.22,Hz-3.92,Hz+3.92,ScreenX-.128,FColor(25,31,36,133));
            const ConsoleArt::FPanel Page{M,{ScreenX-.207,0.,Hz}};
            Page.Mark("TRACK",-5.85,1.79,.968,ConsoleArt::Porcelain);
            Page.Line(-8.21,.562,-3.44,.562,.137,ConsoleArt::Coral);
            Page.Mark("AOYAMA",-5.85,-.79,.773,ConsoleArt::Fog);
            ConsoleArt::Circuit({M,Page.At(2.69,-.04),5.29},FColor(200,211,214,19),false);
            for(double Side:{-1.,1.}) for(int K=0;K<3;++K)
            {
                const double P=Hz+1.87-1.76*K;
                M.Line({ScreenX-.153,Side*10.09,P},{ScreenX-.153,Side*10.42,P},-X,.125,Satin);
            }
            for(double Side:{-1.,1.})
            {
                // The GR86 dash ends in a real through opening. The outer
                // perimeter follows the existing dash grid; its inner edge
                // is the shoulder of the round vent, not an overlapping cap.
                constexpr int32 Vertical=26, Across=10, Segments=2*(Vertical+Across);
                const double UMin=Side<0.?-1.:21./31., UMax=Side<0.?-21./31.:1.;
                const double UCenter=Side*.827, HCenter=.801, Half=D.Width-10.9;
                const FVector A=Fascia(UCenter,HCenter)-X*.68;
                const auto Border=[&](int32 K) {
                    if(K<Vertical) return FVector2D(UMin,K/double(Vertical));
                    K-=Vertical;
                    if(K<Across) return FVector2D(FMath::Lerp(UMin,UMax,K/double(Across)),1.);
                    K-=Across;
                    if(K<Vertical) return FVector2D(UMax,1.-K/double(Vertical));
                    return FVector2D(FMath::Lerp(UMax,UMin,(K-Vertical)/double(Across)),0.);
                };
                const auto Turn=[&](int32 K) {
                    const FVector2D B=Border(K);
                    return FVector((B.X-UCenter)*Half,(B.Y-HCenter)*33.89,0.).GetSafeNormal();
                };
                const auto Rim=[&](int32 K,double Radius,double Depth) {
                    const FVector T=Turn(K)*Radius;
                    return A+FVector(Depth-Side*.129*T.X+.075*T.Y,T.X,T.Y);
                };
                M.Patch(24,Segments,[&](int J,int K) {
                    constexpr int32 Shoulder=18;
                    if(J>Shoulder)
                    {
                        const double R[]={5.80,5.45,5.09,4.72,4.45,4.26};
                        const double D[]={.0,.08,-.11,-.43,-.48,-.41};
                        return Rim(K,R[J-Shoulder],D[J-Shoulder]);
                    }
                    const FVector2D B=Border(K);
                    const FVector T=Turn(K)*5.8;
                    const double U=UCenter+T.X/Half;
                    const double H=(A.Z+T.Y-49.83+2.96*Sq(U))/33.89;
                    const double F=J/double(Shoulder);
                    return Fascia(FMath::Lerp(B.X,U,F),FMath::Lerp(B.Y,H,F))
                        + X*(Ease(F)*(Rim(K,5.8,0.).X-Fascia(U,H).X));
                },DashSkin,true);
                const FColor Bead(62,65,69,172), Vane(49,51,55,190);
                M.Patch(4,Segments,[&](int J,int K) {
                    const double R[]={4.26,4.18,4.06,3.93};
                    const double D[]={-.41,-.48,-.43,-.31};
                    return Rim(K,R[J],D[J]);
                },Bead,true);
                M.Patch(4,Segments,[&](int J,int K) {
                    const double R[]={3.93,3.79,3.68,.04};
                    const double D[]={-.31,.74,2.5,2.7};
                    return Rim(K,R[J],D[J]);
                },Inset,true);
                M.Rod(A+X*2.69,A+X*2.75,.30,Inset,12);
                for(int K=0;K<5;++K)
                {
                    // Fine radial vanes and the circular direction knob,
                    // recessed just behind the rim like the launch RZ.
                    const double T=UE_DOUBLE_PI*(.5+K*.4);
                    const FVector R=Y*FMath::Cos(T)+Z*FMath::Sin(T);
                    const double Tilt=-Side*.129*R.Y+.075*R.Z;
                    M.Rod(A+R*.55+X*(.35+Tilt*.55),A+R*3.76+X*(.61+Tilt*3.76),.153,Vane,10,1.8);
                }
                M.Patch(3,48,[&](int J,int K) {
                    const double T=K*(-UE_DOUBLE_PI/24.), R=2.77-.061*J;
                    const double U=R*FMath::Cos(T), H=R*FMath::Sin(T);
                    return A+FVector(.88+.075*J-Side*.129*U+.075*H,U,H);
                },DashLower,true);
                M.Rod(A+X*.11,A+X*.57,.88,DashLower,22);
                M.Rod(A+X*.03,A+X*.25,.577,Bead,22);
                const double U=Side*6.28;
                M.Loft({{22.85,5.45,82.62,86.43,U},{23.41,5.72,82.34,86.53,U},
                        {26.18,5.54,82.43,86.31,U}},Inset,.36,20);
                for(int J=0;J<3;++J)
                    M.Line({22.74,U-4.78,83.28+.89*J},{22.74,U+4.78,83.28+.89*J},-X,.135,DashLower);
            }
            M.Patch(4,37,[&](int J,int K) {
                return Fascia(FMath::Lerp(-.763,-.212,K/36.),.651+.014*J)-X*(.19+.07*J);
            },Satin);
        }
        M.Loft({{21.38,13.42,56.62,68.35},{25.4,13.89,56.31,68.54},
                {31.36,13.32,55.36,68.7}},DashLower,.43,26);
        for(double U:{-8.3,0.,8.3})
        {
            const FVector A(21.18,U,Civic?62.69:63.78);
            M.Rod(A-X*.08,A+X*.61,2.68,Satin,24);
            M.Rod(A-X*.27,A+X*.12,2.32,Inset,24);
            ConsoleArt::Rotary(M,A-X*.335,2.32,U==0.?0:U<0.?-1:1,!Civic);
        }
        for(int K=0;K<8;++K){
            const double U=-9.38+2.68*K;
            M.Loft({{21.12,.72,57.51,58.61,U},{22.11,.86,57.4,58.76,U}},Inset,.32,10);
            M.Line({21.06,U-.3,58.04},{21.06,U+.3,58.04},-X,.096,Satin);
        }
        // The forward tunnel used to run straight through the controls,
        // burying the lower halves of all three rotaries and the key bank.
        M.Loft({{-89.,10.,17.,45.5},{-42.,11.7,17.,45.1},{0.,12.7,17.,50.3},
                 {16.,13.4,16.,52.6},{22.,13.8,16.,55.41},{38.,15.1,16.,68.7}},Alc,.34,22);
        M.Loft({{12.5,9.49,49.3,53.61},{18.,10.19,49.5,53.54},{22.5,10.81,49.8,55.76}},Inset,.30,24);
        for(double U:{-9.1,9.1})
            M.Rod({-44.,U,45.1},{10.,U*1.19,54.34},.61,Edge,10);
        M.Loft({{-2.8,6.27,47.8,52.12},{3.98,6.72,47.9,54.45},{13.,5.39,49.64,55.58}},Black,.24,22);
        ConsoleArt::SelectorBoot(M,{4.19,0.,53.12},{3.34,0.,60.04},5.55,Accent);
        if(!Civic) M.Rod({-24.,8.21,46.8},{-5.1,8.39,50.38},2.17,Hide,20,.82);
        for(double Q:{-36.,-24.})
        {
            M.Rod({Q,0.,44.8},{Q,0.,46.28},4.68,Hide,22);
            M.Rod({Q,0.,46.25},{Q,0.,46.42},3.98,Black,22);
        }
        for(double U:{25.7,36.8,47.7})
        {
            const double PedalZ=U<30.?25.1:29.36;
            M.Rod({59.,U,PedalZ-3.},{56.2,U,PedalZ+5.},.82,Hide,10);
            M.Oval({55.8,U,PedalZ},{.81,2.79,U<30.?5.76:3.38},Steel,20);
            for(int I=-2;I<=2;++I)
                M.Line({55.1,U-2.02,PedalZ+I*1.14},{55.1,U+2.02,PedalZ+I*1.14},-X,.26,Hide);
        }
        const FVector S0=Roof(.877,0.);
        M.Rod(S0-Z*.57,S0+FVector(6.26,0.,-9.5),1.17,Black,10);
        const FVector A=S0+FVector(6.41,0.,-9.71);
        M.Loft({{A.X-1.86,11.6,A.Z-3.16,A.Z+3.14},{A.X+1.66,11.92,A.Z-3.21,A.Z+3.36}},
            Black,.40,22);
        M.Loft({{A.X-1.94,10.86,A.Z-2.67,A.Z+2.58},{A.X-1.66,10.8,A.Z-2.67,A.Z+2.58}},
            FColor(80,105,119,124),.38,22);
        for(double Side:{-1.,1.})
        {
            M.Rod({-39.,37.+Side*8.,44.},{5.,37.+Side*10.,53.},7.8,Fabric,13);
            M.Rod({5.,37.+Side*10.,53.},{46.,37.+Side*9.,24.},6.2,Fabric,12);
            M.Oval({48.,37.+Side*9.,24.},{10.,5.,5.},Black,14);
        }
    }

    int32 Build()
    {
        Shell(); Canopy(); Fascia(true); Fascia(false);
        const int32 CabinStart=M.P.Num();
        Cabin();
        return CabinStart;
    }
};

FMesh CivicGr86Steering(bool Civic)
{
    FMesh M;
    const FColor Edge(70,69,72,145);
    M.Skin(57,13,[&](int J,double A){
        const double T=J*UE_DOUBLE_PI/28.;
        const double R=16.92+(Civic?1.47:1.56)*FMath::Cos(A)+.38*Sq(FMath::Cos(T));
        const double V=R*FMath::Sin(T);
        return FVector(1.48*FMath::Sin(A),R*FMath::Cos(T),Civic?FMath::Max(-16.36,V):V);
    },Civic?Fabric:Hide,false);
    M.Loft({{-4.28,4.54,-4.12,4.80},{-3.72,6.45,-5.70,5.08},{-.33,6.47,-6.05,6.04},
        {2.86,5.61,-5.52,5.52}},Black,.4,24);
    // Horn cushion insert. Match the radius of the moulded airbag,
    // rather than floating a flat medallion over its return.
    M.Patch(4,32,[&](int J,int K) {
        const double A=UE_DOUBLE_PI*K/16.,R=2.15+J*.113;
        return FVector(-4.48+.084*J,R*FMesh::Round(FMath::Cos(A),Civic?.498:1.),
            .31+.916*R*FMesh::Round(FMath::Sin(A),Civic?.498:1.));
    },Steel,true);
    M.Loft({{-4.443,2.137,-1.70,2.31},{-4.26,2.27,-1.77,2.39}},
        Civic?Ruby:Hide,Civic?.47:1.,24);
    for(double S:{-1.,1.})
    {
        M.Line({-4.475,.08*S,-.72},{-4.47,1.22*S,1.13},-X,.292,Steel);
        M.Line({-4.475,.62*S,1.09},{-4.47,1.29*S,1.09},-X,.28,Steel);
        const FColor Spoke=Civic?Black:Steel;
        M.Rod({.36,5.51*S,-.93},{.10,15.85*S,1.2},2.47,Spoke,16,.81);
        M.Rod({-.48,3.27*S,-4.27},{.32,5.35*S,-15.43},1.45,Spoke,11);
        M.Loft({{-3.25,3.32,-1.47,1.54,9.52*S},{-2.96,3.55,-1.68,1.77,9.52*S},
            {-.72,3.71,-1.77,1.95,9.52*S}},Hide,.46,12);
        M.Rod({-2.84,6.1*S,-1.28},{-2.86,13.6*S,-.58},.7,Hide,12);
        M.Line({-3.326,6.32*S,-1.2},{-3.326,12.52*S,-1.16},-X,.245,Steel);
        for(int J=0;J<4;++J) {
            const double C=(6.9+J*1.65)*S;
            M.Loft({{-3.53,.508,.058,.98,C},{-3.46,.64,-.084,1.1,C},
                {-1.29,.69,-.102,1.11,C}},Edge,.49,10);
            M.Line({-3.57,C-.212,.49},{-3.57,C+.212,.49},-X,.128,Steel);
        }
        for(int J=0;J<22;++J)
        {
            const double A=(J*.093+.36)*S;
            M.Rod({-1.39,16.1*FMath::Cos(A),16.1*FMath::Sin(A)},
                  {-1.39,16.1*FMath::Cos(A+.049*S),16.1*FMath::Sin(A+.049*S)},
                  .104,Ruby,6);
        }
    }
    return M;
}

FMesh CivicGr86Readout(int32 Gear,int32 RPMBand,bool Civic)
{
    FMesh M;
    const auto At=[&](double U,double H){return FVector(20.40,37.+U,(Civic?82.3:81.57)+H);};
    static constexpr int BitsByGear[10]={63,6,91,79,102,109,125,7,127,111};
    const int Bits=BitsByGear[FMath::Clamp(Gear,0,9)];
    const auto Bar=[&](double A,double B,double C,double D,int Bit){
        M.Line(At(A,B),At(C,D),-X,.54,(Bits&Bit)?Pixel:Screen);
    };
    Bar(-1.17,2.6,1.17,2.6,1); Bar(1.17,2.6,1.17,0.,2); Bar(1.17,0.,1.17,-2.6,4);
    Bar(-1.17,-2.6,1.17,-2.6,8); Bar(-1.17,-2.6,-1.17,0.,16); Bar(-1.17,0.,-1.17,2.6,32);
    Bar(-1.17,0.,1.17,0.,64);
    if(Civic)
    {
        for(int J=0;J<18;++J)
        {
            const double U=-10.16+J*1.196;
            const double V=4.27+.28*(1.-Sq(U/11.));
            M.Line(At(U,V),At(U+.83,V+.06),-X,1.04,
                   J>=RPMBand?FColor(31,39,43,70):J>=15?Hot:Pixel);
        }
        for(double S:{-1.,1.})
            for(int J=0;J<5;++J)
                M.Line(At(S*6.1,-1.1-J*.7),At(S*(8.3+.33*J),-1.1-J*.7),-X,.31,Ice);
    }
    else
    {
        for(int J=0;J<33;++J)
        {
            const double A=(-.746+1.492*J/32.)*UE_DOUBLE_PI;
            const double Y0=6.13*FMath::Sin(A),Z0=5.64*FMath::Cos(A);
            M.Line(At(Y0*(J%4?.859:.78),Z0*(J%4?.859:.78)),At(Y0,Z0),-X,
                J%4?.22:.43,J>28?Ruby:Ice);
        }
        const double A=(-.746+1.492*FMath::Clamp(RPMBand,0,18)/18.)*UE_DOUBLE_PI;
        M.Line(At(FMath::Sin(A)*3.2,FMath::Cos(A)*3.18),
               At(FMath::Sin(A)*5.75,FMath::Cos(A)*5.28),-X,.45,Ruby);
    }
    return M;
}
struct FCivicGr86Axle
{
    bool Civic,Front;
    double Side,R,H,B,Disc;
    FVector Axis;
    FCivicGr86Axle(bool bCivic,bool bFront,double Sign)
        :Civic(bCivic),Front(bFront),Side(Sign),R(Civic?32.08:31.46),
         H(Civic?13.25:10.75),B(Civic?24.13:22.86),
         Disc(Civic?(Front?17.5:15.25):(Front?14.7:14.5)),Axis(Sign*Y) {}
    static FVector Radial(double A){return X*FMath::Cos(A)+Z*FMath::Sin(A);}
    void Revolve(FMesh& M,std::initializer_list<FVector2D> Steps,FColor Tint,int Samples=60) const
    {
        M.Patch(int32(Steps.size()),Samples,[&](int J,int K){
            const auto& P=Steps.begin()[J];
            return Axis*P.X+P.Y*Radial(Side*2.*UE_DOUBLE_PI*K/Samples);
        },Tint,true);
    }
    FMesh RollingMesh() const
    {
        FMesh M;
        const FVector2D P[]={{-H+1.2,B+.07},{-H+.15,B+1.72},{-H+.11,R-3.1},{-H+.81,R-1.62},
            {-H+2.15,R-.28},{-H+3.16,R},{-5.21,R},{-4.67,R-.46},{-4.29,R},{-.61,R},{-.41,R-.58},
            {.42,R-.58},{.64,R},{4.44,R},{4.67,R-.42},{5.21,R},{H-3.16,R},{H-2.15,R-.28},
            {H-.81,R-1.62},{H-.11,R-3.1},{H-.15,B+1.72},{H-1.2,B+.07}};
        M.Skin(UE_ARRAY_COUNT(P),64,[&](int J,double A){return Y*P[J].X+P[J].Y*Radial(A);},Rubber,false,true);
        const FColor PaintWheel=Civic?FColor(37,39,42,140):FColor(53,53,58,143);
        Revolve(M,{{-H+1.1,B+.05},{-H+1.4,B-.86},{H-1.86,B-.92},{H-.87,B-.84},
            {H-.64,B-.21},{H-.69,B+.16},{H-1.28,B+.28}},PaintWheel,64);
        Revolve(M,{{H-.58,B-.58},{H-.44,B-.19},{H-.68,B+.10}},FColor(85,88,94,150),64);
        const double X0=H-7.75;
        Revolve(M,{{X0-.55,9.9},{X0-.55,Disc-.19},{X0-.26,Disc},{X0+.48,Disc},
            {X0+.52,Disc-.29},{X0+.52,10.2}},FColor(126,126,132,130),50);
        Revolve(M,{{X0+.53,10.19},{H-5.55,8.72},{H-3.45,6.41}},FColor(67,70,74,123),30);
        M.Ring(Axis*(H-3.1),6.47,.87,PaintWheel,30);
        M.Ring(Axis*(H-2.3),3.27,.39,Black,24);
        for(int K=0;K<5;++K)
            M.Ring(Axis*(H-2.12)+Radial(K*2.*UE_DOUBLE_PI/5.)*4.68,.481,.55,Steel,8);
        for(int S0=0;S0<10;++S0)
        {
            const double A=Civic?S0*UE_DOUBLE_PI/5.:
                (S0/2)*UE_DOUBLE_PI/2.5+((S0&1)?.079:-.079);
            const FVector F=Radial(A),G=Radial(A+UE_DOUBLE_PI*.5);
            const double Phase=Civic?1.:((S0&1)?1.:-1.);
            const auto Point=[&](double T,double U,double V) {
                const double Radius=FMath::Lerp(Civic?5.29:5.06,B-.62,T);
                const double Width=(Civic?1.36:1.31)-.33*Ease(T);
                const double Sweep=Phase*(Civic?.47:.68)*Sq(T)+.53*FMath::Sin(T*UE_DOUBLE_PI);
                return F*Radius+G*(Width*U+Sweep)+Axis*(H-3.16+2.29*Sq(T)+V);
            };
            M.Skin(14,10,[&](int J,double T){return Point(J/13.,
                FMesh::Round(FMath::Cos(T),.49),FMesh::Round(FMath::Sin(T),.38)*.73-.53);
            },PaintWheel);
            M.Patch(3,14,[&](int J,int K){
                return Point(K/13.,J*.49-.49,.204-.075*Sq(J-1));
            },FColor(Civic?48:62,Civic?51:65,Civic?55:67,136));
        }
        return M;
    }
    FMesh BrakeCaliper() const
    {
        FMesh M;
        const double X0=H-7.75,A0=Front?2.83:.29;
        const auto Point=[&](double T,double H0,double Depth){
            return Radial(A0+T*(Civic?.551:.441))*(Disc-4.6+5.62*H0+.85*Sq(T))+Axis*(X0+Depth);
        };
        const FColor Finish=Civic&&Front?FColor(156,31,31,109):FColor(75,77,80,145);
        for(double S:{-1.,1.})
            M.Skin(17,14,[&](int J,double C){
                const double T=J/8.-1.;
                return Point(T,.5+.5*FMesh::Round(FMath::Sin(C),.43),
                    S*(1.37+1.06*FMesh::Round(FMath::Cos(C),.46)*(1.-.21*Sq(T))));
            },Finish);
        M.Patch(7,18,[&](int J,int K) {
            return Point(K/8.5-1.,1.,-1.44+.48*J);
        },Finish);
        for(double T:{-.63,.63})
        {
            const FVector C=Point(T,.48,2.53);
            M.Rod(C-Axis*.26,C+Axis*.49,.51,Black,9);
            M.Rod(C+Axis*.48,C+Axis*.55,.27,Steel,9);
        }
        return M;
    }
};
