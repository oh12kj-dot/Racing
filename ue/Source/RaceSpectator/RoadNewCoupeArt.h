// Included inside RoadArt after the shared mesh and colour definitions.
// Reference dimensions in cm, +X forward, +Y passenger side, Z=0 road plane.
// These coachworks have separate panel paths from the FR starter models.
#pragma once

constexpr FShape NewDimensions[]={
    {137.35,222.25,236.32,94.35,140.3,33.755,33.95, 74.,184.,7.,105.,56.5,BodyBuck::Two},
    {123.75,223.75,217.21,90.05,127.6,33.625,34.675, 84.,154.,18.,69.,50.,BodyBuck::Cayman}
};

struct FNewCoach
{
    const bool Mid;
    const FShape& D;
    const FColor Paint;
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos;
    FNewCoach(int32 Family,FColor Tint):Mid(Family==4),D(NewDimensions[Family-3]),Paint(Tint) {}

    // Deck centreline, fender ridge and lower return are all traced on
    // one surface. The crease on the saloon ends in two squared blisters;
    // the smaller coupe has a higher arch and much lower centreline.
    static double RearBladeCentre(double H)
    {
        return .842+.024*Bell((H-.571)/.107)+.029*Sq(1.-H);
    }
    FVector Skin(double Q,double U,double V=1.) const
    {
        DressCorner(D,Mid?4:3,Q,U,V);
        return Section(Q,U,V);
    }
    FVector Section(double Q,double U,double V=1.) const
    {
        const bool Front=Q>0.;
        const double End=Front?D.Nose:D.Tail,T=FMath::Abs(U),A=FMath::Abs(Q);
        const double Over=Sat((A-D.Axle)/(End-D.Axle));
        const double Tuck=Ease((A-D.Axle-40.)/(End-D.Axle-40.));
        const double Hip=Bell((A-D.Axle)/(Mid?59.:60.));
        const BodyBuck::FSection Loft=D.Sections.At(Q);
        // Measure the inward sweep separately from the side elevation.
        // At the corners the bumper turns in toward the undersill, rather
        // than retaining the vertical wall of the fender.
        const double Roll=(Mid?7.4:4.4)*Tuck*Sq(1.-V);
        const double Bulge=Loft.Ridge*Bell((T-(Mid?.80:.79))/(Front?(Mid?.25:.203):(Mid?.22:.14)))
            +(Mid?4.3*Tuck*Bell((T-.78)/(Front?.285:.24)):0.);
        const double Fold=Mid ? 3.65*Bell((V-.56)/.28) : 2.2*Bell((V-.58)/.14)-1.6*Bell((V-.74)/.08);
        const double Edge=Mid ? 5.1 : 3.6;
        // A shallow concavity travels from the front door edge to the
        // side intake on the 982. The fold is in the actual door surface,
        // not a separate bar casting a straight shadow across the door gap.
        const double Door=Mid ? Ease((78.-Q)/43.)*Ease((Q+80.)/31.) : 0.;
        const double RollLine=.221+.145*Ease((9.-Q)/74.);
        const double ShoulderReturn=Door*(2.03*Bell((V-RollLine)/.07)
            -2.64*Bell((V-.483)/.172)+1.36*Bell((V-.784)/.054))+
            (Mid?0.:2.16*Bell((V-.756)/.062)*Hip-1.62*Bell((V-.335)/.166)*Bell(Q/68.));
        const double Outer=Loft.Span-(1.-Hip)*Fold-5.5*Sq(1.-V)+ShoulderReturn
             -Edge*Sq(Sq(Sq(V)))+1.08*Hip*Bell((V-.62)/.24)-Roll
             +(Mid?1.35*Bell((V-.672)/.113):1.38*Bell((V-.772)/.072))*Bell(Q/81.)
             -(Mid?3.8:2.7)*Sq(Over)*Sq(Sq(T))*Tuck;
        // There is a low central valley between the 982 lamp nacelles;
        // the G87 has a much flatter front rail between the two wings.
        // Die out the blade lines above it, not through the whole bumper.
        const double Crease=Front ? (Mid ? -.64*Bell((T-.531)/.117) :
            .56*Bell((T-.376)/.082)+.82*Bell((T-.69)/.085)
            -.41*Bell((T-.551)/.102))*Ease(Q/80.)*Ease((End-Q)/(Mid?49.:38.)) : 0.;
        const double Height=Loft.Z+Bulge+Crease-(Mid?4.98:2.91)*Sq(Sq(Sq(T)))
            -(Front?(Mid?5.14:1.07):(Mid?6.6:3.7))*Tuck*Sq(Sq(T));
        const double Rebate=Mid ? 2.2*Bell((V-.735)/.063)*Ease((.60-T)/.19) :
            6.4*Bell((V-.532)/.126)*Ease((.792-T)/.21)+2.15*Bell((V-.341)/.054);
        const double Shoulder=Front ? (Mid ? 1.6 : 2.43)*Bell((V-(Mid?.619:.476))/.157)*Bell((T-.732)/.26)
            : Rebate+(Mid?10.7:8.6)*Sq(1.-V)+(Mid?2.1:3.1)*Bell((V-.248)/.111)*Ease((T-.52)/.34)
              +(Mid?0.:2.1*Bell((T-.854)/.061)*Bell((V-.382)/.213));
        // A long, draped 982 lens on a rounded quarter, or a short and
        // tightly turned G87 under a proud boot lip with a faceted cheek.
        const double RearPress=Front?0.:Mid?
            1.73*Bell((V-.852)/.072)*Ease((T-.312)/.255)
            -1.26*Bell((V-.644)/.127)*Bell((T-.742)/.232):
            3.28*Bell((V-.699+.073*Ease((T-.414)/.199))/.083)*Ease((.932-T)/.286)
            -2.08*Bell((V-.501)/.176)*Bell((T-.713)/.104)
            +.89*Bell((V-.31)/.183)*Bell((T-.817)/.069);
        const double RollEnd=(Mid?(Front?3.5:10.5):(Front?6.21:10.2))*Ease((T-.713)/.267)*Bell((V-.807)/.28);
        const double Depth=Shoulder+RollEnd+(Mid ? 16.:9.)*Sq(T)+6.6*Sq(Sq(T))+3.8*Sq(1.-V)
            +(Front?(Mid?4.:5.)*Sq(V)+.9*Bell((V-.39)/.1):4.9*Bell((V-.55)/.22)*Bell(U/.51)+3.*Sq(V));
        // Keep the bumper skin on its specified end plane despite the
        // varying longitudinal draw-in at the upper and lower returns.
        const double Plane=Front?(Mid?1.74:.8):2.05;
        const double Run=End-D.Axle-40.;
        const double FrontDraw=!Front ? 0. : Mid?
            -1.36*Bell((V-.547)/.109)*Ease((T-.275)/.31)
            +1.54*Bell((V-.323)/.177)*Ease((T-.756)/.236) :
            -1.81*Bell((T-.611)/.157)*Bell((V-.268)/.199)
            +1.96*Bell((T-.802)/.214)*Bell((V-.348)/.198)
            -2.23*Ease((V-.54)/.34)*Bell(T/.527);
        double EndTravel=Depth-Plane+RearPress+FrontDraw+(Mid?12.2:6.1)*Sq(Sq(T))*(.62+.38*Sq(1.-V));
        if(!Front && !Mid && T>.7 && V<.7)
        {
            // Form a tangent land beneath the vertical reflector. In
            // rear three-quarter view a sharp S-bend in the old bumper
            // made the straight lamp appear folded through its centre.
            const double Land=Ease((T-.702)/.096)*Ease((.986-T)/.068)
                *Ease((V-.052)/.129)*Ease((.682-V)/.112);
            const double Span=T-RearBladeCentre(V);
            EndTravel=FMath::Lerp(EndTravel,21.68-12.1*(V-.342)+52.1*Span,Land);
        }
        // A monotone longitudinal sweep keeps the welded fender normal
        // from turning backwards when a corner is heavily tucked.
        const double Along=Sat((A-D.Axle-40.)/Run);
        const double XShift=FMath::Pow(Along,1.12)*DrawLimit(EndTravel,.83*Run);
        const FVector P=BodyBuck::JoinGlass({Q+(Front?-1.:1.)*XShift,U*Outer,
            FMath::Lerp(12.+(Front?(Mid?3.8:2.8):(Mid?8.3:6.65))*Tuck*Sq(T),Height,V)},
            Mid?4:3,D,Q,U,V,Opening,Loft.Z,Height);
        return Front?P:LicenseReturn(P,D,Mid?4:3,Along);
    }

