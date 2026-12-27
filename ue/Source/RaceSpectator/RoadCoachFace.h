// The two ends of the car: lamps, grilles, bumper tiles and the tail.
// Included inside RoadArt (RoadCarGrid.cpp), after the headers above it there.
#pragma once

void FCoach::Face(bool Front)
{
    if(Front) {
        FCoupePress{Id}.Build(M,Optics,Paint);
        return;
    }
    constexpr double Sign=-1.;
    const double Q=-D.Tail;
    const auto Station=[&](double U,double V) {
        // The lower rear cladding wraps under the corners; only
        // displace interior rows so the sill and crown seams stay shut.
        const double T=FMath::Abs(U);
        const double Base=Id==0?.3:Id==1?.305:.311;
        const double Joint=Id==0 ? .416-.021*Ease((T-.524)/.172) :
            Id==1 ? .509-.087*Ease((T-.258)/.105) : .267+.086*Ease((T-.373)/.129);
        const double Turn=Id==0 ? Ease((T-.854)/.120) :
            Id==1 ? Ease((T-.676)/.261) : Ease((T-.79)/.122);
        const double Cover=FMath::Lerp(Joint,CornerJoint(),Turn)-Base;
        // The upper ramp must be long enough that its largest
        // derivative is below one, even at the Z plate opening.
        const double Fade=V<Base ? Ease(V/Base) : 1.-Ease((V-Base)/(Id==1?.332:.27));
        return FVector(Q,U,V+Cover*Fade);
    };
    const auto At=[&](double U,double V,double Depth) {
        const FVector C=Station(U,V);
        return Skin(C.X,C.Y,C.Z)-Sign*X*Depth;
    };
    enum EPort { Tail, Solid, Exhaust };
    const double LensPower=Id==0?.553:Id==1?.318:.246;
    const auto Cell=[&](double Left,double Right,double Bottom,double TopV,EPort Type) {
        const double S=Left+Right>0.? 1.:-1.;
        const bool IsLight=Type==Tail;
        const FColor Base=Bottom==0. ? Carbon :
            Id==1 && Bottom>.6 && TopV<.97 ? Black:Paint;
        // Interpolate on the unpressed sheet, then turn the apron.
        // Interpolating two already displaced heights can fold a
        // thin triangle over itself at an outboard exhaust return.
        const auto Tile=[&](double H,double V) {
            return FVector(Q,FMath::Lerp(Left,Right,.5+.5*H),FMath::Lerp(Bottom,TopV,.5+.5*V));
        };
        const auto Form=[&](const FVector& C){return Station(C.Y,C.Z);};
        if(Type==Solid) {
            const bool Tooling=Bottom>0. && (Bottom<.55 || (Id==0 && Left*Right<0.));
            // The S650 plate shelf has slanted, tightly rolled ends.
            const int Fine=Id==2 && Tooling && Right-Left>1.1?2:1;
            const int Cols=Tooling?(Right-Left>1.1?112*Fine+1:43):Right-Left>1.1?57:25;
            const int Rows=Tooling?32*Fine+1:15;
            PressPanel(*this,EPressFace::End,Rows,Cols,[&](int J,int K){
                return Form(Tile(Sign*(2.*K/(Cols-1)-1.),2.*J/(Rows-1)-1.));
            },Base);
            return;
        }
        const double Width=Type==Exhaust?(Id==2?.66:.34):(Id==2?.921:Id==0?.957:.931);
        const double Height=Type==Exhaust?.58:(Id==0?.397:Id==1?.748:.48);
        const auto Aperture=[&](double U,double V) {
            const double Out=U*S;
            if(Type==Tail && Id==0)
            {
                // Taper the inboard point and drop the outboard heel.
                // Its lower tangent flows into the vertical corner vent.
                const double Warp=.921*Out-(.168-.058*Sq(Out))*V;
                const double OuterShoulder=.37*Bell((Out-.54)/.47)*Ease((V+.24)/1.12);
                const double Level=.082-.153*Out-.051*Sq(Out)+OuterShoulder
                    -.065*Ease((-Out-.44)/.48);
                const double Span=.833+.402*Out+.153*Bell((Out-.36)/.481);
                return Tile(S*Warp,Level+V*Height*Span);
            }
            if(Type==Tail && Id==2)
            {
                // Square lamp with a rounded outer end; only the
                // edge beside the deck lid comes to a shallow point.
                const double Point=.055*(1.-FMath::Abs(V))*Ease((-Out-.72)/.28);
                return Tile(S*(.875*Out-.015-Point),.025*Out+V*Height*(1.-.104*Out));
            }
            const double A=U*Width,B=V*Height+(Type==Tail?.039*Out+.009:-.135);
            // Keep the outer gasket in the same station as its optics.
            return Tile(FMath::Clamp(A,-.994,.994),FMath::Clamp(B,-.994,.994));
        };
        const auto Inside=[&](double U,double V,double Depth) {
            const FVector C=Form(Aperture(U,V));
            return Skin(C.X,C.Y,C.Z)-Sign*X*Depth;
        };
        const double Power=Type==Exhaust ? (Id==2?.52:1.) : LensPower;
        constexpr int Slats=80;
        const auto Bore=[&](int K) {
            const double A=Sign*2.*UE_DOUBLE_PI*K/Slats;
            const double C=FMath::Cos(A),B=FMath::Sin(A);
            return ApertureRay(C,B,Power);
        };
        const auto Loop=[&](int K,int Row) {
            const FVector2D BoreUV=Bore(K);
            const double Scale=Row==2?1.:Row==3?.945:Row==4?.91:.0;
            const double Dp=Row==2?.26:Row==3?1.:IsLight?(Id==0?8.2:6.4):12.;
            return Inside(BoreUV.X*Scale,BoreUV.Y*Scale,Dp);
        };
        // Interpolate on the die itself. Inferring the rim station
        // from its already formed Y,Z produced creases at the corners.
        PressPanel(*this,EPressFace::End,8,Slats,[&](int J,int K){
            const double A=Sign*2.*UE_DOUBLE_PI*K/Slats;
            const double C=FMath::Cos(A),B=FMath::Sin(A);
            const double W=FMath::Max(FMath::Abs(C),FMath::Abs(B));
            const FVector2D BoreUV=Bore(K);
            const FVector Rim=Aperture(BoreUV.X,BoreUV.Y);
            const double V=B/W;
            return Form(FMath::Lerp(Tile(C/W,V),Rim,J/7.));
        },Base,true);
        M.Patch(2,Slats,[&](int J,int K){
            const FVector2D BoreUV=Bore(K);
            return Inside(BoreUV.X,BoreUV.Y,J*.26);
        },Black,true);
        M.Patch(2,Slats,[&](int J,int K){return Loop(K,J+2);},Type==Exhaust ? Hide : Black,true);
        M.Patch(2,Slats,[&](int J,int K){return Loop(K,J+3);},Type==Exhaust ? Black : Hide,true);
        const auto Cap=[&](FMesh& Part,int Ring,FVector CentrePoint,FColor Colour) {
            const int Start=Part.P.Num();
            Part.Vertex(CentrePoint,Sign*X,Colour);
            for(int K=0;K<Slats;++K) Part.Vertex(Loop(K,Ring),Sign*X,Colour);
            for(int K=0;K<Slats;++K) Part.Tri(Start,Start+1+K,Start+1+(K+1)%Slats);
        };
        Cap(M,4,Loop(0,5),Inlet);
        if(IsLight)
        {
            Optics.Lens(Id==0,Sign*X,[&](double U,double V){return Inside(U,V,0.);},
                LensPower,.26,Id==0?1.12:.74,Slats);
            // A deep backplate with dark red return facets surrounds
            // the narrower running/brake channels. No daylight emitters.
            M.Patch(6,64,[&](int J,int K){
                const double A=Sign*2.*UE_DOUBLE_PI*K/64., R=.931-.136*J;
                return Inside(FMesh::Round(FMath::Cos(A),LensPower)*R,
                    FMesh::Round(FMath::Sin(A),LensPower)*R,(Id==0?5.63:4.11)+.36*Sq(R));
            },Id==2?FColor(17,15,17,66):Id==1?FColor(24,19,21,66):FColor(87,11,22,66),true);
            if(Id==2) for(double U:{-.604,-.022,.557}) {
                // Three upright bars, one broad bevelled face each,
                // with the tops leaning towards the deck lid.
                const auto Blade=[&](double T,double W,double Depth) {
                    return Inside(S*(U-.057*T+W*.17),T*.862,Depth);
                };
                M.Patch(19,7,[&](int J,int K){
                    const double W=K/3.-1.;
                    return Blade(J/9.-1.,W,2.26+.77*Sq(W));
                },Ruby);
                Stop.Patch(19,7,[&](int J,int K){
                    const double W=.787*(K/3.-1.);
                    return Blade(.938*(J/9.-1.),W,1.88+.77*Sq(W));
                },Hot);
                // Clear reversing element in the dark gap outboard of each bar.
                Optics.Reflectors.Patch(9,5,[&](int J,int K){
                    const double T=FMath::Lerp(-.80,-.02,J/8.),W=K/2.-1.;
                    return Inside(S*(U+.291-.057*T+.072*W),T*.862,3.3+.35*Sq(W));
                },FColor(188,194,200,119));
                for(double Edge:{-1.,1.}) M.Patch(19,3,[&](int J,int K){
                    return Blade(J/9.-1.,Edge*(1.+.044*K),3.03+.58*K);
                },FColor(76,8,17,83));
            }
            else if(Id==1) {
                // Behind the smoked cover: two short red blocks beside
                // the hatch, two long hollow outlines outboard and a
                // clear row along the bottom edge.
                const auto Bar=[&](double A,double B,double V,double H,double Inset,double Depth,int K) {
                    // Inset is in cm on both axes, so the outline
                    // keeps one thickness round the narrow ends.
                    const double T=2.*UE_DOUBLE_PI*K/40.;
                    const double W=FMath::Max(.004,B-Inset/23.), L=FMath::Max(.004,H-Inset/8.);
                    return Inside(S*(A+W*FMesh::Round(FMath::Cos(T),.37)),
                        V+L*FMesh::Round(FMath::Sin(T),.53),Depth);
                };
                const auto Block=[&](double A,double B,double V,double H,FColor Tint) {
                    M.Patch(4,40,[&](int J,int K){
                        const double In[]={0.,.13,.26,1.2},Dp[]={3.5,2.62,2.5,2.46};
                        return Bar(A,B,V,H,In[J],Dp[J],K);
                    },Tint,true);
                };
                for(double V:{.32,-.24})
                {
                    Block(-.60,.33,V,.15,FColor(196,30,28,52));
                    M.Patch(4,40,[&](int J,int K){
                        const double In[]={0.,.13,.48,.62},Dp[]={3.5,2.64,2.64,3.4};
                        return Bar(.315,.515,V,.15,In[J],Dp[J],K);
                    },FColor(112,22,30,57),true);
                    Stop.Patch(2,40,[&](int J,int K){
                        return Bar(.315,.515,V,.15,J?.13:.48,2.24,K);
                    },Hot,true);
                }
                const FColor Reverse(112,117,120,70);
                Block(-.60,.33,-.70,.088,Reverse);
                Block(.315,.515,-.70,.088,Reverse);
            }
            else {
                // The inner blade narrows toward the hatch. Leave a
                // visible gap between the blade and the outer guide.
                const auto Blade=[&](int J,int K,double Depth) {
                    const double T=K/22.,Across=J/2.-1.;
                    const double Edge=.022+.116*Ease(T/.24)*Ease((1.-T)/.14);
                    return Inside(S*FMath::Lerp(-.875,-.212,T),
                        FMath::Lerp(.041,.158,T)+Across*Edge,Depth);
                };
                M.Patch(5,23,[&](int J,int K){return Blade(J,K,4.21);},Ruby);
                Stop.Patch(5,23,[&](int J,int K){return Blade(J,K,3.94);},Hot);
                // Tail light, always on below the brake level. An unlit
                // red lens on the sunny side alone looked like one lamp working.
                const FColor Tail(170,9,8,19);
                M.Patch(5,23,[&](int J,int K){return Blade(J,K,4.05);},Tail);

                // Broad top, rounded outside heel and a swept lower
                // edge rising to the narrow end nearest the hatch.
                static const FVector2D Guide[]={
                    {-.142,.575},{.124,.639},{.470,.628},{.664,.530},
                    {.800,.205},{.876,-.370},{.819,-.608},
                    {.569,-.610},{.305,-.427},{.072,-.173},{-.089,.155}
                };
                constexpr int SamplesPerSpan=6;
                constexpr int GuideCount=UE_ARRAY_COUNT(Guide);
                constexpr int Samples=GuideCount*SamplesPerSpan;
                const FVector2D Centre(.405,.051);
                const auto LightGuide=[&](int K,double Radius,double Depth) {
                    if(S<0.) K=(Samples-K)%Samples;
                    const int I=K/SamplesPerSpan;
                    const FVector2D& P=Guide[I];
                    const FVector2D& Q=Guide[(I+1)%GuideCount];
                    const FVector2D Before=Guide[(I+GuideCount-1)%GuideCount];
                    const FVector2D After=Guide[(I+2)%GuideCount];
                    const FVector2D Rim=FMath::CubicInterp(P,.38*(Q-Before),Q,.38*(After-P),
                        (K%SamplesPerSpan)/double(SamplesPerSpan));
                    const FVector2D UV=FMath::Lerp(Centre,Rim,Radius);
                    return Inside(S*UV.X,UV.Y,Depth);
                };
                M.Patch(4,Samples,[&](int J,int K){
                    const double R[]={1.,.974,.557,.531},Dp[]={4.87,3.96,3.96,4.9};
                    return LightGuide(K,R[J],Dp[J]);
                },Ruby,true);
                Stop.Patch(2,Samples,[&](int J,int K){
                    return LightGuide(K,J?.953:.574,3.75);
                },Hot,true);
                M.Patch(2,Samples,[&](int J,int K){
                    return LightGuide(K,J?.953:.574,3.86);
                },Tail,true);
                const FVector Join=Aperture(.927*S,-.452);
                M.Patch(7,35,[&](int J,int K){
                    const double T=K/34.,V=J/3.-1.;
                    const double W=.017+.011*FMath::Sin(UE_DOUBLE_PI*T)-.009*Sq(T);
                    const double U=FMath::Lerp(S*Join.Y,.968,T)+.015*FMath::Sin(UE_DOUBLE_PI*T);
                    return At(S*(U+W*V),FMath::Lerp(Join.Z,.381,T),-.411-.26*Sq(V));
                },Black);
            }
        }
        else if(Type==Exhaust)
        {
            // Separate rolled stainless tailpipes in a carbon recess,
            // not a hole with a bright edge painted in body colour.
            const int Pipes=Id==2?2:1;
            for(int K=0;K<Pipes;++K)
            {
                const double U=Pipes==2?(K?.47:-.47):0.;
                const auto Centre=Inside(U,0.,Id==0?-2.2:Id==1?-1.48:-1.36);
                const double R=Pipes==2?4.01:Id==1?5.7:5.49;
                const auto Pipe=[&](int J,int L){
                    const double A=L*2.*UE_DOUBLE_PI/32.;
                    const double Radii[]={R-.32,R,R-.12,R-.72,R-.91};
                    const double Depth[]={10.,.7,.03,.03,12.};
                    return Centre+X*(Depth[J]+.72*FMath::Cos(A)*S)+
                        (Y*FMath::Cos(A)+Z*FMath::Sin(A))*Radii[J];
                };
                M.Patch(3,32,[&](int J,int L){return Pipe(J,L);},Steel,true);
                M.Patch(2,32,[&](int J,int L){return Pipe(J+2,L);},Id==0?Bright:Steel,true);
                M.Patch(2,32,[&](int J,int L){return Pipe(J+3,L);},Black,true);
            }
        }
    };
    const double Band=Id==2?.542:Id==1?.65:.608;
    const double TopBand=Id==1?.9:1.;
    const double Split=Id==0?.408:Id==1?.36:.47;
    const double Centre=Id==0?.258:Id==1?.452:.467;
    const double Lower=Id==0?.300:Id==1?.305:.311;
    Cell(-Split,Split,0.,Lower,Solid);
    Cell(-1.,1.,Lower,Band,Solid);
    Cell(-Centre,Centre,Band,TopBand,Solid);
    if(TopBand<1.) Cell(-1.,1.,TopBand,1.,Solid);
    for(double S:{-1.,1.})
    {
        Cell(S>0.?Split:-1.,S>0.?1.:-Split,0.,Lower,Exhaust);
        Cell(S>0.?Centre:-1.,S>0.?1.:-Centre,Band,TopBand,Tail);
    }
    // Raised deck roll, plate carrier, reflector blades and a
    // shaped lower valance. Keep the two exhaust bores uncapped.
    // Curl the painted deck into the tail instead of putting a
    // dead-straight extruded blade over the entire upper panel.
    // The Supra's roll is part of Skin already. A second painted
    // sheet crosses that skin where the deflection changes sign.
    if(Id==1) M.Patch(8,61,[&](int J,int K){
        // RZ34 ducktail: a flat blade that kicks up over the lamp
        // band, with a square trailing edge and chamfered ends.
        const double T=K/30.-1.,Wrap=1.-Ease((FMath::Abs(T)-.84)/.16);
        const double Dist[]={27.,19.,11.,4.,-1.2,-1.6,-1.,1.6};
        const double Rise[]={.05,.9,2.5,4.5,6.2,5.9,3.4,.05};
        return Skin(Q+Dist[J],.87*T)+Z*(.05+Rise[J]*Wrap);
    },Paint);
    if(Id==2) M.Patch(7,55,[&](int J,int K){
        const double U=.928*(K/27.-1.), V=J/6., Wrap=1.-.947*Sq(Sq(U/.928));
        const double Rise=2.08;
        return Skin(Q+(11.55-11.72*V)*Wrap,U)+Z*((.091+Rise*FMath::Sin(V*UE_DOUBLE_PI))*Wrap);
    },Paint);
    if(Id==0) {
        // End the liftback cut at the inboard point of the lamp.
        for(double S:{-1.,1.}) M.Patch(2,24,[&](int J,int K){
            const double U=.295*K/23.;
            const double Cut=.75+.056*Ease((U-.067)/.278);
            return At(U*S,Cut+.0051*J,-.28);
        },Hide);
        const double HatchLine=At(0.,.75,0.).Z;
        const auto BadgeSurface=[&](double W,double H){
            double Bottom=.15,Top=.98;
            FVector Seat;
            for(int I=0;I<14;++I)
            {
                const double V=(Bottom+Top)*.5;
                double Left=-.8,Right=.8;
                for(int J=0;J<14;++J)
                {
                    const double U=(Left+Right)*.5;
                    Seat=At(U,V,0.);
                    if(Seat.Y<W) Left=U;
                    else Right=U;
                }
                if(Seat.Z<HatchLine+H) Bottom=V;
                else Top=V;
            }
            return Seat;
        };
        SupraToyotaBadge(M,[&](double W,double H){return BadgeSurface(W,H+8.5);},
            -1.,12.4,7.0);
        SupraRearLettering(M,BadgeSurface);
    }
    if(Id==1) {
        // RZ34: horizontal lower hatch seal turns up at the
        // sides of the black lamps, over a trapezoidal plate bridge.
        M.Patch(3,77,[&](int J,int K) {
            const double U=K/38.-1.;
            return At(.948*U,.645+.0036*J+.012*Sq(Sq(U)),-.31);
        },Hide);
        for(double S:{-1.,1.}) M.Patch(3,38,[&](int J,int K){
            const double U=K/37.;
            return At(S*(.22+.587*U),.292+.011*J-.012*Sq(U),-.59-.46*(J==1));
        },Black);
    }
    if(Id==2) {
        M.Patch(4,79,[&](int J,int K){
            const double U=.5*(K/39.-1.);
            const double Level=.551+.108*Ease((FMath::Abs(U)-.352)/.148);
            return At(U,Level+J*.0036,-.33);
        },Hide);
        // Raised blade over the deck with an open centre and
        // separate supports on the GT Performance Package.
        const auto Wing=[&](double U,double T,double Lift) {
            const double End=Ease((FMath::Abs(U)-.69)/.18);
            const double Station=Q+FMath::Lerp(40.-9.*End,7.-3.*End,T);
            return Skin(Station,U)+Z*(Lift+7.8-5.9*End-1.3*T);
        };
        for(double Side:{-1.,1.}) M.Patch(11,55,[&](int J,int K) {
            const double T=J/10.,U=Side*.872*(K/27.-1.);
            return Wing(U,T,Side*.8*FMath::Sin(T*UE_DOUBLE_PI*.5));
        },Black);
        for(double Side:{-1.,1.}) M.Patch(11,3,[&](int J,int K) {
            const double T=J/10.,Lift=Side*(1-K)*.8*FMath::Sin(T*UE_DOUBLE_PI*.5);
            return Wing(Side*.872,T,Lift);
        },Black);
        for(double U:{-.832,-.166,.166,.832}) {
            M.Patch(7,12,[&](int J,int K) {
                const double V=J/6., A=K*UE_DOUBLE_PI/6.;
                const double T=.63+.19*FMath::Sin(A);
                const double W=U+(FMath::Abs(U)>.5?.034:.017)*FMath::Cos(A);
                const FVector Seat=Skin(Q+FMath::Lerp(40.,7.,T),W)-Z*.28;
                const double Lower=-.8*FMath::Sin(T*UE_DOUBLE_PI*.5);
                return FMath::Lerp(Seat,Wing(W,T,Lower+.06),V);
            },Black,true);
        }
    }
    PlatePos=PlateSeat(M,D,Id);
    // Undertrays are not interchangeable: the A90 has a short
    // central light in a tall cut-out, the Z a continuous low
    // bridge and the S650 a splayed return round a long clear lens.
    const double Bed=Id==0?.224:Id==1?.352:.457;
    M.Patch(14,51,[&](int J,int K) {
        const double T=K/25.-1.,V=J/13.;
        const double High=Id==0?.236-.114*Ease((FMath::Abs(T)-.66)/.32):
            Id==1?.104-.043*Sq(Sq(T)):.182-.128*Ease((FMath::Abs(T)-.757)/.239);
        const double Roll=1.-Ease((FMath::Abs(T)-.706)/.294);
        const double Width=Id==0?Bed*FMath::Lerp(.68,1.,Ease(V)):Bed;
        return At(T*Width,High*V,-.38-1.06*Sq(1.-V)*Roll)
            -Z*((Id==1?1.4:2.63)*Sq(1.-V)*Roll);
    },Inlet);
    if(Id==0) {
        // Unlit reverse/fog pod: individual elements behind the
        // dark bezel. Do not emit a permanent solid red rectangle.
        M.Patch(9,33,[&](int J,int K) {
            const double U=K/16.-1.,V=J/8.;
            return At(U*(.064+.047*V),.109+.125*V,-1.61-.25*FMath::Sin(UE_DOUBLE_PI*V));
        },Black);
        // A separate clear blade sits above the dot array, inside
        // the upper edge of the central diffuser pocket.
        const auto CentreBlade=[&](double U,double V,bool bLens) {
            const double Taper=1.-.72*Sq(Sq(Sq(U)));
            const double W=bLens?.150:.171;
            const double H=bLens?.011:.018;
            return At(W*U,.277-.005*Sq(U)+V*H*Taper,
                bLens?-1.70-.08*(1.-Sq(V)):-1.44-.16*(1.-Sq(V)));
        };
        M.Patch(7,39,[&](int J,int K){
            return CentreBlade(K/19.-1.,J/3.-1.,false);
        },Black);
        M.Patch(7,39,[&](int J,int K){
            return CentreBlade(K/19.-1.,J/3.-1.,true);
        },FColor(183,193,204,132));
        // Toyota's rear and detail views agree on the row tapers
        // within the allowed image-ratio error. Start at the bottom.
        constexpr double RowSpanRatio[]={.810,.915,.970,1.};
        for(int J=0;J<4;++J) for(int K=-2;K<=2;++K) {
            const FVector C=At(.031*RowSpanRatio[J]*K,.132+.026*J,-1.95);
            M.Rod(C+.18*X,C-.19*X,.6,Steel,8,.86);
        }
    }
    if(Id==2) {
        const double Edge=.232;
        const double V0=.081;
        M.Patch(7,25,[&](int J,int K){
            const double T=K/12.-1.,V=J/6.;
            return At(T*Edge*(.873+.127*V),
                V0+.063*V,-1.23-.55*FMath::Sin(UE_DOUBLE_PI*V));
        },FColor(133,149,162,108));
        for(int K=-5;K<=5;++K) {
            const double U=Edge*K/6.4;
            M.Line(At(U,V0+.019,-1.81),At(U,V0+.047,-1.82),-X,.48,Steel);
        }
    }
    for(double S:{-1.,1.})
    {
        // Black mouldings around the reflector blades. The Z has
        // lateral markers at the wing instead of these bars.
        if(Id!=1) for(int L=0;L<2;++L){
            M.Patch(5,23,[&](int J,int K) {
                const double U=K/22.,V=J/4.;
                const double W=(L?.012:.0225)*(.64+.36*FMath::Sin(U*UE_DOUBLE_PI));
                const double Span=Id==2?(L?.234:.272):(L?.305:.343);
                return At(S*((Id==2?.556:.516)+(L?.019:.0)+Span*U),
                    (Id==2?.274-.028*Sq(U):.255-.006*Sq(U))+(V*2.-1.)*W,
                    (L?-1.2:-.59)-.27*FMath::Sin(V*UE_DOUBLE_PI));
            },L?Ruby:Black);
        }
        if(Id==0) {
            // The small centre pocket tapers down around the lamp;
            // keep the side walls well inboard of the tailpipes.
            M.Patch(13,7,[&](int J,int K){
                const double T=J/12.,V=K/6.;
                return At(S*(.143+.069*Ease(T)+.026*V),.025+.226*T,
                    -.66-1.23*FMath::Sin(V*UE_DOUBLE_PI)*(1.-Sq(T)))-2.6*Z*Sq(1.-T);
            },Hide);
        }
        if(Id==1) M.Patch(6,53,[&](int J,int K){
            const double U=K/52.,V=J/5.;
            return At(S*.922*U,.011+.026*V,-1.-3.3*FMath::Sin(V*UE_DOUBLE_PI)*Ease((U-.25)/.58));
        },Black);
        if(Id==2) M.Patch(9,48,[&](int J,int K){
            const double U=K/47.,V=J/8.;
            return At(S*.499*U,.045+.021*V+.151*Ease((U-.602)/.381),-1.13-2.7*FMath::Sin(V*UE_DOUBLE_PI));
        },Carbon);
    }
    {
        // The axle spacing locates the short rear overhang.
        // Redeploy its surplus to the nose while retaining the
        // physical overall length, plate, optics, wheel openings
        // and cabin as a unit. Compress only the interval aft of
        // the wheel tub. Normals follow the inverse transpose.
        const double Delta=Id==0?9.48:Id==1?2.811:-1.2,A=D.Axle+40.5,B=220.;
        const auto Return=[&](FMesh& Part){
            for(int32 I=0;I<Part.P.Num();++I){
                auto& P=Part.P[I];
                if(P.X>=-A) continue;
                const double T=Sat((-P.X-A)/(B-A));
                P.X+=Delta*Ease(T);
                auto& N=Part.N[I];
                N.X/=1.-Delta*6.*T*(1.-T)/(B-A);
                N=N.GetSafeNormal();
            }
        };
        Return(M); Return(Optics.Garnet); Return(Optics.Reflectors); Return(Stop);
        PlatePos.X+=Delta*Ease((-PlatePos.X-A)/(B-A));
    }
}
