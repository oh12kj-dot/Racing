// Included inside RoadArt (RoadCarGrid.cpp), after the headers above it there.
#pragma once

// The same parametric perimeter closes at the bumpers, cowl, sills
// and fenders. An arch is an actual boundary, never a painted black disk.
struct FCoach
{
    const int32 Id;
    const FShape& D;
    const FColor Paint;
    FVector PlatePos;
    FMesh M, Glass, Stop;
    FOpticalHardware Optics;
    FCoach(int32 Family,FColor Colour):Id(Family),D(Carspec[Family]),Paint(Colour) {}
    FVector Skin(double Q,double U,double V=1.) const
    {
        const auto Stock=[&](double Q0,double U0,double V0){
            DressCorner(D,Id,Q0,U0,V0);
            return Section(Q0,U0,V0);
        };
        if(Q>D.Axle) return FCoupePress{Id}.Join(D,Q,U,V,Stock);
        return Stock(Q,U,V);
    }
    FVector Section(double Q,double U,double V=1.) const
    {
        const bool Front=Q>0.;
        const double At=FMath::Abs(Q), T=FMath::Abs(U), E=Front?D.Nose:D.Tail;
        const double Run=E-D.Axle-41.;
        const double Travel=Sat((At-D.Axle-41.)/Run), Over=Ease(Travel);
        const double Arch=Bell((At-D.Axle)/60.);
        const BodyBuck::FSection Loft=D.Sections.At(Q);
        const double Low=Sq(1.-V);
        const double Sweep=Sat((Q+D.Axle)/(2.*D.Axle));
        const double Sculpt=Id==0 ?
            -1.46*Bell((V-(.79-.61*Ease((Q+91.)/97.)))/.204)*Bell((Q+39.)/59.)
            +1.11*Bell((V-.18)/.135)*Bell((Q+20.)/64.) :
            Id==1 ? -.8*Bell((V-.43)/.25)*Bell((Q+20.)/72.)
            +1.66*Bell((V-.19)/.098)*Bell(Q/81.) :
            1.21*Bell((V-.788+.077*Sweep)/.054)*Bell((Q+10.)/142.)
            -1.18*Bell((V-.49)/.28)*Bell((Q+12.)/83.)+1.02*Bell((V-.22)/.092)
            +1.22*Arch*Bell((V-.731)/.195);
        const double Corner=(Front?(Id==0?3.98:2.6):(Id==2?3.19:5.04))*Sq(Travel);
        const double ScallopLine=.743-.561*Ease((Q+78.)/63.);
        const double ScallopFade=Ease((Q+101.)/18.)*Ease((-12.-Q)/25.);
        const double SideBreak=Id==0?.62*Bell((V-.756)/.09)*Bell((Q+42.)/89.)+
            ( .29*Bell((V-ScallopLine-.016)/.057)
             -1.68*Bell((V-ScallopLine+.057)/.114))*ScallopFade:
            Id==1?1.58*Bell((V-.747)/.104)*Bell(Q/98.)-1.1*Bell((V-.211)/.069)*Bell(Q/84.):
            1.24*Bell((V-.706-.026*Sweep)/.099)*Bell((Q-15.)/158.)-1.06*Bell((V-.31)/.117)*Bell(Q/74.);
        // Stamped shoulder/slab differences are carried by the base
        // section, not a strip on top of it. The raised S650 quarter
        // runs forward from the rear arch and disappears into the door.
        const double Swage=Id==0 ?
            -1.28*Bell((V-(.36+.37*Ease((-Q-31.)/78.)))/.16)*Bell((Q+27.)/61.)*(1.-Arch)
            +.91*Bell((V-.78)/.134)*Bell((Q+105.)/42.) :
            Id==1 ? -1.10*Bell((V-.82)/.16)*Bell(Q/61.)*(1.-Arch)
                +1.04*Bell((V-.545)/.287)*Bell((Q-91.)/58.) :
                1.31*Bell((V-(.705+.112*Ease((-Q-43.)/72.)))/.105)*Bell((Q+88.)/68.)
                -.88*Bell((V-.573)/.145)*Bell((Q+5.)/78.)*(1.-Arch);
        const double Waist=Id==0 ? 3.16*Ease((Q-D.Cowl)/21.)*Ease((103.-Q)/28.)
            *Ease((V-.653)/.192) : 0.;
        const double W=-Waist+Loft.Span
            *(1.-.061*Low-.047*Sq(Sq(Sq(V)))-.019*Bell((V-.43)/.23)*(1.-Arch)
              +.011*Bell((V-.726)/.14)*(1.-Arch))+(Sculpt+SideBreak+Swage)*(1.-Over)-Corner*Sq(Sq(T));
        const double Chin=Front ? (Id==0 ? 9.*Bell(T/.26)*Ease(V) : Id==1 ? 5.*V : 1.1*V)
                                : (Id==2 ? -6.5*Bell((V-.73)/.16):0.);
        // The pressed return under each boot lid wraps into the flanks.
        // A90: the quarter lamp is a short hooked extension of a long
        // undercut. RZ34: a stepped black band between painted shoulders.
        // S650: two sloping sheets meet along a recessed full-width crease.
        // Front folds have different jobs: a peaked A90 wing return,
        // the upright end of a Z splitter, and a slash across the S650
        // lower cheek that joins the corner inlet to the dark grille.
        const double Return=Front?
            Id==0 ? 1.93*Bell((T-.812)/.19)*Bell((V-.592)/.134)
                -2.01*Bell((T-.367+.112*V)/.092)*Bell((V-.457)/.255)
                -1.44*Bell((V-.526-.097*T)/.056)*Bell((T-.537)/.19):
            Id==1 ? -1.24*Bell((T-.834)/.048)*Bell((V-.275)/.24)
                +.88*Bell((T-.695)/.154)*Bell((V-.266)/.217):
                1.46*Bell((V-.352-.153*Ease((T-.489)/.454))/.132)*Ease((T-.412)/.279)
                -1.06*Bell((V-.464+.119*Ease((T-.459)/.286))/.117)*Bell((T-.703)/.329) :
            Id==0?
            2.47*Bell((V-.777)/.093)*Bell((T-.55)/.379)
            +2.36*Bell((T-(.945-.042*Ease((V-.45)/.28)))/.038)*Bell((V-.555)/.22)
            -2.3*Bell((T-.597)/.138)*Bell((V-.484)/.166) :
            Id==1?2.6*Ease((V-.611)/.082)*Ease((.938-V)/.069)*Ease((1.-T)/.063)
            -1.65*Bell((V-.583)/.056)*Ease((1.-T)/.14):
            4.8*Bell((V-.768+.025*Sq(T))/.083)*Ease((1.-T)/.21)
            -1.45*Bell((V-.949)/.045)*Ease((1.-T)/.054);
        const double Rolloff=(Front?(Id==2?9.5:Id==1?11.:11.):(Id==2?4.8:Id==1?9.:10.))*Sq(T)
            +(Front?(Id==2?12.:Id==1?12.:13.5):(Id==2?13.3:Id==1?16.4:13.5))*Sq(Sq(Sq(T)));
        const double Cove=Front ?
            Id==0 ? 1.87*Bell((V-.58)/.128)*Bell((T-.64)/.245) :
            Id==1 ? 1.17*Bell((V-.62)/.19)*Bell((T-.58)/.3) :
                    2.47*Bell((V-.49)/.15)*Bell((T-.67)/.42)
            : (Id==0 ? 4.8 : 2.6)*Bell((V-.47)/.11);
        // Draw the headlamp ends back into the fender and lift
        // the shoulders away from the centre of the grille.
        const double BrowSweep=Front ? (Id==0 ? 3.12 : Id==1 ? 8.29 : 1.66)
            *Ease((V-.52)/.41)*Ease((T-.34)/.49) : 0.;
        const double LampWrap=(Front?(Id==0?5.7:Id==1?8.1:6.5):Id==0?9.1:Id==1?5.3:6.9)
            *Ease((T-.739)/.26)*Bell((V-.791)/.242);
        const double Break=Front?(Id==1?3.88*Bell((V-.361)/.207):Id==2?3.1*Bell((V-.46)/.17):2.7*Low)
            :(Id==2?8.35:Id==1?9.65:7.81)*Low+4.18*Sq(Sq(Sq(V)));
        const double EndTuck=Rolloff+4.*Low+4.*Sq(V)-Chin+Cove+BrowSweep+LampWrap+Break;
        // Sectioned faces of the fastback turn in at the trunk and
        // below the lower apron; the Z sill continues into a rounded
        // bumper rather than ending on a vertical extruded square.
        // S650: the lid face between the lamps is a shallow, painted
        // panel carrying the pony (rear photos, 2024 EcoBoost/GT). A
        // 10.8 cm pocket sat in shade and read as a grey insert.
        const double RearValance=Front ? 0. :
            (Id==2 ? 3.2*Bell((V-.665)/.188)*Bell(T/.65) + 3.1*Low*Sq(T) :
             Id==1 ? 2.4*Bell((V-.72)/.15)*Bell(T/.81)+3.8*Low*Sq(T) :
                     3.1*Bell((V-.495)/.26)*Bell(T/.88)+3.9*Low*Sq(T));
        // Former smoothstep moved farther than a section advanced on
        // the short A90 nose: longitudinal rows reversed and the wing
        // turned inside out at the headlamp. Keep dX/dQ positive.
        const double Ax=Q+(Front?-1.:1.)*FMath::Pow(Travel,1.125)*
            DrawLimit(EndTuck+RearValance+Return,.831*Run);
        // Three bonnets, three different front rails. The centre dome
        // dies away BEFORE the lamps. Carrying it and a second wing
        // peak over the whole vertical fascia bent the optics and grille.
        const double Dome=Id==2 ?
            1.46*Ease((.58-T)/.29):
            Id==1 ? 1.86*Bell(T/.42):
                1.38*Bell(T/.415);
        const double PowerBulge=Dome*Ease(Q/82.)*Ease((D.Nose-Q)/(Id==2?45.:58.));
        const double Wing=Front ? Bell((T-.79)/(Id==0?.285:Id==2?.236:.226)) : Bell((T-.81)/.184);
        const double EdgeDrop=Id==2?3.98:5.;
        const double Clamshell=1.-(Id==0?.23:Id==1?.34:0.)*Bell((Q-111.)/48.)*Ease((Q-D.Cowl)/20.);
        const double Crown=Loft.Ridge*Wing*Clamshell-EdgeDrop*Sq(Sq(Sq(T)))+PowerBulge;
        const double BrowLift=Front ? (Id==0?1.63:Id==1?2.51:.85)
            *Over*Ease((T-.363)/.515) : 0.;
        const double DeckFall=Front ? 0. : (Id==2?1.2:Id==1?1.9:3.)*
            Over*Bell((T-.84)/.20);
        // The integrated A90 ducktail is a broad, shallow lift that
        // blends into both shoulders before it reaches the tail lamps.
        const double HatchRise=Id==0 && !Front ? 6.15*Bell((Q+D.Tail-3.8)/25.7)
            *Sq(1.-Sq(Sat(T/.68))) : 0.;
        // Isolate the three outboard and centre lines in the hood/deck
        // section: double haunch, crowned long nose, sprung fastback.
        const double HoodDeck=Front ? (Id==0 ?
                -.22*Bell((T-.49)/.26)*Bell((Q-138.)/58.) :
                Id==1 ? -1.22*Bell(T/.463)*Bell((Q-154.)/42.) :
                .61*Bell((T-.69)/.22)*Bell((Q-155.)/47.)) :
            (Id==0 ? 1.02*Bell((T-.72)/.18)*Bell((Q+154.)/36.) :
                Id==1 ? -1.01*Bell((T-.47)/.375)*Bell((Q+207.)/33.) :
                1.27*Bell((T-.76)/.19)*Bell((Q+160.)/46.));
        const double H=Loft.Z+Crown+BrowLift-DeckFall+HatchRise+HoodDeck;
        const double Heel=Front?(Id==2?2.11:1.33)*Sq(Travel):
            Sq(Travel)*(1.26+(Id==2?10.6:Id==1?8.83:8.81)*Sq(T));
        const FVector P=BodyBuck::JoinGlass({Ax,U*W,FMath::Lerp(14.+Heel,H,V)},
            Id,D,Q,U,V,Opening,Loft.Z,H);
        return Front?P:LicenseReturn(P,D,Id,Travel);
    }
    // Tire travel is predominantly vertical: retain the wheel-arch
    // endpoints and add room at the crown, not a larger circular hole.
    static double ArchRise(double Angle)
    {
        return 1.14*Sq(Sq(FMath::Sin(Angle)));
    }
    static constexpr double Opening=.89;
    // Lower valance joint is continuous through the corner. Matching
    // the end height to the side helps avoid a second upward notch.
    double CornerJoint() const { return Id==0?.231:Id==1?.241:.229; }
    void Shell()
    {
        // Treat the bonnet and wing as one strip around the clamshell
        // edge. R=1 is the shared row where the upper skin meets the side.
        constexpr double InsetStart=.852,InsetEnd=1.156,InsetTip=92.7;
        constexpr int InsetColumns=34;
        const auto Garnish=[&](double S,double Start,double End,auto Limits) {
            constexpr int Rows=19,Cols=InsetColumns;
            const bool DeckSide=End<=1.;
            const auto Profile=[&](double R,double Across) {
                const double T=Sat((R-InsetStart)/(InsetEnd-InsetStart));
                const double Width=2.20*FMath::Pow(Sat(4.*T*(1.-T)),.72);
                return InsetTip-19.16*T+Across*Width;
            };
            const auto Coord=[&](double Q,double R) {
                return FVector(Q,S*FMath::Min(R,1.),1.-FMath::Max(0.,R-1.));
            };
            for(bool Aft:{false,true})
            {
                PressPanel(*this,DeckSide?EPressFace::Deck:EPressFace::Side,Rows,Cols,
                    [&](int J,int K) {
                        const double R=FMath::Lerp(Start,End,J/double(Rows-1));
                        const FVector2D Span=Limits(R);
                        const double U=(S>0.?K:Cols-1-K)/double(Cols-1);
                        return Coord(Aft?FMath::Lerp(Span.X,Profile(R,-1.),U):
                            FMath::Lerp(Profile(R,1.),Span.Y,U),R);
                    },Paint);
            }
            // The leading roll and the rear edge both descend into the
            // same closed insert. Taper the floor to zero at both tips.
            const auto Section=[&](double Left,double Right,double Low,double High,FColor Colour) {
                constexpr int Samples=5;
                M.Patch(Rows,Samples,[&](int J,int K) {
                    const double R=FMath::Lerp(Start,End,J/double(Rows-1));
                    const double U=(S>0.?K:Samples-1-K)/double(Samples-1);
                    const FVector C=Coord(Profile(R,FMath::Lerp(Left,Right,U)),R);
                    const double T=Sat((R-InsetStart)/(InsetEnd-InsetStart));
                    const double Bevel=FMath::Lerp(Low,High,Ease(U));
                    const double Sink=Ease(6.*T)*Ease(6.*(1.-T))*Bevel;
                    const double Angle=1.56*Ease((R-.941)/.101);
                    const FVector Out=Z*FMath::Cos(Angle)+S*Y*FMath::Sin(Angle);
                    return Skin(C.X,C.Y,C.Z)-Out*Sink;
                },Colour);
            };
            Section(-1.,-.61,0.,.32,Paint);
            Section(-.61,-.39,.32,1.0,Hide);
            Section(-.39,.39,1.0,1.0,Inlet);
            Section(.39,.61,1.0,.32,Hide);
            Section(.61,1.,.32,0.,Paint);
        };
        // Hood, rear deck and shoulder strips terminate on the glazing.
        const auto Deck=[&](double L,double R,double U,double V,int32 Rows,int32 Cols) {
            PressPanel(*this,EPressFace::Deck,Rows,Cols,[&](int J,int K) {
                return FVector(FMath::Lerp(R,L,double(J)/(Rows-1)),FMath::Lerp(U,V,double(K)/(Cols-1)),1.);
            },Paint);
        };
        Deck(-D.Tail,-D.Hatch,-1.,1.,21,49);
        if(Id==0)
        {
            // Use the same stations as the two garnish patches at the seam.
            Deck(D.Cowl,InsetTip,-InsetStart,InsetStart,InsetColumns,49);
            Deck(InsetTip,D.Nose,-InsetStart,InsetStart,InsetColumns,49);
            for(double S:{-1.,1.})
                Garnish(S,InsetStart,1.,[&](double){return FVector2D(D.Cowl,D.Nose);});
        }
        else if(Id==1) Deck(D.Cowl,D.Nose,-1.,1.,42,49);
        else
        {
            // The S650 extractor interrupts the hood skin instead of
            // painting vents on a flat sheet. The real unit is shallow.
            const double L=D.Nose-50.08, R=L+22.1, U=.347;
            Deck(D.Cowl,L,-1.,1.,26,65);
            Deck(R,D.Nose,-1.,1.,29,65);
            Deck(L,R,-1.,-U,14,29);
            Deck(L,R,U,1.,14,29);
            // The GT's extractor has a rolled, tapered shoulder,
            // a central rib and slats, not a square black opening.
            const auto Edge=[&](int K,bool Outside) {
                const double A=K*(UE_DOUBLE_PI/32.);
                const double Q=FMath::Cos(A), H=FMath::Sin(A);
                if(Outside) {
                    const double Rho=FMath::Max(FMath::Abs(Q),FMath::Abs(H));
                    return FVector((L+R)*.5+(R-L)*.5*Q/Rho,U*H/Rho,1.);
                }
                const FVector2D UV=ApertureRay(Q,H,.253);
                return FVector((L+R)*.5+10.12*UV.X,.319*(1.-.046*UV.X)*UV.Y,1.);
            };
            PressPanel(*this,EPressFace::Deck,4,64,[&](int J,int K){
                return FMath::Lerp(Edge(K,true),Edge(K,false),J/3.);
            },Paint,true);
            M.Patch(5,64,[&](int J,int K){
                constexpr double Lift[]={.0,.42,.95,.82,-1.73};
                constexpr double Fraction[]={1.,.986,.941,.917,.866};
                const FVector UV=Edge(K,false);
                return Skin(FMath::Lerp((L+R)*.5,UV.X,Fraction[J]),UV.Y*Fraction[J])+Z*Lift[J];
            },Black,true);
            M.Patch(9,27,[&](int J,int K){
                return Skin(FMath::Lerp(R-.83,L+.83,J/8.),.316*(K/13.-1.))-Z*1.69;
            },Inlet);
            for(int J=0;J<5;++J) M.Patch(4,25,[&](int I,int K){
                const double H=K/12.-1.;
                return Skin(L+4.54+J*3.46-I*.62,(.283-.005*J)*H)+Z*(.58-.49*I-.13*Sq(H));
            },FColor(49,52,55,151));
            for(int J=0;J<6;++J) M.Rod(Skin(L+1.48+J*3.17,0.)+Z*.57,
                Skin(L+1.48+(J+1)*3.17,0.)+Z*.57,.58,Black,6);
        }
        for(double S:{-1.,1.})
        {
            Deck(-D.Hatch,D.Cowl,S>0.?Opening:-1.,S>0.?1.:-Opening,58,7);
            const auto SidePanel=[&](auto At,int Count,bool Well,bool RearCorner=false) {
                const auto SideAt=[&](int K,double V) {
                    const FVector2D Line=At(S>0.?K:Count-1-K);
                    const double H=Section(Line.X,S).Z;
                    return FVector(Line.X,S,FMath::Lerp((Line.Y-14.)/(H-14.),1.,V));
                };
                const auto Edge=[&](int K,double V) {
                    const FVector P=SideAt(K,V);
                    return Skin(P.X,P.Y,P.Z);
                };
                if(RearCorner) {
                    // The rear undertray does not end at the body corner.
                    // Turn the same joint back along the flank in the
                    // original panel topology; no extra overlay sheet.
                    const auto TrayJoint=[&](int K){
                        const double U=(S>0.?1.-K/double(Count-1):K/double(Count-1));
                        const double Joint=CornerJoint();
                        return FMath::Lerp(.015,Joint,Ease((U-.032)/.968));
                    };
                    PressPanel(*this,EPressFace::Side,19,Count,[&](int J,int K){
                        return SideAt(K,FMath::Lerp(1.,TrayJoint(K),J/18.));
                    },Paint);
                    PressPanel(*this,EPressFace::Side,7,Count,[&](int J,int K){return SideAt(K,TrayJoint(K)*(1.-J/6.));},Carbon);
                    return;
                }
                if(!Well) {
                    PressPanel(*this,EPressFace::Side,22,Count,[&](int J,int K){return SideAt(K,1.-J/21.);},Paint);
                    return;
                }
                PressArch(*this,Count,[&](int K){return SideAt(K,0.);});
                // The lip sits flush with the fender. Inside it a
                // steered front wheel needs room both at the inside
                // shoulder and at the crown under suspension load.
                const bool Steered=Edge(0,0.).X>0.;
                const double TubY=S*(Steered?48.6:54.);
                M.Patch(Steered?4:3,Count,[&](int J,int K){
                    const FVector A=Edge(K,0.);
                    if(J==0) return A;
                    if(J==1) return A-S*Y*1.2;
                    if(Steered && J==2) {
                        const double Rise=Sat((A.Z-D.FrontR)/(D.FrontR+3.65));
                        return A-S*Y*9.5+Z*(2.85*Rise);
                    }
                    return FVector(A.X,TubY,A.Z);
                },Black);
                M.Patch(2,Count,[&](int J,int K) {
                    const FVector A=Edge(K,0.);
                    return FVector(A.X,TubY,J?13.25:A.Z);
                },Inlet);
            };
            double Last=-D.Tail;
            constexpr double FrontDoorBottom=.142, RearDoorBottom=.252;
            const auto FrontJamb=[](double V) {
                const double T=Sat((V-.105)/.895);
                return 49.5-5.*T+2.2*FMath::Sin(T*UE_DOUBLE_PI);
            };
            const auto RearJamb=[](double V) {
                struct FPick { double X,Q; };
                static constexpr FPick Picks[]={
                    {.105,-49.5},{.27,-57.},{.55,-76.},{.81,-84.},{1.,-79.}
                };
                return BodyBuck::TStation<FPick>(Picks,UE_ARRAY_COUNT(Picks),V).Read(&FPick::Q);
            };
            const auto SupraDoorSide=[&](double End) {
                constexpr double HalfGap=.2;
                constexpr double BottomGap=.00525;
                const auto Span=[&](double V,int K) {
                    const double Edges[]={Last,RearJamb(V)-HalfGap,RearJamb(V)+HalfGap,
                        FrontJamb(V)-HalfGap,FrontJamb(V)+HalfGap,End};
                    return Edges[K];
                };
                const auto Bottom=[&](int First,double U) {
                    if(First==2) return FMath::Lerp(RearDoorBottom,FrontDoorBottom,U);
                    return First<2?RearDoorBottom:FrontDoorBottom;
                };
                const auto Panel=[&](double Top,int Rows,int First,int Cols,bool bAbove) {
                    PressPanel(*this,EPressFace::Side,Rows,Cols,[&](int J,int K){
                        const double U=(S>0.?K:Cols-1-K)/double(Cols-1);
                        const double Line=Bottom(First,U);
                        const double V=bAbove
                            ? FMath::Lerp(Top,Line+(First==2?BottomGap:0.),J/double(Rows-1))
                            : FMath::Lerp(Line,0.,J/double(Rows-1));
                        const double Q=FMath::Lerp(Span(V,First),Span(V,First+1),U);
                        return FVector(Q,S,V);
                    },Paint);
                };
                for(int First:{0,2,4}) {
                    const double Top=First==4?2.-InsetEnd:1.;
                    Panel(Top,32,First,25,true);
                    Panel(0.,6,First,25,false);
                }
                M.Patch(4,25,[&](int J,int K) {
                    const double U=(S>0.?K:24-K)/24.;
                    const double Fraction[]={1.,.78,.22,0.};
                    const double V=Bottom(2,U)+BottomGap*Fraction[J];
                    const double Q=FMath::Lerp(Span(V,2),Span(V,3),U);
                    const double Depth=(J==1 || J==2)?.26:0.;
                    return Skin(Q,S,V)-S*Depth*Y;
                },Hide);
                Garnish(S,1.,InsetEnd,[&](double R){return FVector2D(Span(2.-R,4),End);});
                for(int First:{1,3}) {
                    Panel(0.,6,First,2,false);
                    // Two cut edges and the recessed dark face between them.
                    M.Patch(32,4,[&](int J,int K) {
                        const double Line=Bottom(First,0.);
                        const double V=FMath::Lerp(1.,Line,J/31.);
                        const int Col=S>0.?K:3-K;
                        const double Q=Span(V,First+(Col>=2?1:0));
                        const double Depth=(Col==1 || Col==2)?.26*Ease((V-Line)/BottomGap):0.;
                        return Skin(Q,S,V)-S*Depth*Y;
                    },Hide);
                }
            };
            const auto Straight=[&](double End) {
                if(Id==0 && Last<0. && End>0.) SupraDoorSide(End);
                else SidePanel([&](int K){return FVector2D(FMath::Lerp(Last,End,K/39.),14.);},
                    40,false,Last==-D.Tail);
                Last=End;
            };
            for(double Axle:{-D.Axle,D.Axle})
            {
                const double R=Axle<0.? D.RearR : D.FrontR;
                const double Arc=R+3.65;
                Straight(Axle-Arc-.95);
                SidePanel([&](int K){
                    // Subdivide the two returns below hub height. Going
                    // straight from the sill to the hub in one 20 cm
                    // diagonal folded the curved shoulder into a fan.
                    const double Step=Sat((FMath::Abs(K-30)-24.)/6.);
                    // Six nearly equidistant returns on the GT land
                    // directly on the 21 horizontal side bands. Stagger
                    // the intervening samples, not the lip or its ends.
                    const double Fall=Step+(Id==2 && Axle>0.?-.078*Step*(1.-Step):0.);
                    const double A=FMath::Clamp(K-6,0,48)*UE_DOUBLE_PI/48.;
                    return FVector2D(Axle-(Arc+.95*Fall)*FMath::Cos(A),
                        FMath::Lerp(R+Arc*FMath::Sin(A)+ArchRise(A),14.,Fall));
                },61,true);
                Last=Axle+Arc+.95;
            }
            Straight(D.Nose);
            // Tapered rocker, mirror foot seated in the upper door,
            // two-piece mirror shell and recessed reflective insert.
            SillLip(*this,Id,S);
            MirrorAssembly(M,Id,Skin(Windows[Id].Foot-1.,S,.961),S,Paint);
            const FVector Latch=Skin(Windows[Id].Post+(Id==1?1.5:Id==2?13.:7.),S,Id==1?.815:.829);
            if(Id==1) {
                M.Oval(Latch,{3.8,1.25,7.9},Hide,14);
                M.Rod(Latch+Y*S-Z*5.7+X*1.44,Latch+Y*S+Z*6.34-X*.97,1.65,Steel,12,.84);
            } else {
                const double Grow=Id==2?1.42:1.;
                M.Oval(Latch,{8.5*Grow,1.2,2.},Black,12);
                M.Oval(Latch+S*Y,{7.2*Grow,1.3,1.35},Paint,12);
            }
            if(Id!=0) for(double End:{-1.,1.})
            {
                M.Patch(2,36,[&](int J,int K){
                    const double U=K/35.;
                    const double Q=End<0.? Windows[Id].Post-3.-6.*FMath::Sin(U*UE_DOUBLE_PI)
                        +(Id==1?25.:Id==2?16.:20.)*Sq(1.-U):
                        Id==1?57.+3.5*FMath::Sin(U*UE_DOUBLE_PI)-5.5*Sq(U):D.Cowl-4.*U;
                    return Skin(Q+.38*J,S,.105+.895*U)+S*Y*.24;
                },Black);
            }
            if(Id!=0) M.Patch(2,46,[&](int J,int K){
                const double Start=Windows[Id].Post-3.+(Id==1?25.:16.);
                const double End=Id==1?57.:D.Cowl;
                return Skin(FMath::Lerp(Start,End,K/45.),S,.105+.0055*J)+S*Y*.25;
            },Black);
            if(Id==0)
            {
                // On the clamshell the parting line crosses the wing
                // *below* its crown. It stops and restarts at the arch.
                const auto Split=[&](double Q1,double Q2,double H1,double H2) {
                    M.Patch(2,26,[&](int J,int K){
                        const double T=(S>0.?K:25-K)/25.,Q=FMath::Lerp(Q1,Q2,T);
                        const double H=FMath::Lerp(H1,H2,T)+.44*(J-.5);
                        double Lo=.58,Hi=1.;
                        for(int I=0;I<12;++I){
                            const double V=.5*(Lo+Hi);
                            if(Skin(Q,S,V).Z<H) Lo=V; else Hi=V;
                        }
                        return Skin(Q,S,.5*(Lo+Hi))+.192*S*Y;
                    },Black);
                };
                Split(D.Nose,144.3,66.33,66.81);
                const double End=FrontJamb(.74);
                Split(102.9,End,68.14,Skin(End,S,.74).Z);
            }
            else if(Id==1)
            {
                // Quarter marker and vertical inset handle on the Z.
                M.Patch(4,17,[&](int J,int K){
                    const double U=K/16.;
                    return Skin(-D.Axle-42.-12.*U,S,.679+.015*J+.014*U)+Y*S*.38;
                },FColor(128,14,22,101));
            }
            else
            {
                M.Patch(17,4,[&](int J,int K){
                    const double T=J/16.;
                    return Skin(D.Axle+70.4-29.9*T+2.2*K,S,.264+.161*T)+Y*S*.25;
                },FColor(183,89,17,87));
                M.Patch(17,4,[&](int J,int K){
                    const double T=J/16.;
                    return Skin(-D.Axle-45.6+4.1*T-.6*K,S,.271+.155*T)+Y*S*.32;
                },Ruby);
                // 5.0 lettering behind the front wheel, read from outside.
                const auto Flank=[&](double A,double H) {
                    const double Q=81.+S*A;
                    return Skin(Q,S,(69.+H-14.)/(Section(Q,S).Z-14.))+S*Y*.32;
                };
                const auto Text=[&](std::initializer_list<FVector2D> Path) {
                    for(auto P=Path.begin();P+1!=Path.end();++P)
                        M.Line(Flank(P->X,P->Y),Flank((P+1)->X,(P+1)->Y),S*Y,.92,Black);
                };
                Text({{-2.2,1.7},{-5.4,1.7},{-5.4,.1},{-2.2,.1},{-2.2,-1.7},{-5.6,-1.7}});
                Text({{-.9,-1.6},{.2,-1.6}});
                Text({{1.6,1.7},{5.2,1.7},{5.2,-1.7},{1.6,-1.7},{1.6,1.9}});
                if(S<0.) M.Patch(2,44,[&](int J,int K){
                    const double Theta=K*UE_DOUBLE_PI/22.;
                    const double Radius=7.98+.39*J;
                    const double Q=-D.Axle-45.6+Radius*FMath::Cos(Theta);
                    const double H=(84.3+Radius*FMath::Sin(Theta)-14.)/(Section(Q,S).Z-14.);
                    return Skin(Q,S,H)+S*Y*.27;
                },Hide,true);
            }
            // The liftback and the conventional trunk expose different
            // lengths of painted return past the base of the backlight.
            const auto ReturnLine=[&](double T){
                const double Q=FMath::Lerp(-D.Hatch,-D.Tail+3.,T);
                const double U=Id==0?.712-.222*Ease(T):Id==1?.772-.155*Ease(T):.689-.175*Sq(T);
                return Skin(Q,S*U)+Z*.145;
            };
            for(int J=0;J<41;++J) M.Line(ReturnLine(J/41.),ReturnLine((J+1.)/41.),Z,.328,Black);
            // The arch reveal follows the true wheel boundary rather than
            // a painted torus. A narrow hem turns inward from its edge.
            for(double Axle:{-D.Axle,D.Axle})
            {
                const double R=Axle<0.?D.RearR:D.FrontR;
                M.Patch(4,49,[&](int J,int K){
                    const double Radius=R+3.65+(J==0?.0:J==1?.41:J==2?1.27:2.3);
                    const double Theta=K*UE_DOUBLE_PI/48.;
                    const double Q=Axle-Radius*FMath::Cos(Theta);
                    const double V=(R+Radius*FMath::Sin(Theta)+ArchRise(Theta)-14.)/(Section(Q,S).Z-14.);
                    return Skin(Q,S,V)+S*Y*(J==0?.0:J==1?.47:J==2?.36:.02);
                },Paint);
            }
            // The long parting line turns around the front corner
            // and meets the same cut as the transverse seam.
            if(Id!=0) {
                M.Patch(2,66,[&](int J,int K){
                    const double T=K/65.;
                    const double U=Id==1?.771-.0599*T:.809+.0285*T;
                    return Skin(FMath::Lerp(D.Cowl,D.Nose,T),(S*U+.0039*(J-.5)))+.157*Z;
                },FColor(35,38,41,161));
                M.Patch(2,19,[&](int J,int K){
                    const double T=(S>0.?K:18-K)/18.,Q=FMath::Lerp(D.Nose,D.Axle+18.7,T);
                    const double H=(Id==1?69.06:69.48)+.67*T+.32*(J-.5);
                    double L=.61,R=1.;
                    for(int I=0;I<12;++I){
                        const double V=.5*(L+R);
                        if(Skin(Q,S,V).Z<H) L=V; else R=V;
                    }
                    return Skin(Q,S,.5*(L+R))+.19*S*Y;
                },Black);
            }
            {
                // Bumper interface ends at the arch, not the ground.
                M.Patch(2,16,[&](int J,int K){
                    const double U=K/15., V=.514+.126*U+.006*J;
                    const double R=D.RearR;
                    // Terminate on the *local* fender silhouette. Using
                    // the taller deck on the axle put the end of this
                    // seam inside the arch on a low A90 nose.
                    double ArchX=D.Axle+R;
                    for(int I=0;I<3;++I) {
                        const double H=Section(-ArchX,S).Z;
                        const double T=Sat((14.+(H-14.)*V-R)/(R+3.65));
                        ArchX=D.Axle+(R+3.65)*FMath::Sqrt(Sat(1.-Sq(T)));
                    }
                    const double Q=-FMath::Lerp(D.Tail,ArchX+1.12,U);
                    return Skin(Q,S,V)+.19*S*Y;
                },Hide);
            }
        }
        Apron(*this,1.76);
        M.Loft({{-D.Axle-D.RearR-4.63,51.,12.,16.},{-D.Axle,53.,12.,16.},{0.,75.,12.,16.},
            {D.Axle,47.,12.,16.},{D.Axle+D.FrontR+4.63,48.,12.,16.}},Black,.23,16);
    }