    // P maps the outside [-1,1] square onto a skin patch; Rim maps a
    // signed superellipse to the hole. Turn the lip into a recessed throat
    // rather than drawing dark polygons over a painted backing plane.
    template<class PatchFn,class RimFn>
    void Recess(PatchFn Tile,RimFn Well,EPressFace Face,FVector Out,double Power,double Depth,FColor Surround,
                FColor Edge,bool Lens=false)
    {
        constexpr int32 N=80;
        const auto Point=[&](const FVector& P){return Skin(P.X,P.Y,P.Z);};
        const auto Rim=[&](double U,double V){return Point(Well(U,V));};
        const auto Loop=[&](int K,int J) {
            const double A=K*2.*UE_DOUBLE_PI/N, C=FMath::Cos(A),S=FMath::Sin(A);
            const double Scale=J<=2 ? 1. : J==3 ? .947 : .90;
            const double Inset=J==1 ? 0. : J==2 ? .08 : J==3 ? .92 : Depth;
            const FVector2D UV=ApertureRay(C,S,Power);
            return Rim(UV.X*Scale,UV.Y*Scale)-Inset*Out;
        };
        const auto Ring=[&](int Row,int Rows,FColor Colour) {
            M.Patch(Rows,N,[&](int J,int K){return Loop(K,Row+J);},Colour,true);
        };
        // Follow the curved die to the aperture, not a planar chord
        // between the rectangular boundary and cut-out in world space.
        PressPanel(*this,Face,8,N,[&](int J,int K){
            const double A=K*2.*UE_DOUBLE_PI/N,C=FMath::Cos(A),S=FMath::Sin(A);
            const double H=FMath::Max(FMath::Abs(C),FMath::Abs(S));
            const FVector Outer=Tile(C/H,S/H);
            const FVector2D UV=ApertureRay(C,S,Power);
            const FVector Inner=Well(UV.X,UV.Y);
            return FMath::Lerp(Outer,Inner,J/7.);
        },Surround,true);
        Ring(1,2,Edge); Ring(2,2,Edge); Ring(3,2,Lens?Black:Carbon);
        const auto Cover=[&](FMesh& Part,int Row,FVector Centre,FColor Colour){
            const int I=Part.P.Num();
            Part.Vertex(Centre,Out,Colour);
            for(int K=0;K<N;++K) Part.Vertex(Loop(K,Row),Out,Colour);
            for(int K=0;K<N;++K) Part.Tri(I,I+1+K,I+1+(K+1)%N);
        };
        Cover(M,4,Rim(0.,0.)-Depth*Out,Inlet);
        if(Lens) Optics.Lens(Out.X<0.,Out,Rim,Power,.08,Out.X<0.?.63:1.14,N);
    }
    static constexpr double Opening=.895;
    void Shell()
    {
        const auto Deck=[&](double From,double To,double L,double R,int Rows,int Cols) {
            PressPanel(*this,EPressFace::Deck,Rows,Cols,[&](int J,int K) {
                return FVector(FMath::Lerp(To,From,double(J)/(Rows-1)),FMath::Lerp(L,R,double(K)/(Cols-1)),1.);
            },Paint);
        };
        Deck(-D.Tail,-D.Hatch,-1.,1.,20,49);
        const double Seam=Mid?D.Nose-61.:D.Nose;
        Deck(D.Cowl,Seam,-1.,1.,40,53);
        if(Mid) Deck(Seam,D.Nose,-.546,.546,23,37);
        for(double S:{-1.,1.})
        {
            Deck(-D.Hatch,D.Cowl,S>0.?Opening:-1.,S>0.?1.:-Opening,61,9);
            if(Mid)
            {
                // Laid-back headlight wells in the front wings, not in
                // the bumper below. Four points around a deep projector.
                const auto Patch=[&](double U,double V){return FVector(Seam+30.5*(1.+V),S*(.773+.227*U),1.);};
                const auto Well=[&](double U,double V){return Patch(.747*U-.169*V,.803*V-.105-.164*U);};
                const auto Lens=[&](double U,double V){const FVector C=Well(U,V); return Skin(C.X,C.Y);};
                const FVector Out=FVector(.39,S*.15,1.).GetSafeNormal();
                Recess(Patch,Well,EPressFace::Deck,Out,.791,6.,Paint,Black,true);
                // Projector is aimed out of the sloping well; the outer
                // four elements have separate reflector surfaces.
                const FVector Centre=Lens(.025,.01)-Out*3.65;
                Optics.Projector(M,Centre,FVector(.694,.13*S,.85),5.58);
                // The leading trim and inner housing are visible through a
                // single laid-back outer cover, not four dots on the fender.
                Optics.Reflectors.Patch(4,29,[&](int J,int K){
                    const double U=K/14.-1.;
                    return Lens(.617*U,.762-.218*Sq(U)-.041*J)-Out*(1.68+.216*J);
                },FColor(124,128,134,124));
                for(double H:{-.567,.567}) for(double V:{-.537,.49})
                {
                    const FVector L=Lens(H,V)-Out*1.7;
                    Optics.Reflectors.Rod(L-Out*2.,L,1.72,Steel,12);
                    M.Oval(L+.18*Out,{1.33,1.03,.67},FColor(126,151,163,61),12);
                }
            }
            // Arches wrap the real world-space hub positions. A short
            // rolled lip and enclosed liner hide the back of the fender.
            const auto Side=[&](auto At,int Count,bool Well,double Low=0.,double High=1.) {
                const auto SideAt=[&](int K,double V) {
                    const FVector2D A=At(S>0.?K:Count-1-K);
                    const double F=(A.Y-12.)/(Section(A.X,S).Z-12.);
                    return FVector(A.X,S,FMath::Lerp(F,1.,V));
                };
                if(!Well) {
                    PressPanel(*this,EPressFace::Side,22,Count,[&](int J,int K){
                        return SideAt(K,FMath::Lerp(High,Low,J/21.));
                    },Paint);
                    return;
                }
                PressArch(*this,Count,[&](int K){return SideAt(K,0.);});
                const auto Edge=[&](int K,double V) {
                    const FVector P=SideAt(K,V);
                    return Skin(P.X,P.Y,P.Z);
                };
                M.Patch(3,Count,[&](int J,int K){
                    const FVector A=Edge(K,0.);
                    return A-Y*S*(J==0?0.:J==1?.42:1.33)-Z*(J?.38:0.);
                },Paint);
                M.Patch(3,Count,[&](int J,int K){
                    const FVector A=Edge(K,0.);
                    const double Inner=Mid&&A.X>0.?47.4:52.;
                    // The inner tub opens above the rolled outer lip.
                    // Do not enlarge the visible opening to gain this room.
                    const double Relief=2.93*Ease((A.Z-40.)/30.);
                    return J==0 ? A-1.25*S*Y-.38*Z : FVector(A.X,S*Inner,J==1?A.Z+Relief:11.9);
                },Inlet);
            };
            const auto Run=[&](double From,double To,double L=0.,double H=1.){
                Side([&](int K){return FVector2D(FMath::Lerp(From,To,K/35.),12.);},36,false,L,H);
            };
            const double FrontArc=D.FrontR+3.9,RearArc=D.RearR+3.8;
            for(double A:{-D.Axle,D.Axle})
            {
                const double R=A<0.?D.RearR:D.FrontR;
                const double Arc=A<0.?RearArc:FrontArc;
                Side([&](int K){
                    const double T=FMath::Clamp(K-6,0,64)*UE_DOUBLE_PI/64.;
                    const double Fall=Sat((FMath::Abs(K-38)-32.)/6.);
                    // A short splay at the bottom avoids coincident end vertices
                    // where the leading/trailing returns reach the belt.
                    const double Slope=FMath::Sin(T);
                    // Raise only the crown of the arch for wheel compression;
                    // the side profile keeps the original lower arch width.
                    return FVector2D(A-(Arc-.32*(1.-Fall))*FMath::Cos(T),
                        FMath::Lerp(R+(Arc+(A>0.?2.75:1.63))*Slope,12.,Fall));
                },77,true);
            }
            Run(-D.Tail,-D.Axle-RearArc);
            Run(D.Axle+FrontArc,D.Nose);
            if(Mid)
            {
                const double Back=-D.Axle+RearArc;
                Run(Back,-35.,0.,.16); Run(Back,-35.,.835,1.);
                Run(-35.,D.Axle-FrontArc);
                const auto Panel=[&](double U,double V) {
                    return FVector(FMath::Lerp(Back,-35.,.5+.5*U),S,.4975+.3375*V);
                };
                // Wheel-centre registration puts the intake shoulders
                // about 54 and 77 cm behind the midpoint. The opening turns
                // towards the wheel at the top, but its lower lip runs
                // forward and joins the rolled rocker.
                const auto Well=[&](double U,double V){
                    return Panel((.336+.097*V)*U-.353*V+.086+.014*Sq(V),
                        .773*V+.083-.052*U);
                };
                const auto In=[&](double U,double V){const FVector C=Well(U,V);return Skin(C.X,C.Y,C.Z);};
                Recess(Panel,Well,EPressFace::Side,S*Y,.47,11.3,Paint,Black);
                M.Patch(5,72,[&](int J,int K){
                    const double A=K*UE_DOUBLE_PI/36.,V=J/4.;
                    const double R=1.001+.148*V;
                    return In(R*FMesh::Round(FMath::Cos(A),.47),R*FMesh::Round(FMath::Sin(A),.47))
                        +Y*S*(.048+.911*FMath::Sin(V*UE_DOUBLE_PI));
                },Paint,true);
                M.Patch(6,21,[&](int J,int K){
                    const double U=K/10.-1.,V=J/5.;
                    return In(.974*U,.163+.122*V-.045*U)-Y*S*(.651+1.38*Sq(U)+.75*(1.-V));
                },FColor(93,101,110,127));
                for(int L=0;L<4;++L) {
                    const double H=-.565+.438*L;
                    M.Rod(In(H,-.742)-S*Y*6.7,In(H,.779)-S*Y*6.7,.38,Hide,6);
                }
                M.Patch(3,15,[&](int J,int K){
                    const double U=K/14.;
                    return Skin(D.Axle+39.+14.8*U,S,.765+.021*J-.047*U)+Y*S*.37;
                },Gold);
            }
            else Run(-D.Axle+RearArc,D.Axle-FrontArc);
            for(double End:{-1.,1.})
                M.Patch(2,45,[&](int J,int K){
                    const double T=K/44.;
                    const double Q=End>0.?D.Cowl-7.-7.*Sq(T) : Mid?-44.+12.*Sq(1.-T):-53.+9.*Sq(1.-T)+4.*T;
                    return Skin(Q+J*.36,S,.105+.895*T)+.25*S*Y;
                },Black);
            M.Patch(3,45,[&](int J,int K){
                const double U=K/44., Q0=FMath::Lerp(-D.Axle+RearArc,D.Axle-FrontArc,U);
                return Skin(Q0,S,.124+.027*J+.07*Sq(2.*U-1.))+.38*S*Y;
            },Paint);
            for(int J=0;J<41;++J) {
                const auto At=[&](double T) {
                    const double Q=FMath::Lerp(-D.Hatch,-D.Tail+(Mid?4.7:2.8),T);
                    return Skin(Q,S*(Mid?.706-.106*Ease(T):.718-.193*Ease(T)))+Z*.148;
                };
                M.Line(At(J/41.),At((J+1.)/41.),Z,.341,Black);
            }
            const FVector Handle=Skin(Mid?-31.:-35.,S,Mid?.831:.873);
            M.Oval(Handle,{8.4,1.84,2.43},Black,16);
            M.Oval(Handle+Y*S*1.48,{7.72,1.45,1.68},Paint,18);
            SillLip(*this,Mid?4:3,S);
            MirrorAssembly(M,Mid?4:3,Skin(Windows[Mid?4:3].Foot-1.,S,.969),S,Paint);
            M.Patch(2,48,[&](int J,int K){
                const double T=K/47.;
                return Skin(FMath::Lerp(D.Cowl,D.Nose-(Mid?9.:1.6),T),S*((Mid?.59:.74)-T*(Mid?.15:.19)+J*.005))+.144*Z;
            },Hide);
        }
        Apron(*this,.17);
        M.Loft({{-D.Axle-D.RearR-4.63,49.,11.9,15.},{-D.Axle,52.,11.9,15.},{0.,75.,11.9,15.},
            {D.Axle,Mid?47.4:52.,11.9,15.},{D.Axle+D.FrontR+4.63,48.,12.,15.}},Inlet,.24,16);
    }
    void Canopy()
    {
        const auto& Fit=BodyBuck::GlassFit[Mid?4:3];
        const auto Roof=[&](double T,double U){
            // The 982 ridge sits forward of the rear side glass. The G87
            // has a much longer flat centre and a distinct backlight break.
            const double Peak=Mid?.56:.586;
            const double H=T<Peak ? (Mid?6.64:4.09)*Sq(1.-T/Peak)
                : (Mid?5.39:5.22)*Sq((T-Peak)/(1.-Peak));
            const double Cross=Sq(U);
            const double Q=FMath::Lerp(-D.Crown,D.Brow,T)+Fit.Header(T,U);
            return FVector(Q,U*(D.Eave+(Mid?4.2:3.3)*FMath::Sin(T*UE_DOUBLE_PI)),
                D.Height-H-(Mid?3.81:3.29)*Cross-1.68*Sq(Cross)-1.21*Sq(2.*T-1.)*Cross);
        };
        M.Patch(25,35,[&](int J,int K){return Roof(1.-J/24.,K/17.-1.);},Mid?Paint:Carbon);
        M.Patch(25,35,[&](int J,int K){return Roof(J/24.,K/17.-1.)-Z*.81;},Fabric);
        for(double S:{-1.,1.})
        {
            const auto Wind=[&](double T,double U){
                const FVector A=Skin(S>0.?D.Cowl:-D.Hatch,U*Opening);
                return FMath::Lerp(A,Roof(S>0.?1.:0.,U),T)+Z*Fit.Rise(T,S>0.?1.:0.);
            };
            const auto Pane=[&](double T,double U){
                const FVector Base=Skin(FMath::Lerp(-D.Hatch,D.Cowl,U),S*Opening);
                const double H=4.*T*(1.-T);
                return FMath::Lerp(Base,Roof(U,S),T)+Z*Fit.Rise(T,U)
                    +Y*(S*H*(Mid?1.83:1.21)*4.*U*(1.-U));
            };
            SideLight(M,Glass,Mid?4:3,S,Paint,Pane);
            if(S>0.) CabinMirror(M,Wind(.959,0.),Mid?4:3);
            // Broader opaque return on the G87 as well: backlight
            // glass cannot run right out to the rear fender side.
            const bool Hatch=S<0.;
            const auto Rail=[&](double T){
                return !Hatch?.968:Mid?.772+.106*T-.055*Sq(2.*T-1.):.791+.121*T-.034*Sq(2.*T-1.);
            };
            BodyBuck::LaminatedPane(Glass,21,37,[&](double V,double U){return Wind(V,S*U*Rail(V));});
            BondedGlassMask(M,[&](double V,double U){return Wind(V,U*Rail(V));},S,
                S<0.?.087:.051,S<0.?.081:.063);
            for(double Sign:{-1.,1.})
            {
                M.Patch(21,9,[&](int J,int K){
                    const double T=J/20.;
                    return Wind(T,Sign*FMath::Lerp(Rail(T),1.,Sign<0.?K/8.:1.-K/8.));
                },Paint);
                for(int J=0;J<20;++J)
                    M.Rod(Wind(J/20.,Sign*Rail(J/20.)),Wind((J+1)/20.,Sign*Rail((J+1)/20.)),.93,Black,7);
            }
            for(double V:{0.,1.}) for(int K=0;K<36;++K)
            {
                M.Rod(Wind(V,(K/18.-1.)*Rail(V)),Wind(V,((K+1)/18.-1.)*Rail(V)),V?.65:.87,Black,6);
            }
            if(S<0.) RearStop(M,Stop,Wind,Mid?.132:.875,Mid?.298:.238);
            if(S<0.) for(int J=1;J<=11;++J) {
                const double V=.04+J*.076;
                M.Patch(2,32,[&](int I,int K){
                    return Wind(V+.002*I,(K/15.5-1.)*.97*Rail(V))-Z*.19;
                },FColor(91,65,44,158));
            }
            if(S>0.) BodyBuck::ParkedWipers(M,Wind,false);
            for(int J=0;J<20;++J) for(int E:{0,1})
                M.Rod(Pane(J/20.,E),Pane((J+1)/20.,E),1.06,Paint,8);
        }
    }

    void Fascia(bool Front)
    {
        const double Q=Front?D.Nose:-D.Tail;
        const FVector Out=Front?X:-X;
        const auto At=[&](double U,double V,double Depth=0.){return Skin(Q,U,V)-Out*Depth;};
        enum class ETile { Paintwork, Lamp, Kidney, Intake, Pipes, Strip, Running };
        const auto Tile=[&](double A,double B,double Low,double High,ETile Type){
            const double S=A+B>0.?1.:-1.;
            const auto P=[&](double U,double V){return FVector(Q,FMath::Lerp(A,B,.5+.5*U),FMath::Lerp(Low,High,.5+.5*V));};
            const bool Lamp=Type==ETile::Lamp, Kidney=Type==ETile::Kidney, Pipes=Type==ETile::Pipes;
            const bool Centre=A*B<0., Running=Type==ETile::Running;
            const FColor Surround=Pipes||Type==ETile::Strip||
                (Mid&&Front&&Type==ETile::Intake)?Carbon:Paint;
            if(Type==ETile::Paintwork||Type==ETile::Strip)
            {
                const bool Rebate=!Front && Centre && Low>.22 && Low<.63;
                const int Cols=Rebate?(B-A>1.1?113:65):B-A>1.1?61:25;
                const int Rows=Rebate?25:17;
                PressPanel(*this,EPressFace::End,Rows,Cols,[&](int J,int K){
                    return P((Front?1.:-1.)*(2.*K/(Cols-1)-1.),2.*J/(Rows-1)-1.);
                },Surround);
                return;
            }
            const auto Well=[&](double U,double V){
                const double T=U*S;
                if(Pipes) return P(.878*U,.796*V);
                if(Kidney) return P(.914*U*(1.+.039*V),.627*V-.029+.026*T);
                if(Running) return P(S*(.904*T+.051*V),.761*V+.082*T);
                if(Lamp)
                {
                    if(Front)
                    {
                        if(Mid) return P(S*(.841*T+.108*V),(.423+.085*T)*V+.143*T+.247);
                        return P(.938*U+.021*S*V,(.406+.064*T)*V+.102*T+.348);
                    }
                    if(Mid)
                    {
                        const double Off=.35+.65*(.5+.5*T);
                        const double Sweep=.938*T+.047*V+.041*V*Sq(T);
                        return P(S*FMath::Clamp(Sweep,-.981,.981),
                            (.475+.069*T)*V+.094*T-.057-.242*Bell((Off-.775)/.22)
                            +.197*Sq(Sq(Sq(Off))));
                    }
                    const double Heel=Ease((-T-.049)/.87);
                    const double Bevel=Heel*(-.056+.294*Sq(V)-.104*V);
                    const double Brow=.116*Bell((T-.367)/.35);
                    return P(S*(.926*T+Bevel),(.589-.049*Heel)*V+.059*T+Brow);
                }
                if(Mid)
                {
                    if(Centre) return P((.909-.075*V)*U,.778*V-.038);
                    return P(S*(.897*T+.049*V+.019),(.717-.074*Sq(T))*V+.109*T);
                }
                return P((Centre?.909:.901)*U*(1.-(Centre?.032:.057)*V)+(Centre?0.:.031*S*V),
                    (Centre?.821:.817)*V+(Centre?-.031:.028));
            };
            const auto Rim=[&](double U,double V){const FVector C=Well(U,V);return Skin(C.X,C.Y,C.Z);};
            Recess(P,Well,EPressFace::End,Out,Pipes?.34:Kidney?.169:Running?.24:Lamp?(Mid?.683:Front?.297:.52):Mid?.204:.181,
                Lamp?5.8:Running?3.4:Pipes?16.:10.,Surround,Pipes?Carbon:Black,Lamp);
            if(Running)
            {
                M.Patch(5,27,[&](int J,int K){
                    const double T=K/13.-1.;
                    return Rim(.90*T,(J/2.-1.)*.36)-Out*(1.26+.51*Sq(J/2.-1.));
                },FColor(149,162,169,103));
                return;
            }
            if(Pipes)
            {
                const int Count=Mid?1:2;
                for(int I=0;I<Count;++I)
                {
                    const FVector C=Rim(Mid?0.:S*(I?.438:-.438),.01)+Out*1.5;
                    const double R=Mid?5.9:4.72;
                    const auto Ring=[&](int J,int K) {
                        const double A0=K*2.*UE_DOUBLE_PI/32.;
                        const double Rad[]={R,R,R-.27,R-.73,R-.78};
                        const double L[]={-13.,-.38,.04,-.12,-12.};
                        return C+Out*L[J]+Rad[J]*(Y*FMath::Cos(A0)-Z*FMath::Sin(A0));
                    };
                    M.Patch(3,32,[&](int J,int K){return Ring(J,K);},Mid?Hide:Steel,true);
                    M.Patch(2,32,[&](int J,int K){return Ring(J+2,K);},Mid?FColor(86,95,104,128):Bright,true);
                    M.Patch(2,32,[&](int J,int K){return Ring(J+3,K);},Inlet,true);
                }
                return;
            }
            if(Lamp)
            {
                const auto Line=[&](double U,double V,double W,double H,double R,FColor C,bool Brake=false) {
                    for(int I=0;I<6;++I)
                    {
                        const auto Pos=[&](double T){
                            return Rim(S*FMath::Lerp(U,W,T),FMath::Lerp(V,H,T))-Out*2.63;
                        };
                        const FVector L=Pos(I/6.),Right=Pos((I+1)/6.);
                        M.Rod(L,Right,R,C,8);
                        if(Brake) Stop.Rod(L+.58*Out,Right+.58*Out,R*.972,Hot,8);
                    }
                };
                if(Front)
                {
                    const FVector C=Rim(.24*S,.17)-Out*3.64;
                    Optics.Projector(M,C,X+.57*S*Y+.056*Z,4.37);
                    Line(-.786,-.151,-.392,-.199,.55,Ice); Line(-.392,-.199,-.054,-.493,.81,Ice);
                    Line(-.054,-.493,.517,-.567,1.06,Ice); Line(.517,-.567,.685,.463,1.18,Ice);
                    Line(.74,.52,.849,.38,.51,FColor(150,88,26,68));
                }
                else if(Mid)
                {
                    // A single red light guide is suspended over a stepped
                    // dark trough; four isolated facets sit BELOW that guide.
                    // No exposed red ticks on top of the smoked lens.
                    M.Patch(7,37,[&](int J,int K){
                        const double V=J/6.,U=K/18.-1.;
                        return Rim(S*U*(.838-.095*Sq(V)),.078-.753*V)-Out*(3.43+.81*Sq(V));
                    },FColor(27,26,30,67));
                    for(int I=0;I<4;++I)
                    {
                        const double U=-.547+I*.286;
                        M.Patch(4,6,[&](int J,int K) {
                            const double V=J/3.;
                            return Rim(S*(U+.182*K/5.+.034*V),-.116-.288*V)-Out*(2.84+.33*V);
                        },FColor(92,30,36,96));
                    }
                    M.Patch(5,43,[&](int J,int K) {
                        const double U=K/21.-1.;
                        return Rim(S*.86*U,.086+.062*(J-2)+.117*Sq(U))-Out*(2.47+.14*Sq(J-2));
                    },Ruby);
                    Stop.Patch(3,43,[&](int J,int K) {
                        const double U=K/21.-1.;
                        return Rim(S*.847*U,.086+.085*(J-1)+.117*Sq(U))-Out*2.16;
                    },Hot);
                }
                else
                {
                    // The inverted bend is not a ring. Keep the smoked
                    // lower return and set a silver faceted reversing prism
                    // below the inboard channel (G87 rear-detail reference).
                    M.Patch(6,33,[&](int J,int K){
                        const double T=K/16.-1.,V=J/5.;
                        return Rim(S*(.703*T+.063*V),-.097-.649*V)-Out*(3.58+.46*V);
                    },FColor(23,28,32,59));
                    Optics.Reflectors.Patch(6,19,[&](int J,int K){
                        const double T=K/18.,V=J/5.;
                        return Rim(S*(-.653+.879*T+.124*V),-.199-.338*V+.059*T)
                            -Out*(3.03+.32*V+.19*Sq(T-.5));
                    },FColor(91,96,103,122));
                    for(int I=0;I<8;++I) {
                        const double K=-.5+I*.098;
                        M.Rod(Rim(S*K,-.492)-Out*3.21,Rim(S*(K-.044),-.257)-Out*2.93,
                            .123,FColor(116,119,124,127),6,.83);
                    }
                    Line(-.796,.154,.056,.131,1.33,Ruby,true);
                    Line(.056,.131,.383,.554,1.67,Ruby,true);
                    Line(.383,.554,.801,.19,1.62,Ruby,true);
                    Line(.801,.19,.788,-.433,1.31,Ruby,true);
                }
                return;
            }
            if(Mid&&!Centre)
            {
                // A pair of deep graphite vanes below the slim bright upper strip.
                for(double V:{-.33,.354})
                    M.Patch(5,33,[&](int J,int K){
                        const double Dp[]={6.9,1.25,.71,1.26,5.9},Offset[]={-.094,-.101,0.,.092,.104};
                        return Rim(.978*(K/16.-1.),V+Offset[J])-Out*Dp[J];
                    },FColor(51,55,59,120));
                M.Patch(3,31,[&](int J,int K){
                    return Rim(S*(-.829+1.612*K/30.),.731+.057*J)-Out*.52;
                },Steel);
                for(double U:{-.46,.46})
                    M.Rod(Rim(U,-.95)-Out*4.2,Rim(U,.95)-Out*4.2,.53,Carbon,6);
                return;
            }
            const int Rows=Kidney?1:Mid?2:3;
            for(int I=-Rows;I<=Rows;++I)
            {
                const double V=(Kidney?.563:.707)*I/Rows;
                M.Patch(4,23,[&](int J,int K){
                    const double Dp[]={6.,2.9,2.9,5.1},Offset[]={-.052,-.042,.044,.061};
                    return Rim(.932*(K/11.-1.),V+Offset[J]*(Kidney?2.15:1.))-Out*Dp[J];
                },Kidney?FColor(43,46,51,102):Black);
            }
            if(Kidney) {
                // Three deep horizontal rails with an inset rim; the lip
                // and ribs change direction with the twin apertures.
                M.Patch(3,56,[&](int J,int K) {
                    const double A=2.*UE_DOUBLE_PI*K/56.;
                    const double R=.987-.031*J;
                    return Rim(R*FMesh::Round(FMath::Cos(A),.217),R*FMesh::Round(FMath::Sin(A),.217))
                        -Out*(J==1?.19:.84);
                },FColor(43,45,48,128),true);
            } else {
                for(int K=-4;K<=4;++K) M.Rod(Rim(K*.186,-.79)-Out*5.,Rim(K*.186,.79)-Out*5.,.31,Carbon,5);
                if(!Mid && Centre) for(double Side:{-1.,1.})
                    M.Patch(4,19,[&](int J,int K) {
                        const double T=K/18.;
                        return Rim(Side*(.682-.116*T+.017*J),-.897+1.815*T)-Out*(J==0||J==3?4.4:1.08);
                    },Hide);
            }
        };
        if(Front)
        {
            const double Bottom=Mid?.508:.472;
            const double Centre=Mid?.507:.539;
            Tile(-Centre,Centre,0.,Bottom,ETile::Intake);
            if(Mid)
            {
                Tile(-1.,1.,.592,1.,ETile::Paintwork);
                Tile(-.475,.475,Bottom,.592,ETile::Paintwork);
                Tile(-.978,-.475,Bottom,.592,ETile::Running);
                Tile(.475,.978,Bottom,.592,ETile::Running);
                Tile(-1.,-.978,Bottom,.592,ETile::Paintwork);
                Tile(.978,1.,Bottom,.592,ETile::Paintwork);
            }
            for(double S:{-1.,1.})
            {
                Tile(S>0.?Centre:-1.,S>0.?1.:-Centre,0.,Bottom,ETile::Intake);
                if(!Mid)
                {
                    constexpr double Bridge=.551;
                    Tile(S>0.?0.:-Bridge,S>0.?Bridge:0.,Bottom,1.,ETile::Kidney);
                    Tile(S>0.?Bridge:-1.,S>0.?1.:-Bridge,Bottom,1.,ETile::Lamp);
                }
                else
                {
                    // Aperture lands in one continuous graphite valance.
                    // The swept divider is the actual metal between the
                    // adjacent ports, not a trim panel hiding another port.
                    M.Patch(5,43,[&](int J,int K){
                        const double T=K/42.,Z0=.007+.017*J;
                        return At(S*(.971*T),Z0,-.28-.651*FMath::Sin(J*UE_DOUBLE_PI/4.));
                    },Carbon);
                }
            }
            if(Mid) {
                // Close the bonnet cut across the curved nose, above the
                // opening and below the inclined headlamp assemblies.
                M.Patch(2,53,[&](int J,int K) {
                    const double U=K/26.-1.;
                    return Skin(D.Nose-2.1-6.9*Sq(Sq(U))+J*.44,.44*U)+Z*.172;
                },Hide);
            } else
            {
                M.Patch(4,49,[&](int J,int K){
                    const double U=(K/24.-1.)*.476;
                    return At(U,.427+.017*J,-.51)-Z*(1.851*Sq(U));
                },Black);
                M.Patch(2,49,[&](int J,int K){return At(.87*(K/24.-1.),.931+.006*J,-.22);},Hide);
                // The front plate is fixed to the bridge between the two air paths.
                const FVector P=At(0.,.426,-1.96);
                M.Loft({{P.X-2.,21.,P.Z-4.85,P.Z+4.85},{P.X,20.,P.Z-4.4,P.Z+4.4}},Black,.22,16);
                M.Loft({{P.X-.4,19.45,P.Z-4.2,P.Z+4.2},{P.X+.22,19.1,P.Z-3.9,P.Z+3.9}},Steel,.18,16);
                for(double S:{-1.,1.}) M.Rod(P+X*.22+S*17.*Y,P+X*.48+S*17.*Y,.47,Black,7);
            }
            M.Patch(4,61,[&](int J,int K){
                return At(K/30.-1.,.0,-.73*J)+(1.8-J*.94)*Z;
            },Black);
            return;
        }
        const double Top=Mid?.664:.623;
        const double Split=Mid?.35:.529;
        if(Mid)
        {
            Tile(-Split,Split,Top,.754,ETile::Paintwork);
            Tile(-Split,Split,.754,.858,ETile::Strip);
            Tile(-Split,Split,.858,1.,ETile::Paintwork);
            M.Patch(6,47,[&](int J,int K){
                const double U=(K/23.-1.)*.39;
                return At(U,.753+.021*J,-.54);
            },Black);
            M.Patch(3,49,[&](int J,int K){return At((K/24.-1.)*.405,.854+.008*J,-.88);},Hide);
            M.Patch(2,45,[&](int J,int K){return At((K/22.-1.)*.39,.742+.006*J,-.63);},Steel);
        }
        else {
            Tile(-Split,Split,Top,1.,ETile::Paintwork);
            M.Patch(2,57,[&](int J,int K){
                const double U=.549*(K/28.-1.);
                return At(U,.791+.022*Sq(U)+.0047*J,-.31);
            },Hide);
        }
        Tile(-1.,1.,.27,Top,ETile::Paintwork);
        Tile(-.214,.214,0.,.27,ETile::Strip);
        for(double S:{-1.,1.})
        {
            Tile(S>0.?Split:-1.,S>0.?1.:-Split,Top,1.,ETile::Lamp);
            Tile(S>0.?.214:-.579,S>0.?.579:-.214,0.,.27,ETile::Pipes);
            Tile(S>0.?.579:-1.,S>0.?1.:-.579,0.,.27,ETile::Paintwork);
            if(Mid) {
                M.Patch(5,27,[&](int J,int K){
                    const double U=K/26.,V=J/4.;
                    return At(S*(.575+.37*U),.329+.027*Sq(U)+(.02+.013*U)*V,-.54-.32*FMath::Sin(V*UE_DOUBLE_PI));
                },Ruby);
                // One shallow moulded lower apron in the 982. The pipes
                // carry individual collars, not four vertical strakes.
                M.Patch(3,41,[&](int J,int K){
                    const double U=K/40.;
                    return At(S*(.211+.422*U),.248+.011*J-.102*Ease((U-.81)/.19),-.7);
                },Hide);
            } else {
                // The G87 has a pair of recessed red blades at the corners
                // of the high-cut bumper, with broad structural side cheeks.
                for(int L=0;L<3;++L) M.Patch(31,9,[&](int J,int K) {
                    const double T=J/30.,V=K/4.-1.;
                    const double Span=L==0?.064:L==1?.044:.012;
                    const double H=L==0?.373:L==1?.331:.261;
                    // Keep the outer walls straight in projection even
                    // where the shoulder of the press indents underneath.
                    const double Height=.372+(T-.5)*H;
                    const double U=RearBladeCentre(Height)+V*Span*(.83+.17*FMath::Sin(T*UE_DOUBLE_PI));
                    return At(S*U,Height,-.26-(L==0?.85*(1.-Sq(V)):L==1?1.28:1.91));
                },L==0?Hide:L==1?Black:Ruby);
                M.Patch(8,38,[&](int J,int K){
                    const double T=K/37.,V=J/7.;
                    return At(S*.761*T,.244+.032*V-.148*Ease((T-.762)/.218),
                        -.74-1.32*FMath::Sin(UE_DOUBLE_PI*V));
                },Black);
                M.Patch(9,6,[&](int J,int K) {
                    const double V=J/8.,T=K/5.;
                    return At(S*(.154+.016*T),.014+.208*V,-.63-1.8*FMath::Sin(T*UE_DOUBLE_PI)*(1.-V));
                },Hide);
            }
        }
        M.Patch(5,55,[&](int J,int K){
            const double U=.873*(K/27.-1.);
            const double Rise[]={.03,.7,2.34,2.51,.04},Dist[]={8.,5.,1.5,-1.,0.};
            return Skin(Q+Dist[J],U)+Z*(Rise[J]*(1.-Sq(U)));
        },Mid?Paint:Carbon);
        // A continuous inset diffuser bridges the open exhaust pockets.
        for(double S:{-1.,1.})
        {
            M.Patch(7,25,[&](int J,int K){
                const double U=.578+.422*K/24.;
                const double H=.27-(Mid?.213:.183)*Ease((U-.578)/(Mid?.27:.229));
                return At(S*U,H*J/6.,-.36-.22*Sq(J/6.));
            },Carbon);
            if(Mid) M.Patch(2,52,[&](int J,int K){
                const double U=.898*K/51.;
                return At(S*U,.335+.005*J+.022*Sq(U),-.44);
            },Black);
            // The outer bumper has a rolled lower return. Keep the
            // bright shoulder continuous instead of a straight hanging end.
            M.Patch(6,32,[&](int J,int K){
                const double V=J/5., T=K/31.;
                return Skin(FMath::Lerp(-D.Tail,-D.Axle-D.RearR-4.9,T),S,
                    (Mid?.057:.087)*(1.-.91*Ease(T))*V)
                    +S*Y*(.16+.24*FMath::Sin(V*UE_DOUBLE_PI));
            },Carbon);
            if(!Mid) M.Patch(2,51,[&](int J,int K){
                const double U=.622*K/50.;
                return At(S*U,.466+.005*J+.246*Ease((U-.419)/.203),-.51);
            },Hide);
        }
        PlatePos=PlateSeat(M,D,Mid?4:3);
    }
    // The 982 has raked, flat-bottomed vents with the surround rolled
    // back into the pad. Construct the casing, trim, throat and blades from
    // one section so no second cylinder can poke through the upper surface.
    void ArchVent(double V,FColor Leather)
    {
        constexpr int Sides=48;
        const bool Centre=FMath::Abs(V)<15.;
        const double H=Centre?78.05:75.37, Rake=Centre?.54:.39;
        const auto At=[&](double U,double B,double Depth){
            return FVector(25.16+Depth+Rake*B*5.16,V+5.1*(1.+.065*B)*U,H+B*5.16);
        };
        const auto Rim=[&](double T,double R,double Depth){
            const bool Top=FMath::Sin(T)>0.;
            return At(R*FMesh::Round(FMath::Cos(T),Top?.94:.61),
                      R*FMesh::Round(FMath::Sin(T),Top?.89:.53),Depth);
        };
        const auto Hood=[&](double T,double Angle){
            return Rim(Angle,1.057+.116*FMath::Sin(UE_DOUBLE_PI*T),.62+19.*T)-Z*(10.7*Sq(T));
        };
        M.Patch(13,Sides,[&](int J,int K){
            return Hood(1.-J/12.,-K*2.*UE_DOUBLE_PI/Sides);
        },Leather,true);
        M.Patch(5,Sides,[&](int J,int K){
            const double R[]={1.057,1.017,.973,.932,.903};
            const double D[]={.62,.16,-.011,.052,.26};
            return Rim(-K*2.*UE_DOUBLE_PI/Sides,R[J],D[J]);
        },Steel,true);
        M.Patch(3,Sides,[&](int J,int K){
            return Rim(-K*2.*UE_DOUBLE_PI/Sides,.903-.018*J,.26+.73*J);
        },Black,true);
        const int32 Floor=M.P.Num();
        M.Vertex(At(0.,0.,1.72),(-X+Rake*Z).GetSafeNormal(),Black);
        for(int K=0;K<Sides;++K) M.Tri(Floor,Floor-Sides+K,Floor-Sides+(K+1)%Sides);
        for(int I=0;I<6;++I)
        {
            const double B=-.672+.264*I;
            const double Span=.916*FMath::Pow(1.-FMath::Pow(FMath::Abs(B)/.916,
                2./(B>0.?.89:.53)),.5*(B>0.?.94:.61));
            M.Patch(3,7,[&](int J,int K){
                return At((1.-K/3.)*Span,B+(J-1)*.022,J==1?.395:.834);
            },FColor(69,70,73,154));
        }
        for(double A:{-.27,.27}) M.Rod(At(A,-.9,1.37),At(A,.9,1.37),.106,Hide,8);
        const FVector Grip=At(0.,.12,.27);
        M.Loft({{Grip.X-.34,1.28,Grip.Z-.129,Grip.Z+.153,V},
            {Grip.X-.11,1.68,Grip.Z-.277,Grip.Z+.349,V},
            {Grip.X+.38,1.63,Grip.Z-.237,Grip.Z+.386,V}},Steel,.52,14);
        if(Centre)
        {
            for(int I=0;I<8;++I)
                M.Patch(2,13,[&](int J,int K){
                    return Hood(.115+.052*I+.018*J,1.57+(K-6)*.086)+Z*.046;
                },Inlet);
        }
    }