    void Canopy()
    {
        const FColor RoofColour=Id==1 ? Black : Paint;
        const auto& Fit=BodyBuck::GlassFit[Id];
        const auto Roof=[&](double T,double U) {
            // The windshield header and hatch header curve toward
            // the pillars. A flat end plane left a vertical cut into
            // the roof in side view, especially on the short coupe.
            const double Cross=Sq(U);
            const double Q=FMath::Lerp(-D.Crown,D.Brow,T)+Fit.Header(T,U);
            // On the A90 the double bubble runs longitudinally and
            // blends out toward the windscreen and liftback header.
            const double Bubble=Id==0 ? 1.45*Bell(U/.29)*Sq(FMath::Sin(T*UE_DOUBLE_PI*.5)) : 0.;
            // Profile references put the ridge farther forward on
            // the Z and Mustang than on the shorter Supra cabin. Move
            // the crown without moving either glazing seam endpoint.
            const double Ridge=Id==0?.55:Id==1?.73:.688;
            const double Rise=T<Ridge ? (Ridge-T)/Ridge : (T-Ridge)/(1.-Ridge);
            const double WidthBow=Id==1?1.34:Id==2?1.62:2.;
            return FVector(Q,U*(D.Eave+WidthBow*FMath::Sin(T*UE_DOUBLE_PI)),
                D.Height-((Id==1&&T>Ridge?2.85:Id==0?3.27:4.05)+1.73*Cross)*Sq(Rise)-3.08*Cross-1.98*Sq(Cross)-Bubble);
        };
        M.Patch(20,29,[&](int J,int K){return Roof(1.-J/19.,K/14.-1.);},RoofColour);
        M.Patch(15,23,[&](int J,int K){return Roof(J/14.,K/11.-1.)-Z*.84;},Fabric);
        // A90 side profiles put the backlight below its header-to-deck
        // chord. Fade the measured profile change into the C-pillar.
        const auto BacklightDrop=[&](double V){
            return Id==0?2.2*4.*V*(1.-V)*(1.-.76*Ease((V-.55)/.32)):0.;
        };
        for(double S:{-1.,1.})
        {
            const auto Rail=[&](double T,double Side) {
                return Skin(FMath::Lerp(-D.Hatch,D.Cowl,T),Side*Opening);
            };
            const auto Wind=[&](double V,double U){
                const FVector Foot=Skin(S>0.? D.Cowl : -D.Hatch,U*Opening);
                const FVector TopPoint=Roof(S>0.?1.:0.,U);
                const double Rise=Fit.Rise(V,S>0.?1.:0.)-(S<0.?BacklightDrop(V):0.);
                return FMath::Lerp(Foot,TopPoint,V)+Z*Rise;
            };
            const auto Pane=[&](double V,double T) {
                const double Bow=Fit.Rise(V,T)-BacklightDrop(V)*(1.-Ease(T/.28));
                return FMath::Lerp(Rail(T,S),Roof(T,S),V)+Z*Bow+
                    S*Y*(1.7*4.*V*(1.-V)*4.*T*(1.-T));
            };
            SideLight(M,Glass,Id,S,Paint,Pane);
            if(Id==1)
            {
                // Bright blade over the side glass, carried down the
                // edge of the black hatch surround to the deck.
                const auto Blade=[&](double T) {
                    const double A=Sat(T/.52),B=Sat((T-.52)/.48);
                    return Pane(FMath::Lerp(.945,.03,B),FMath::Lerp(.86,.035,A))+S*Y*.35;
                };
                for(int K=0;K<60;++K)
                    M.Rod(Blade(K/60.),Blade((K+1)/60.),1.15,FColor(206,211,215,116),8);
                // Round Z medallion on the painted quarter.
                double V=.2,T=.32;
                for(int I=0;I<16;++I) {
                    const FVector P=Pane(V,T);
                    T=FMath::Clamp(T+.7*(-114.-P.X)/215.,.05,.6);
                    V=FMath::Clamp(V+.7*(102.5-P.Z)/38.,.02,.9);
                }
                const FVector Seat=Pane(V,T);
                FVector N=FVector::CrossProduct(Pane(V+.01,T)-Pane(V-.01,T),Pane(V,T+.01)-Pane(V,T-.01)).GetSafeNormal();
                if(N.Y*S<0.) N=-N;
                FVector R=(S*X-N*(S*N.X)).GetSafeNormal();
                FVector Up=FVector::CrossProduct(R,N); if(Up.Z<0.) Up=-Up;
                M.Rod(Seat-N*.5,Seat+N*.42,3.1,Steel,32);
                M.Rod(Seat,Seat+N*.55,2.65,Black,32);
                const auto Letter=[&](double A,double B,double C,double E,double W) {
                    const FVector O=Seat+N*.66;
                    M.Line(O+R*A+Up*B,O+R*C+Up*E,N,W,Bright);
                };
                Letter(-1.3,.95,1.7,.95,.45); Letter(1.3,.85,-1.3,-.85,.6); Letter(-1.7,-.95,1.3,-.95,.45);
            }
            if(S>0.) CabinMirror(M,Wind(.959,0.),Id);
            const auto Trim=[&](double V) {
                if(S>0.) return .963;
                if(Id!=0) return Id==1?.852:.766;
                // The lower corners turn in as the painted C-pillars
                // broaden. The glass is widest beneath the roof header.
                return .552+.064*FMath::Sqrt(Sat(V/.17))+.324*Ease(V/.74)
                    -.035*Ease((V-.85)/.15);
            };
            BodyBuck::LaminatedPane(Glass,20,43,[&](double V,double U){return Wind(V,S*Trim(V)*U);});
            BondedGlassMask(M,[&](double V,double U){return Wind(V,U*Trim(V));},S,
                S<0.?.087:.047,S<0.?.084:.071);
            for(double Side:{-1.,1.})
            {
                M.Patch(20,9,[&](int J,int K){
                    const double T=K/8., V=J/19.;
                    return Wind(V,Side*FMath::Lerp(Trim(V),1.,T))+Z*(.69*4.*T*(1.-T));
                },Id==0 && S>0. ? Black : RoofColour);
                for(int K=0;K<19;++K)
                    M.Rod(Wind(K/19.,Side*Trim(K/19.)),
                        Wind((K+1)/19.,Side*Trim((K+1)/19.)),.83,Black,6);
            }
            if(S<0.) RearStop(M,Stop,Wind,Id==1?.882:.864,Id==2?.343:.276);
            if(S<0.) for(int J=1;J<=9;++J)
            {
                const double V=.024+J*.09;
                M.Patch(2,27,[&](int R,int K){
                    return Wind(V+.0024*R,.94*Trim(V)*(K/13.-1.))-Z*.17;
                },FColor(94,70,54,175));
            }
            if(S>0.) BodyBuck::ParkedWipers(M,Wind,false);
            for(double V:{0.,1.})
            {
                for(int K=0;K<28;++K)
                {
                    M.Rod(Wind(V,Trim(V)*(K/14.-1.)),Wind(V,Trim(V)*((K+1)/14.-1.)),
                        V>0.?.53:.83,Black,6);
                }
            }
            for(int J=0;J<13;++J)
            {
                for(double T:{0.,1.})
                    M.Rod(Pane(J/13.,T),Pane((J+1)/13.,T),1.04,RoofColour,8);
            }
        }
    }
    // Fronts are a single pressing. The aft cladding is divided
    // into tiles; the outside of each follows the bumper, while
    // the inside turns back into the light or tailpipe aperture.
    void Face(bool Front);