    void Cabin()
    {
        // Leave the seating volume hollow. Roof, rear bulkhead and sill
        // closures are distinct from the seats, pedals and centre tunnel.
        const FColor Stitch(179,40,45,195),Leather(35,36,40,170),Slate(81,85,91,155);
        M.Loft({{Mid?-84.:-99.,64.,13.,18.},{-48.,74.,13.,17.},{68.,69.,13.,18.}},Fabric,.2,20);
        if(Mid)
            M.Loft({{-176.,56.,22.,79.},{-117.,57.,18.,78.},{-88.,63.,18.,81.},
                {-81.,63.,18.,65.}},Fabric,.24,18);
        else
        {
            M.Loft({{-178.,61.,19.,92.},{-145.,65.,18.,94.},{-134.,65.,18.,85.},
                {-126.,64.,16.,42.},{-83.,58.,18.,34.}},Leather,.24,20);
            for(double S:{-1.,1.})
                M.Oval({-142.,S*32.,96.},{8.,13.,8.},Leather);
        }
        M.Loft({{58.,69.,14.,60.},{D.Cowl+1.,67.,14.,73.}},Fabric,.19,18);
        for(double S:{-1.,1.})
        {
            const double V=37.*S;
            M.Loft({{Mid?-82.:-93.,4.,17.,71.,S*63.},{-38.,4.,17.,76.,S*69.},
                {39.,4.,17.,76.,S*69.},{76.,5.,17.,73.,S*64.}},Leather,.29,16);
            // Close the upper door lining up to the window scraper. The
            // taller G87 previously exposed the inside of the painted shell.
            const auto WindowLedge=[&](double U,double V){
                const double Q=FMath::Lerp(Mid?-71.:-81.,D.Cowl,U);
                const FVector B=Skin(Q,S*Opening);
                const FVector A(Q,S*(65.23-4.12*Sq(2.*U-1.)),72.66);
                return FMath::Lerp(A,B,V)+Z*(2.13*4.*V*(1.-V));
            };
            M.Patch(8,38,[&](int J,int K){
                return WindowLedge(S>0.?K/37.:1.-K/37.,J/7.);
            },Leather);
            M.Patch(3,38,[&](int J,int K){
                return WindowLedge(K/37.,.38+.04*J)-S*.19*Y;
            },Mid?Slate:Hide);
            M.Rod({-49.,S*70.,55.},{14.,S*69.,59.},2.81,Hide,12);
            M.Rod({-12.,S*69.,58.},{7.,S*69.,71.},1.8,Slate);
            M.Rod({6.,S*69.,71.},{18.,S*69.,72.},.87,Bright);
            M.Ring({31.,S*65.,39.},8.1,.59,Black,24);
            M.Ring({31.,S*64.,39.},6.6,.65,Fabric,24);
            M.Rod({-56.,S*70.,67.},{22.,S*70.,71.},.23,Stitch,6);
            M.Loft({{-61.,18.,19.,36.,V},{-41.,23.,20.,39.,V},{-14.,23.,23.,39.,V},
                {-4.,18.,26.,36.,V}},Fabric,.46,18);
            M.Rod({-52.,V,36.},{-68.,V,94.},6.49,Leather,20,2.71);
            M.Oval({-67.,V,100.},{7.,12.3,12.},Leather,18);
            for(double B:{-1.,1.})
            {
                M.Rod({-49.,V+18.*B,37.},{-64.,V+18.*B,88.},5.,Mid?Hide:Stitch,14,1.12);
                M.Rod({-64.,V+B*18.,88.},{-69.,V+B*7.,103.},4.,Mid?Hide:Stitch,12);
                M.Rod({-52.,V+B*19.,38.},{-9.,V+B*18.,39.},3.9,Leather,14);
                M.Rod({-46.,V+B*17.,40.},{-60.,V+B*17.,86.},.28,Mid?Stitch:Steel,6);
            }
            const auto Insert=[&](double T,double U) {
                const double H=37.5+T*51.35, C=FMath::Lerp(-44.93,-58.42,T);
                return FVector(C+3.11*Sq(U)+1.58*Bell((T-.28)/.21),
                    V+(15.46+1.63*Bell((T-.74)/.18)-2.93*Sq(T))*U,H-1.64*Sq(U));
            };
            M.Patch(19,19,[&](int J,int K){
                return Insert(J/18.,1.-K/9.);
            },Mid?FColor(64,62,62,240):FColor(87,41,46,179));
            for(int Band=0;Band<4;++Band){
                M.Patch(3,19,[&](int J,int K){
                    const double U=K/9.-1.;
                    return Insert(.162+.208*Band+J*.007+.021*Sq(U),U)+.172*X;
                },Leather);
            }
        }
        M.Loft({{-73.,11.,16.,42.},{-32.,12.,17.,45.},{6.,12.,16.,43.},
            {23.,13.,16.,53.},{40.,15.,16.,65.}},Leather,.26,16);
        M.Loft({{-56.,9.,43.,46.},{-40.,11.,44.,48.},{-23.,9.6,42.,46.}},Hide,.43,16);
        for(double S:{-1.,1.})
        {
            M.Rod({-22.,S*10.4,45.},{5.,S*10.6,43.},.56,Steel);
            M.Rod({5.,S*10.6,43.},{21.,S*12.6,53.},.57,Steel);
            for(int K=0;K<5;++K)
                M.Oval({-13.+K*3.5,S*7.9,45.3-K*.28},{1.35,1.66,.64},K==1?Slate:Black,8);
        }
        M.Oval({3.,0.,44.},{6.9,6.1,3.85},Black);
        ConsoleArt::SelectorBoot(M,{3.,0.,45.},{2.37,0.,52.},5.18,Steel);
        if(!Mid) M.Oval({-14.,3.,45.6},{3.45,3.45,1.55},Steel);
        DashboardPad(M,Mid?4:3,Leather,[&](double U){return Skin(D.Cowl,U*Opening)-Z*.64;});
        M.Loft({{22.,12.5,47.,56.},{30.,14.,46.,67.},{39.,16.,46.,69.}},Carbon,.29,18);
        M.Rod({33.,-37.,72.},{6.,-37.,74.},4.59,Black,16);


        const auto Dial=[&](double X0,double V,double H,double R,double Depth){
            const FVector C(X0,V,H);
            M.Rod(C,C+Depth*X,R+.42,Black,32);
            M.Rod(C-X*.61,C,R,Steel,32);
            M.Rod(C-X*.82,C-X*.55,R-.44,Screen,32);
            InstrumentScale(M,C-X,R-.74,21,FColor(159,166,167,19));
            M.Line(C-X,C-X+Z*R*.42-Y*R*.52,-X,.29,FColor(166,33,26,19));
        };
        // Navigation cartography follows the actual curvature of each screen.
        // Keep it in the centre stack, away from the live driver's readout.
        const auto Map=[&](double Cy,double Cz,double Scale)
        {
            const ConsoleArt::FPanel Pane{M,{Mid?21.57:25.11,Cy,Cz},Scale,Mid?0.:3.};
            if(Mid)
            {
                // Day PCM page on the lower, separate flat unit.
                Pane.Line(-7.05,0.,7.09,0.,8.51,FColor(131,144,143,19));
                Pane.Line(-7.04,3.73,7.04,3.73,.934,FColor(58,65,74,19),.044);
                Pane.Mark("NAV",-5.51,3.69,.584,ConsoleArt::Porcelain);
                Pane.Mark("AOYAMA",4.42,3.69,.563,ConsoleArt::Porcelain);
                ConsoleArt::Circuit({M,Pane.At(0.,-.45),5.27*Scale},FColor(162,57,47,19),true);
            }
            else
            {
                // Night navigation wraps around the driver's continuous
                // screen. Short longitudinal strokes follow the glass radius.
                for(int K=0;K<8;++K)
                {
                    const double U=-6.51+1.67*K;
                    Pane.Line(U,0.,U+1.69,0.,7.69,FColor(42,55,70,19));
                }
                for(int I=0;I<4;++I)
                    Pane.Line(-7.31,2.81-1.87*I,-6.86,2.81-1.87*I,.37,I==1?Gold:ConsoleArt::Fog);
                Pane.Mark("NAV",-4.98,3.10,.489,ConsoleArt::Porcelain);
                ConsoleArt::Circuit({M,Pane.At(.14,0.,.044)+X*(Pane.Curve*Sq((Cy+.14*Scale+18.)/35.)),
                    Scale*5.41,Pane.Curve},Pixel,false);
            }
        };

        if(Mid)
        {
            M.Rod({28.,-51.,80.},{28.,-23.,80.},8.6,Black,20);
            // Three independent wells: the large centre dial carries the
            // actual moving rev indication and recorded gear, not a tablet.
            M.Rod({20.37,-37.,80.},{29.,-37.,80.},6.75,Black,36);
            M.Rod({20.13,-37.,80.},{20.43,-37.,80.},6.42,Steel,36);
            M.Rod({20.,-37.,80.},{20.18,-37.,80.},6.08,Screen,36);
            for(double U:{-49.5,-24.5}) Dial(20.4,U,79.,4.83,11.);
            for(double U:{-59.,-8.,8.,60.}) ArchVent(U,Leather);
            const FColor MetalSatin(109,113,119,119);
            M.Loft({{39.,4.7,77.65,85.27},{42.,5.5,77.66,86.42},{51.,5.34,77.8,84.4},
                    {57.,3.48,78.9,81.46}},Leather,.89,20);
            Dial(38.83,0.,82.,3.81,2.76);
            const auto Box=[&](double U,double V){
                return FVector(23.16+3.53*Sq(U)+5.66*Sq(1.-V)+.51*Sq(V),
                    14.61+49.86*U+2.2*Sq(1.-V),49.3+19.56*V-1.82*Sq(U));
            };
            M.Patch(14,29,[&](int J,int K){return Box(1.-K/28.,J/13.);},FColor(61,59,57,216));
            for(double Edge:{0.,1.}){
                M.Patch(3,29,[&](int J,int K){return Box(K/28.,Edge)+X*(6.*J);},Leather);
                M.Patch(3,14,[&](int J,int K){return Box(Edge,K/13.)+X*(6.*J);},Leather);
            }
            M.Patch(6,29,[&](int J,int K){
                const double D[]={-.26,.11,.29,.28,.16,-.65};
                return Box(1.-K/28.,.792+.042*J)-X*D[J];
            },FColor(58,56,56,133));
            M.Patch(2,29,[&](int J,int K){
                return Box(1.-K/28.,.802+.006*J)-X*.32;
            },MetalSatin);
            const FVector Latch=Box(.54,.474);
            M.Loft({{Latch.X-.66,4.19,Latch.Z-1.2,Latch.Z+.93,Latch.Y},
                    {Latch.X+.82,4.52,Latch.Z-1.51,Latch.Z+1.1,Latch.Y}},Black,.47,24);
            M.Rod(Latch-X*.74-Y*3.4,Latch-X*.74+Y*3.4,.51,MetalSatin,14,.59);
            M.Patch(4,22,[&](int J,int K){
                const double U=(K/21.)*2.-1.;
                return FVector(21.8+4.8*J,-8.5*U,54.3-.71*J-.6*Sq(U));
            },Hide);
            for(int I=0;I<6;++I)
                M.Oval({24.,-7.2+I*2.88,54.55},{1.07,1.03,.7},I==2?MetalSatin:Black,8);
            M.Loft({{22.,11.,55.,68.},{31.,13.,54.,71.}},Black,.22,24);
            M.Loft({{21.7,9.,57.,67.},{23.,9.,57.,67.}},Screen,.20,22);
            Map(.51,62.,.96);
            for(double V:{-10.1,10.1}) for(int I=0;I<5;++I)
                M.Line({21.91,V-.51,58.+I*2.},{21.91,V+.51,58.+I*2.},-X,.23,Slate);
        }
        else
        {
            // Gently curved, driver-oriented coherent dash; the dynamic
            // gear/RPM display occupies the recess behind the wheel.
            for(int K=0;K<2;++K)
                M.Patch(13,51,[&](int J,int I){
                    const double U=I/25.-1.;
                    return FVector(22.55+3.*(1.-U*U)-K*.28,-18.+U*(36.-K),73.+J*(1.38-K*.14)+K*.86);
                },K?Screen:Black);
            M.Loft({{26.,35.,74.,88.,-18.},{32.,35.,71.,86.,-18.}},Carbon,.24,24);
            Map(3.7,81.43,1.57);
            const ConsoleArt::FPanel Rail{M,{25.11,-16.,81.43},1.,3.};
            static constexpr const char* Menu[]={"MEDIA","ROUTE","CAR"};
            for(int I=0;I<3;++I)
            {
                const double H=3.58-I*3.58;
                Rail.Mark(Menu[I],0.,H,.808,I==1?Gold:Ice);
                Rail.Line(-2.92,H-1.23,2.92,H-1.23,.082,I==1?Gold:Slate);
            }
            Rail.Line(-4.61,-6.07,-4.61,5.57,.13,Slate);
            PassengerPanel(M,3);
            for(double S:{-1.,1.}){
                AirRegister(M,{23.7,S*58.,68.3},6.15,3.03,.49*S,Steel,.199);
                AirRegister(M,{23.7,S*6.19,68.},5.72,2.79,0.,Hide);
            }
            for(double Side:{-1.,1.}) M.Line({23.5,Side*.79,67.64},{23.5,0.,69.21},-X,.217,
                FColor(163,36,29,19));
        }
        for(double V:{-8.,8.}){
            const FVector P(20.8,V,Mid?54.:59.);
            M.Rod(P,P+X*2.4,2.44,Steel,18);
            M.Rod(P-X*.48,P+X*.06,2.22,Black,18);
            ConsoleArt::Rotary(M,P-X*.534,2.20,V<0.?-1:1);
        }
        for(double V:{-48.,-37.,-26.})
        {
            // Separated pedal pads, shafts and grip ribs behind the driver's feet.
            const double H=V==-26.?27.:32.;
            M.Rod({55.,V,H-9.},{52.4,V,H+2.1},1.08,Black,8);
            M.Oval({51.7,V,H},{1.2,3.24,V==-26.?5.8:3.5},Steel,16);
            for(int K=-1;K<=1;++K)
                M.Rod({50.52,V-2.6,H+K*1.58},{50.52,V+2.6,H+K*1.58},.26,Black,6);
        }
        for(double S:{-1.,1.})
        {
            const double V=37.*S;
            M.Patch(7,21,[&](int J,int K){
                const double T=J/6.,U=K/10.-1.;
                return FVector(-47.+35.*T,V+15.2*U,39.31+.74*FMath::Sin(T*UE_DOUBLE_PI*.5)-1.36*Sq(U));
            },FColor(Mid?46:35,Mid?45:32,Mid?46:33,237));
            for(int I=0;I<13;++I)
            {
                const double P=I/13.,Q=(I+.56)/13.;
                const auto Seam=[&](double T){
                    return FVector(-48.+37.*T,V+13.*S,39.74+.65*FMath::Sin(T*UE_DOUBLE_PI*.5));
                };
                M.Rod(Seam(P),Seam(Q),.145,Stitch,6);
            }
        }
        for(double S:{-1.,1.}){
            M.Rod({-39.,-37.+S*8.,44.},{5.,-37.+S*10.,53.},8.,Fabric,12);
            M.Rod({5.,-37.+S*10.,53.},{45.,-37.+S*9.,24.},6.3,Fabric,10);
            M.Oval({47.,-37.+S*9.,24.},{10.,5.,5.},Black,10);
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