    void AppendLegacySeatedLegs(FMesh* LegacyLegs)
{
        // Legs rest in the footwell; RoadSuit joins them to each
        // family-specific upper body at the seated pelvis.
        FMesh& Legs=LegacyLegs?*LegacyLegs:M;
        for(double S:{-1.,1.})
        {
            Legs.Rod({-39.,-37.+S*8.,44.},{5.,-37.+S*10.,53.},8.,Fabric,12);
            Legs.Rod({5.,-37.+S*10.,53.},{47.,-37.+S*9.,24.},6.3,Fabric,10);
            Legs.Oval({49.,-37.+S*9.,24.},{11.,5.,5.},Black,10);
        }
}

    void Cabin(FMesh* LegacyLegs=nullptr,FMesh* DriverSeat=nullptr,FMesh* OriginalToeBoard=nullptr)
    {
        const FColor Seat=Id==1 ? FColor(45,79,123,190) : Id==2 ? FColor(104,42,47,183) : Hide;
        const FColor Upholstery=Id==0?FColor(57,59,63,222):Id==1?FColor(33,44,65,218):FColor(76,40,46,214);
        // Open footwells, parcel shelf behind the seats, padded door liners.
        M.Loft({{-106.,52.,15.,78.},{-86.,52.,15.,76.},{-82.,63.,17.,69.}},Fabric,.24,16);
        M.Loft({{-90.,56.,15.,20.},{0.,79.,15.,20.},{84.,57.,15.,20.}},Fabric,.25,12);
        for(double S:{-1.,1.})
        {
            const double Y0=S*37.;
            M.Loft({{-81.,7.,17.,80.,S*70.},{-36.,5.,17.,80.,S*72.},
                {33.,5.,17.,81.,S*73.},{77.,6.,17.,77.,S*69.}},Hide,.38,12);
            M.Rod({-48.,S*70.,59.},{20.,S*70.,62.},2.5,Seat,10);
            M.Rod({1.,S*69.,72.},{14.,S*69.,75.},.9,Steel,10);
            FMesh& Bottom=(S<0.&&DriverSeat)?DriverSeat[0]:M;
            FMesh& Back=(S<0.&&DriverSeat)?DriverSeat[1]:M;
            Bottom.Loft({{-63.,18.,20.,39.,Y0},{-42.,23.,22.,40.,Y0},{-5.,23.,26.,41.,Y0},
                {0.,19.,32.,39.,Y0}},Seat,.43,20);
            const auto SeatBack=[&](double T,double U)
            {
                const double R=FMath::Abs(U);
                const double B=Id==2?20.7:Id==1?18.3:18.9;
                const double W=B+3.3*Bell((T-.67)/.19)-4.8*Sq(T);
                const double Cushion=3.5*Sq(R)+2.32*Bell((R-.782)/.169);
                return FVector(-48.-16.2*T+Cushion+1.3*Bell((T-.37)/.184),
                    Y0+W*U,38.3+T*(Id==2?50.8:48.7)-1.64*Sq(Sq(R)));
            };
            Back.Patch(23,27,[&](int J,int K){return SeatBack(J/22.,1.-K/13.);},Upholstery);
            Back.Patch(23,27,[&](int J,int K){return SeatBack(J/22.,K/13.-1.)-X*(8.+1.7*(1.-Sq(K/13.-1.)));},Hide);
            for(double Edge:{-1.,1.})
            {
                Back.Patch(23,9,[&](int J,int K){
                    const double U=K/8.;
                    return SeatBack(J/22.,Edge*(.66+.34*U))+X*(.23+1.55*FMath::Sin(U*UE_DOUBLE_PI));
                },Seat);
                Back.Patch(23,9,[&](int J,int K){
                    return SeatBack(J/22.,Edge*(1.-K/8.))-X*(8.*FMath::Sin(UE_DOUBLE_PI*.5*K/8.));
                },Hide);
                for(int J=0;J<22;++J)
                    Back.Rod(SeatBack(J/22.,Edge*.66)+.25*X,
                          SeatBack((J+1)/22.,Edge*.66)+.25*X,.116,Fabric,5);
                Back.Rod({-64.,Y0+Edge*5.7,85.},{-66.,Y0+Edge*5.7,102.},.70,Steel,8);
            }
            for(int Band=0;Band<3;++Band) {
                const double T=.215+Band*(Id==2?.228:.207);
                Back.Patch(3,22,[&](int J,int K){
                    const double U=1.17*(K/21.-.5);
                    return SeatBack(T+.024*Sq(U)+J*.007,U)+X*(J==1?.084:.205);
                },Id==2?FColor(67,40,43,178):Hide);
            }
            for(double T:{0.,1.})
                Back.Patch(6,27,[&](int J,int K){return SeatBack(T,K/13.-1.)-X*(J*1.5);},Seat);
            const double Head=Id==2?99.:Id==1?97.3:99.;
            Back.Loft({{-71.6,10.2,Head-7.,Head+7.1,Y0},{-69.5,13.2,Head-8.2,Head+8.2,Y0},
                {-62.1,12.,Head-8.0,Head+7.7,Y0},{-60.37,10.4,Head-6.9,Head+6.6,Y0}},Seat,.44,24);
            Back.Loft({{-60.3,9.65,Head-6.1,Head+6.1,Y0},{-59.87,8.9,Head-5.26,Head+5.31,Y0}},Upholstery,.54,20);
        }
        // A road fastback has a rear bench; the two-seaters instead
        // have a storage finish immediately behind the seat backs.
        if(Id==2)
        {
            for(double SeatY:{-28.,28.})
            {
                M.Loft({{-115.,17.,29.,60.,SeatY},{-110.,23.,28.,64.,SeatY},
                       {-95.,23.,25.,50.,SeatY},{-89.,18.,26.,38.,SeatY}},Seat,.33,18);
                M.Loft({{-117.,15.,60.,74.,SeatY},{-114.,16.,59.,74.5,SeatY},
                       {-109.,14.,59.,71.,SeatY}},Seat,.36,20);
            }
        }
        // Firewall and kick panels keep the footwells closed at full freelook.
        (OriginalToeBoard?*OriginalToeBoard:M).Loft({{55.,71.,15.,64.},{73.,60.,15.,67.}},Fabric,.25,20);
        DashboardPad(M,Id,Hide,[&](double U){return Skin(D.Cowl,U*Opening);});
        for(double S:{-1.,1.})
            M.Loft({{-75.,8.,15.,24.,S*65.},{10.,8.,15.,24.,S*67.},
                {54.,9.,15.,35.,S*64.},{72.,6.,15.,54.,S*60.}},Fabric,.38,12);
        for(double S:{-1.,1.})
        {
            M.Patch(2,30,[&](int J,int K) {
                const double Q=FMath::Lerp(-85.,D.Cowl,K/29.);
                return J ? Skin(Q,S*Opening) : FVector(Q,S*69.,79.);
            },Hide);
        }
        // Close the luggage shelf and the narrow returns up to the
        // C-pillars; no view from the backlight into the wheel wells.
        M.Patch(13,41,[&](int J,int K) {
            const double T=J/12., U=K/20.-1.;
            const FVector Front(-84.,U*69.,73.8-2.1*Sq(U));
            return FMath::Lerp(Front,Skin(-D.Hatch,U*Opening),T)-Z*(4.*T*(1.-T));
        },Fabric);
        for(double S:{-1.,1.})
            M.Patch(2,28,[&](int J,int K){
                const double T=K/27.;
                const FVector A=Skin(-D.Hatch,S*Opening);
                return J ? Skin(FMath::Lerp(-84.,-D.Hatch,T),S*Opening) :
                    FMath::Lerp(FVector(-84.,S*69.,71.7),A,T)-Z*(.114+4.*T*(1.-T));
            },Hide);
        // Console, gear gaiter, selector and twin cup wells.
        M.Loft({{-69.,10.,16.,43.},{-25.,11.,16.,47.},{8.,12.,16.,45.},
            {35.,14.,16.,61.},{51.,16.,16.,70.}},Hide,.36,12);
        for(double T:{-1.,1.})
            M.Rod({-37.,T*9.,46.},{12.,T*10.,45.},.55,Steel);
        for(double X0:{-26.,-15.})
        {
            M.Rod({X0,0.,45.7},{X0,0.,47.8},4.95,Hide,24);
            M.Rod({X0,0.,47.84},{X0,0.,47.98},4.35,Inlet,24);
        }
        if(Id==0)
        {
            M.Loft({{-2.,4.2,45.,49.},{3.,3.1,45.,52.},{8.,2.4,45.,48.}},Black,.38,12);
            M.Loft({{-.6,1.9,50.,58.},{3.,2.5,48.,58.},{5.,1.7,49.,56.}},Hide,.4,16);
            M.Rod({-.31,0.,54.},{-.39,0.,57.},.74,Steel);
            M.Oval({-3.,7.,46.9},{3.32,3.26,1.53},Steel,16);
            M.Oval({-3.,7.,47.68},{3.12,3.05,1.07},Screen,16);
        }
        else
        {
            M.Oval({5.,0.,45.},{7.,7.,4.},Black,12);
            ConsoleArt::SelectorBoot(M,{5.,0.,47.5},{4.24,0.,53.61},5.06,Id==1?Seat:Steel);
        }

        // Door-to-door fascia; a broad stitched bolster on the Z,
        // aluminium horizon in the Supra, double brow on the Mustang.
        const FColor Accent=Id==1?Seat:Id==0?FColor(122,127,132,110):FColor(89,96,102,95);
        M.Patch(5,47,[&](int J,int K){
            const double U=K/23.-1.;
            const double Curve=Id==0 ? 1.6*U : Id==1 ? -4.*Bell(U/.245) : 2.66*Ease((U-.55)/.28);
            return FVector(25.8+3.4*Sq(U)-1.18*FMath::Sin(J*UE_DOUBLE_PI/4.),63.4*U,
                62.7+Curve+J*(Id==1?1.4:.86));
        },Accent);
        for(int K=0;K<44;++K)
        {
            const auto Arc=[&](double U) {
                return FVector(25.17+3.4*Sq(U),U*63.4,Id==2?66.2+2.66*Ease((U-.55)/.28):
                    Id==1?68.6-4.*Bell(U/.245):66.34+1.6*U);
            };
            M.Rod(Arc(K/22.-1.),Arc((K+1)/22.-1.),Id==1?.11:.21,Id==1?Fabric:Bright,5);
        }
        PassengerPanel(M,Id);
        if(Id!=2) {
            M.Loft({{20.4,12.6,72.,86.,-37.},{24.,14.1,72.,87.,-37.},{32.,13.,73.,84.,-37.}},Black,.35,20);
            M.Loft({{20.11,11.4,73.,85.,-37.},{20.55,11.8,72.,86.,-37.}},Screen,.31,20);
        }
        const double FaceX=Id==2?22.62:19.87;
        for(double Side:{-1.,1.}) {
            if(Id==0) break; // Supra has one round tach, drawn in Readout
            for(int K=0;K<=11;++K) {
                const double A=(.56+.07*K)*UE_DOUBLE_PI;
                const FVector Vec(0.,Side*FMath::Sin(A),FMath::Cos(A));
                M.Line(FVector(FaceX,-37.+7.4*Side,79.)+Vec*2.4,
                       FVector(FaceX,-37.+7.4*Side,79.)+Vec*(K%3?2.9:3.43),-X,.17,
                       K<9?FColor(141,164,175,19):FColor(163,52,39,19));
            }
            for(int K=0;K<5;++K) {
                const FVector P(FaceX,-37.+Side*7.85,Id==2?83.8+K*.54:76.45+K*.54);
                M.Line(P,P+Y*(Side*1.25),-X,.16,Id==1?Pixel:FColor(79,113,150,19));
            }
        }
        M.Rod({30.,-37.,72.},{6.,-37.,75.},4.6,Black,14);
        if(Id!=2) M.Rod({30.,-53.,80.},{30.,-22.,80.},7.2,Black,14);
        // Coupe A: perched tablet. B: recessed head unit and a trio
        // of round hooded gauges. C: joined widescreen and low vents.
        const double PanelZ=Id==0?88.:Id==1?71.:84.;
        M.Loft({{22.,12.5,47.,61.},{28.,14.,47.,66.},{40.,15.,46.,67.}},Black,.4,16);
        M.Loft({{24.,11.,67.,PanelZ+1.},{33.,13.,65.,PanelZ+1.}},Black,.33,16);
        const double Half=Id==2?35.8:Id==1?11.:13.8;
        const double HalfHeight=Id==0?5.01:Id==1?6.8:7.1;
        const double Centre=Id==2?-18.:0.;
        M.Loft({{23.,Half,PanelZ-HalfHeight,PanelZ+HalfHeight,Centre},
            {25.3,Half+.36,PanelZ-HalfHeight-.32,PanelZ+HalfHeight+.32,Centre},
            {27.2,Half-1.,PanelZ-HalfHeight+.55,PanelZ+HalfHeight-.64,Centre}},Black,.18,28);
        M.Loft({{22.8,Half-.8,PanelZ-HalfHeight+.69,PanelZ+HalfHeight-.69,Centre},
            {23.4,Half-.8,PanelZ-HalfHeight+.69,PanelZ+HalfHeight-.69,Centre}},Screen,.26,28);
        // Driver's view: narrow split page, integrated launcher and
        // wide vehicle-settings screen. No OEM bitmap or moving data.
        const FColor Active(153,181,198,19),AccentLight(182,82,37,19);
        const ConsoleArt::FPanel Panel{M,{22.688,0.,PanelZ}};
        if(Id==0)
        {
            Panel.Line(-3.93,-3.91,-3.93,3.92,.075,ConsoleArt::Fog);
            constexpr const char* Items[]={"MEDIA","PHONE","NAV","CAR","SET"};
            for(int K=0;K<5;++K)
            {
                const double V=2.84-K*1.42;
                if(K==2) Panel.Line(-11.91,V,-4.22,V,1.15,FColor(116,48,20,19));
                Panel.Line(-11.48,V,-10.91,V,.54,K==2?Gold:ConsoleArt::Fog,.04);
                Panel.Mark(Items[K],-8.22,V,.74,K==2?ConsoleArt::Porcelain:Active);
            }
            Panel.Mark("AOYAMA",.27,2.98,.643,Active);
            ConsoleArt::Circuit({M,Panel.At(4.10,-.31),5.24},Pixel,false);
        }
        else if(Id==1)
        {
            for(int J=0;J<2;++J) for(int K=0;K<4;++K)
            {
                const double U=-6.34+K*4.15,V=2.14-4.19*J;
                const auto Box=Panel.At(U,V);
                Panel.Line(U-1.91,V,U+1.91,V,3.85,K==1&&J==0?FColor(99,54,27,19):FColor(42,49,56,19));
                ConsoleArt::Launcher({M,Box-X*.032,1.06},4*J+K,K==1&&J==0?Gold:Active);
            }
            Panel.Line(-7.76,4.60,7.76,4.60,.081,ConsoleArt::Fog);
            for(double S:{-1.,1.}){
                M.Rod({22.,S*9.,67.3},{23.,S*9.,67.3},1.18,Steel,14);
                M.Rod({21.71,S*9.,67.3},{22.1,S*9.,67.3},.94,Black,14);
            }
        }
        else
        {
            constexpr const char* Modes[]={"DRIVE","STEER","SOUND","LIGHTS","SET"};
            for(int J=0;J<5;++J)
            {
                const double V=4.09-J*1.68;
                Panel.Line(-16.,V,-15.44,V,.56,J==2?Gold:ConsoleArt::Fog);
                Panel.Mark(Modes[J],-12.39,V,.744,J==2?ConsoleArt::Porcelain:Active);
            }
            // Shaded fastback silhouette, inset glazing, wheel rims,
            // lamp lenses and a shadow tied to the ground plane.
            Panel.Mark("SPORT",2.31,4.31,.861,Active);
            Panel.Line(-6.62,-2.73,11.72,-2.72,.151,ConsoleArt::Fog);
            const FVector2D Edge[]={{-7.,-.66},{-6.75,.59},{-2.19,1.02},{.71,2.46},
                {3.82,2.51},{8.37,.85},{11.62,.61},{11.78,-.89},{11.46,-1.47},{-6.79,-1.49},{-7.,-.66}};
            for(int J=0;J<10;++J)
                Panel.Line(Edge[J].X,Edge[J].Y,Edge[J+1].X,Edge[J+1].Y,.155,Active);
            for(int I=0;I<5;++I)
            {
                const double V=.316-.37*I;
                Panel.Line(-6.62,V,11.39,V-.136,.385,FColor(60,81,98,19));
            }
            Panel.Line(-2.01,.92,8.28,.69,.168,Pixel,.061);
            Panel.Line(2.17,2.39,2.51,.85,.213,ConsoleArt::Fog);
            Panel.Line(-6.62,.19,-5.13,.31,.261,Pixel,.061);
            for(int I=0;I<3;++I) Panel.Line(10.+.57*I,.33,10.21+.57*I,-.41,.252,ConsoleArt::Coral,.065);
            for(double U:{-3.54,8.41})
            {
                M.Rod({22.48,U,82.74},{22.65,U,82.74},1.31,Screen,22);
                ConsoleArt::FPanel WheelIcon{M,{22.42,U,82.74}};
                WheelIcon.Circle(0.,0.,.97,.139,Active);
                for(int K=0;K<5;++K)
                {
                    const double A=UE_DOUBLE_PI*K/5.;
                    WheelIcon.Line(0.,0.,.811*FMath::Sin(A),.811*FMath::Cos(A),.142,ConsoleArt::Fog);
                }
            }
            for(int I=0;I<12;++I)
                Panel.Line(-16.+I*2.47,-4.83,-14.8+I*2.47,-4.83,.27,I==10?AccentLight:ConsoleArt::Fog);
        }
        if(Id==1) for(double U:{-9.,0.,9.})
        {
            M.Loft({{30.,4.,79.,84.,U},{40.,4.,79.,83.,U}},Hide,.4,12);
            M.Rod({30.,U,84.},{40.,U,81.},4.3,Black,18);
            M.Rod({29.5,U,84.},{30.,U,84.},3.7,Bright,18);
            M.Rod({29.,U,84.},{29.5,U,84.},3.43,Screen,18);
            InstrumentScale(M,{28.85,U,84.},2.97,15,Active);
            M.Line({28.8,U,84.},{28.8,U+U/6.,86.},-X,.245,Gold);
        }
        for(double U:{-8.,0.,8.})
        {
            if((Id==0 || Id==2)&&U==0.) continue;
            const double H=Id==2?58.:56.;
            M.Rod({21.,U,H},{26.,U,H},Id==1?2.68:2.15,Steel,16);
            M.Rod({20.,U,H},{21.,U,H},Id==1?2.41:1.93,Hide,16);
            ConsoleArt::Rotary(M,{19.96,U,H},Id==1?2.41:1.93,U==0.?0:U<0.?-1:1);
        }
        if(Id==0)
        {
            // A90's long recessed vent is above the radio switches.
            M.Loft({{22.,31.,72.,78.5,16.},{25.36,34.,71.,78.8,16.},
                    {30.,33.,71.,80.1,16.}},Black,.25,20);
            // Dimensions are visual estimates from the 2025 catalogue.
            M.Line({21.42,-14.8,75.35},{21.42,14.8,75.35},-X,5.1,Black);
            for(double H:{74.0,75.2,76.4})
            {
                const FColor Slat(76,80,84,193);
                M.Line({21.25,-14.5,H},{21.25,-2.3,H},-X,.36,Slat);
                M.Line({21.25,2.3,H},{21.25,14.5,H},-X,.36,Slat);
            }
            // A shallow, framed hazard switch covers the central slats.
            M.Line({21.20,-1.9,73.8},{21.20,1.9,73.8},-X,.18,Steel);
            M.Line({21.20,-1.9,73.8},{21.20,-1.35,76.65},-X,.18,Steel);
            M.Line({21.20,1.9,73.8},{21.20,1.35,76.65},-X,.18,Steel);
            M.Line({21.20,-1.35,76.65},{21.20,1.35,76.65},-X,.18,Steel);
            M.Line({21.33,14.7,75.24},{21.33,47.,75.24},-X,.36,Steel);
            M.Line({21.37,14.7,77.62},{21.37,47.,77.62},-X,.19,Steel);
            M.Line({21.10,-.55,74.7},{21.10,0.,75.8},-X,.18,Ruby);
            M.Line({21.10,.55,74.7},{21.10,0.,75.8},-X,.18,Ruby);
            M.Line({21.10,-.55,74.7},{21.10,.55,74.7},-X,.18,Ruby);
        }
        if(Id==1)
        {
            for(double U:{-10.9,10.9})
                M.Rod({22.87,U,62.15},{22.87,U,76.2},.86,Seat);
            M.Rod({22.67,-10.9,62.15},{22.67,10.9,62.15},.82,Seat);
        }
        for(int K=0;K<9;++K)
        {
            const double U=-10.+2.48*K;
            M.Loft({{20.7,.99,60.,61.6,U},{23.,1.04,60.,61.6,U}},Hide,.3,8);
            M.Line({20.57,U-.47,60.8},{20.57,U+.47,60.8},-X,.22,K==4?Ruby:Ice);
        }
        for(double U:{-59.,-7.,7.,57.})
        {
            if(Id==1 && FMath::Abs(U)>20.)
            {
                M.Rod({22.,U,73.},{31.,U,73.},5.1,Hide,20);
                M.Rod({21.8,U,73.},{28.,U,73.},4.34,Black,20);
                for(int K=-2;K<=2;++K)
                {
                    const double Span=3.88-.38*Sq(K);
                    M.Line({21.6,U-Span,73.+K*1.4},{21.6,U+Span,73.+K*1.4},-X,.37,Hide);
                }
                continue;
            }
            if(Id==0 && FMath::Abs(U)<20.) continue;
            const double A=Id==1 ? 80.94:Id==2?72.:75.;
            const double W=Id==2?6.8:Id==1?6.65:6.95;
            AirRegister(M,{Id==2?22.5:23.02,U,A},W,Id==2?2.9:2.53,
                Id==2?U*.007:0.,Id==2?Steel:Hide);
        }
        AppendLegacySeatedLegs(LegacyLegs);
    }
};
