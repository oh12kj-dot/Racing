#pragma once

// Included inside RoadArt. Positive X is forward. Coordinates are cm from the
// axle midpoint and the road plane, not from the exterior bounding box.
struct FGmRoadRig
{
    FVector Helmet,Grip,Selector,EyeDriver,EyePassenger,Shoulder;
    double RimHalf;
};
inline FGmRoadRig GmRoadRig(bool Zr)
{
    if(Zr) return {{-31.,-35.,101.},{16.,-35.,77.},{-1.,-10.,67.},
        {-18.,-35.,103.},{-20.,35.,103.},{-29.,-35.,78.},15.2};
    return {{-48.,-37.,110.},{2.,-37.,83.},{-1.,1.,67.},
        {-34.,-37.,111.},{-36.,37.,111.},{-45.,-37.,85.},16.1};
}

inline bool GmR8PhotoControl()
{
    static const bool UseArchived=FParse::Param(FCommandLine::Get(),TEXT("SimAppRoadR8StockRoof"));
    return UseArchived;
}

struct FGmRoadCoach
{
    const bool Zr;
    const FColor Paint;
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos;
    explicit FGmRoadCoach(bool bZr,FColor Tint):Zr(bZr),Paint(Tint) {}
    struct Station { double X,W,H; };
    const double Axle=Zr?136.15:140.55;
    const double Nose=Zr?231.7:239.2;
    const double Tail=Zr?240.5:244.0;
    double Bottom() const {return Zr?13.:15.;}
    // Waist stations are independent from the glasshouse and arch cuts.
    // Narrower door section, aft swell and low swept front are specific to C8.
    Station Body(double Q) const
    {
        constexpr Station C8[]={{-240.5,97.8,87.},{-215,98.4,88.},{-175,100.4,89.5},
            {-136.15,101.25,93.},{-116,101.0,90.},{-79,96.7,83.},{-45,92.7,80.},
            {3,91.,79.},{45,91.1,78.},{75,92.5,77.},{107,95.0,80.},{136.15,97.0,81.},
            {163,96.1,80.},{186,95.,76.},{210,93.5,72.},{231.7,92.2,67.}};
        constexpr Station ZL[]={{-244,94.0,99.},{-221,95.10,99.},{-176,95.20,99.},
            {-140.55,95.25,101.},{-102,95.21,99.},{-64,93.,93.},{-22,91.6,92.},
            {32,91.6,93.},{70,92.9,94.},{102,94.8,94.5},{140.55,95.20,95.},
            {176,95.12,92.4},{204,93.8,88.8},{239.2,92.9,82.}};
        const Station* S=Zr?C8:ZL;
        const int L=Zr?UE_ARRAY_COUNT(C8):UE_ARRAY_COUNT(ZL);
        int I=1; while(I<L-1 && Q>S[I].X) ++I;
        const double A=S[I-1].X,B=S[I].X,T=Sat((Q-A)/(B-A));
        auto Blend=[&](double Station::*V) {
            const Station& P=S[FMath::Max(0,I-2)],&N0=S[FMath::Min(L-1,I+1)];
            const double A0=S[I-1].*V,B0=S[I].*V;
            const double DA=(B0-P.*V)/(B-P.X),DB=(N0.*V-A0)/(N0.X-A);
            return (2*T*T*T-3*T*T+1)*A0+(T*T*T-2*T*T+T)*DA*(B-A)
                 +(-2*T*T*T+3*T*T)*B0+(T*T*T-T*T)*DB*(B-A);
        };
        return {Q,Blend(&Station::W),Blend(&Station::H)};
    }
    static double ZrDeckRelief(double PressQ,double End,double Span)
    {
        // The weight is in the *undressed* panel coordinates. Camera-facing
        // crown return pulls Q aft as V rises; using that rounded Q would
        // deepen the hood again near the lip and introduce a new fold.
        const double T=Sat((End-PressQ)/Span);
        return T*Sq(T)*(10.+T*(-15.+6.*T));
    }
    double DeckZ(double Q,double U,double PressQ,double PressU) const
    {
        const bool Front=Q>28.;
        const double A=FMath::Abs(U),V=Body(Q).H;
        const double Arch=Bell((Q-Axle)/59.)+Bell((Q+Axle)/57.);
        const double Hood=Zr ? -3.6*Bell(A/.52)*Bell((Q-155.)/61.)
                             : 3.1*Bell(A/.45)*Bell((Q-138.)/80.);
        // C8 outer shoulder stays up over the wheel. The measured front
        // inner lamp seat drops into a whole pressed nose valley, shared
        // by the fender, hood panel and top of the formed bumper.
        const double ZrDish=Zr&&!GmR8PhotoControl()?15.2*Ease((Q-166.)/40.)*Bell((A-.298)/.284)*Ease((.88-A)/.24):0.;
        // A saddle under the outer lens returns the sloping fender sheet
        // down into the bumper. Start beyond the front wheel return and
        // separate hood duct; taper before the terminal lip.
        const double ZrLensSaddle=Zr&&!GmR8PhotoControl()?11.65*Ease((Q-173.6)/13.)*Ease((228.4-Q)/19.)*
            Bell((A-.788)/.114)*Ease((.977-A)/.132):0.;
        // The optical relief belongs to the upper pressed deck. Feeding its
        // full depth into the rounded fascia created two low points in the
        // grille seam where the same-trim frontal photo has a single sweep.
        // The C2 collars are constant across each undressed section:
        // carry the inboard tip but fade the outboard saddle where the
        // light has already swept inboard, rather than embossing both
        // lobes into the single pressed lip above the main cooling grille.
        const double ZrCentreCollar=Zr?ZrDeckRelief(PressQ,Nose,25.):0.;
        // Keep the fender beyond the actual swept aperture on its own
        // formed surface. The narrow collar begins outside the optical cut.
        const double OuterLamp=Zr&&ZrLensSaddle>1.e-7?ZrLampBounds(PressQ).Y:0.;
        const double ZrOuterCollar=Zr&&ZrLensSaddle>1.e-7?
            ZrDeckRelief(PressQ,222.,30.)*ZrDeckRelief(FMath::Abs(PressU),OuterLamp+.16,.16):0.;
        // On the real ZTK the front closure stays nearly level *across* the
        // car. The steep two valleys came from carrying the lamp die through
        // the entire hood. Keep the measured aperture unchanged; fade back
        // to the shallow centre stamping before the inner optical boundary.
        double LidWeight=1.;
        if(Zr && ZrDish>1.e-7 && ZrCentreCollar>0.) {
            const double Gap=ZrLampBounds(PressQ).X-FMath::Abs(PressU);
            LidWeight-=(.86-.16*Ease(FMath::Abs(PressU)/.32))*Ease(Gap/.202);
        }
        return V-4.3*Sq(Sq(A))+(Zr?4.4:1.8)*Arch*Bell((A-.82)/.22)
            +(Front?Hood:0.)-ZrDish*ZrCentreCollar*LidWeight-ZrLensSaddle*ZrOuterCollar;
    }
    double DeckZ(double Q,double U) const { return DeckZ(Q,U,Q,U); }
    #include "RoadZr1Fascia.inl"
    FVector PressedBase(double Q,double U,double V) const
    {
        // The face, wing and bonnet are samples of the same rounded end
        // volume. A flat face joined to the deck at a hard normal change
        // read as one wide horizontal glued seam, especially in daylight.
        const FPress Die=Zr?FPress{20.8,19.2,.206,.109,.145}:FPress{15.7,18.6,.157,.095,.143};
        const double PressQ=Q, PressU=U, PressV=V;
        RollEdge(Q>0.?Nose:Tail,Die,.061,Q,U,V);
        const Station F=Body(Q);
        const double A=FMath::Abs(U),T=FMath::Abs(Q);
        const bool Front=Q>0.;
        const double End=Front?Nose:Tail, E=Ease((T-Axle-36.)/(End-Axle-36.));
        const double Roll=(Front?(Zr?24.:13.):(Zr?24.5:20.8))*Sq(Sq(A))
            +3.*Sq(V-.59)+4.*Bell((A-.9)/.25)*Sq(1.-V);
        const double Shoulder=Bell(Q/(Zr?95.:118.))*(
            -2.5*Bell((V-.44)/.27)+2.0*Bell((V-.14)/.14));
        // The rear end is a drawn buck with a shoulder, licence well and
        // turned undertray, not an extruded square wall across the width.
        // Using one formed skin keeps fascia, sides and fitted modules joined.
        const double Bay=Front?0.:(Zr?6.0:4.8)*Ease((.407-A)/.105)*
            Ease((V-.432)/.095)*Ease((.744-V)/.079);
        const double Tray=Front?0.:(Zr?6.6:5.9)*Sq(1.-V)*(.86+.14*A)
            +(Zr?1.4:1.9)*Bell((V-.391)/.075)*Bell((A-.63)/.24);
        const double Rise=Front?0.:E*(Zr?.031:.015)*(1.-Sq(A))*
            Bell((V-.37)/.20)*Ease(V/.27)*Ease((1.-V)/.47);
        const double Tuck=Front?0.:E*(Zr?5.7:5.1)*Sq(A)*Sq(1.-V);
        const double Side=F.W-5.*Sq(1.-V)+Shoulder*Sq(A)-Tuck;
        const bool Ztk=Zr && Front && !GmR8PhotoControl();
        const double Draw=Ztk?ZrPressRun(Q)*ZrFaceDraw(A,V):FMath::Sign(Q)*E*(Roll+Bay+Tray);
        const double CapDrop=Ztk?ZrPressRun(Q)*Sq(V)*(9.7-6.9*Ease(A/.91)):0.;
        const double Seat=(Ztk && V>.63)?V*Ease((V-.63)/.28)*ZrCarrierCorrection(PressQ,PressU):0.;
        const FVector Form(Q-Draw,U*Side,FMath::Lerp(Bottom(),DeckZ(Q,U,PressQ,PressU),V+Rise)-CapDrop+Seat);
        return Ztk ? Form+ZrShoulderDie(Q,U,V)+ZrSideReturn(PressQ,PressU,PressV) : Form;
    }
    FVector Skin(double Q,double U,double V) const
    {
        const FVector P=PressedBase(Q,U,V);
        if(!Zr || GmR8PhotoControl() || Q<=169. || Q>=229. || V<=.68) return P;
        const double A=FMath::Abs(U), Lip=ZrLampBounds(Q).Y;
        if(A<=Lip || A>=1.) return P;
        // Hermite fairing joins the physical optical seat to the arch
        // flange. Both endpoint heights and tangents are the original
        // skin's: no extra part, overlap or sharp ring around the light.
        constexpr double D=.0007;
        const double Span=1.-Lip, T=(A-Lip)/Span, U0=1.-T;
        const double Z0=PressedBase(Q,Lip,1.).Z, Z1=PressedBase(Q,1.,1.).Z;
        const double M0=(PressedBase(Q,Lip+D,1.).Z-Z0)*Span/D;
        const double M1=(Z1-PressedBase(Q,1.-D,1.).Z)*Span/D;
        const double DZ=Z1-Z0;
        const double Fair=Z0+DZ*T+(M0-DZ)*T*Sq(U0)+(DZ-M1)*Sq(T)*U0;
        const double ZBase=V>=1.?P.Z:PressedBase(Q,A,1.).Z;
        const double W=Ease((Q-169.)/12.)*(1.-Ease((Q-217.)/12.))*V*Ease((V-.68)/.32);
        return P+Z*((Fair-ZBase)*W);
    }
    template<class F>
    void Surface(FMesh& D,EPressFace Face,int R,int C,F At,FColor Color,bool Loop=false)
    {
        const auto S=[&](double Q,double U,double V){return Skin(Q,U,V);};
        FormPanel(D,Nose,Tail,S,Face,R,C,At,Color,Loop);
    }
    struct Aperture { double U,V,W,H,Tilt,Power; int Kind; };
    FVector2D ApertureForm(const Aperture& F,bool Front,double U,double V) const
    {
        const double Side=F.U<0.?-1.:1.;
        const double A=U*Side;
        if(Front)
        {
            if(F.Kind==1)
            {
                // 1LE clear housing: the corner next to the grille tapers;
                // the outside projector end has a taller transom.
                V*=.86+.14*A;
                V+=.13*Sq(1.-FMath::Abs(U))*(1.-Sq(V));
            }
            else if(F.Kind==0 && F.W>.30)
            {
                if(Zr)
                {
                    // ZTK grille top drops toward the nose centre. The
                    // three body-colour webs remain physical skin.
                    U*=.970+.028*V;
                    V+=.15*Sq(U)*(1.-Sq(V));
                }
                else if(F.H>.12)
                {
                    // ZL1 1LE grille narrows toward its lower lip. This is
                    // the aperture wall, not a masked graphic.
                    U*=.924+.076*V;
                }
            }
            else if(F.Kind==0)
            {
                U+=Side*.11*V*(1.-Sq(U));
                V*=.94+.047*A;
            }
        }
        else if(Zr && F.Kind==2)
        {
            // The exact C8 unit is one tapered housing with two chevrons,
            // not four separate camera-sized rounded rectangles.
            U-=Side*.12*V*(1.-Sq(U));
            V*=.86+.110*A;
            V+=.08*Sq(U)*(1.-Sq(V));
        }
        return {U,V};
    }
    // Lamps and ducts are clipped into the parent sheet, never applied over a cap.
    // U,V denote half-width/height fractions of each developed bumper.
    void Bumper(bool Front,std::initializer_list<double> Rows,std::initializer_list<double> Cols,
                std::initializer_list<Aperture> Openings)
    {
        const double Q=Front?Nose:-Tail; const FVector N=Front?X:-X;
        auto YZ=[&](double Y0,double Z0){return Skin(Q,Y0,Z0);};
        for(int R=0;R<int(Rows.size())-1;++R)
            for(int C=0;C<int(Cols.size())-1;++C)
            {
                const double A=Cols.begin()[C],B=Cols.begin()[C+1];
                const double L=Rows.begin()[R],H=Rows.begin()[R+1];
                const FColor Panel=!Front && L<.001?Carbon:Paint;
                const Aperture* Cut=nullptr;
                for(const auto& P:Openings) if(P.U>A && P.U<B && P.V>L && P.V<H){Cut=&P;break;}
                if(!Cut)
                {
                    Surface(M,EPressFace::End,8,17,[&](int J,int K){
                        return FVector(Q,FMath::Lerp(A,B,K/16.),FMath::Lerp(L,H,J/7.));
                    },Panel);
                    continue;
                }
                const auto F=*Cut;
                const auto RimUV=[&](double U,double V) {
                    const auto T=ApertureForm(F,Front,U,V);
                    return FVector2D(F.U+F.W*T.X,F.V+F.H*(T.Y+F.Tilt*T.X));
                };
                const auto Rim=[&](double U,double V){
                    const auto T=RimUV(U,V);
                    return YZ(T.X,T.Y);
                };
                const auto UV=[&](int K) {
                    // Include rays through every tile corner. Adjacent solid tiles
                    // have the identical analytic edge, so no sawtooth cutouts.
                    const double Ang[]={
                        FMath::Atan2(H-F.V,B-F.U),FMath::Atan2(H-F.V,A-F.U),
                        FMath::Atan2(L-F.V,A-F.U)+2.*UE_DOUBLE_PI,
                        FMath::Atan2(L-F.V,B-F.U)+2.*UE_DOUBLE_PI};
                    const double T=FMath::Lerp(Ang[K/20],K<60?Ang[K/20+1]:Ang[0]+2.*UE_DOUBLE_PI,
                        (K%20)/20.);
                    return FVector2D(FMath::Cos(T),FMath::Sin(T));
                };
                const auto Edge=[&](int K) {
                    const auto D=UV(K);
                    const double S=FMath::Min(FMath::Abs(D.X)<1e-8?1e6:((D.X>0?B:A)-F.U)/D.X,
                        FMath::Abs(D.Y)<1e-8?1e6:((D.Y>0?H:L)-F.V)/D.Y);
                    return FVector2D(F.U+D.X*S,F.V+D.Y*S);
                };
                const auto Bound=[&](int K) {
                    const auto D=UV(K);
                    const auto P=ApertureRay(D.X,D.Y,F.Power);
                    return RimUV(P.X,P.Y);
                };
                Surface(M,EPressFace::End,13,80,[&](int J,int K) {
                    const auto P=FMath::Lerp(Edge(K),Bound(K),J/12.);
                    return FVector(Q,P.X,P.Y);
                },Panel,true);
                const bool Lamp=F.Kind==1 || F.Kind==2;
                const FVector Mid=Rim(0,0);
                const double D=Lamp?3.2:9.4;
                // Use explicit normals for returning walls and recessed cap.
                const auto Inner=[&](int K,double F0,double Depth) {
                    const auto V=UV(K);
                    const auto P=ApertureRay(V.X,V.Y,F.Power);
                    return Rim(P.X*F0,P.Y*F0)-N*Depth;
                };
                auto Ring=[&](double S0,double D0,double S1,double D1,FColor Tint) {
                    const int I=M.P.Num();
                    for(int K=0;K<80;++K)
                    {
                        const FVector P=Inner(K,S0,D0);
                        const FVector N0=(N*.24+(Mid-P).GetSafeNormal()).GetSafeNormal();
                        M.Vertex(P,N0,Tint); M.Vertex(Inner(K,S1,D1),N0,Tint);
                    }
                    for(int K=0;K<80;++K){const int A0=I+K*2,B0=I+(K+1)%80*2;
                        M.Tri(A0,B0,A0+1); M.Tri(A0+1,B0,B0+1);}
                };
                Ring(1.,0.,.965,.6,Lamp?Black:Carbon);
                Ring(.965,.6,.855,D,Lamp?Steel:Inlet);
                int I=M.P.Num();
                M.Vertex(Mid-N*D,N,Inlet);
                for(int K=0;K<80;++K) M.Vertex(Inner(K,.855,D),N,Inlet);
                for(int K=0;K<80;++K) M.Tri(I,I+1+K,I+1+(K+1)%80);
                if(Lamp)
                {
                    // MY24 1LE factory-tinted optics are neutral smoked
                    // in daylight; the red emitter lives in the separate
                    // brake channel, behind the lens.
                    Optics.Lens(!Front&&Zr,N,[&](double U,double V){return Rim(.945*U,.945*V);},
                        F.Power,.71,.21,80);
                    if(Front)
                    {
                        const double S=FMath::Sign(F.U);
                        // The 1LE has a single round main projector toward
                        // each fender. The inboard facet is a reflector.
                        Optics.Projector(M,Rim(.37*S,.14)-N*1.97,N,3.05);
                        const FVector C0=Rim(-.44*S,.17)-N*1.77;
                        Optics.Reflectors.Oval(C0,{.57,2.36,1.16},Steel,22);
                        for(int J=0;J<18;++J)
                        {
                            const auto Point=[&](int K){
                                const double U=FMath::Lerp(-.74,.79,K/18.);
                                return Rim(S*U,-.64+.42*Sq(U))-N*1.15;
                            };
                            M.Line(Point(J),Point(J+1),N,.74,Ice);
                        }
                    }
                    else
                    {
                        auto Ink=[&](double A1,double B1,double A2,double B2) {
                            M.Line(Rim(A1,B1)+X*1.52,Rim(A2,B2)+X*1.52,N,Zr?1.05:.86,
                                Zr?Ruby:FColor(143,147,148,109));
                            Stop.Line(Rim(A1,B1)+X*1.48,Rim(A2,B2)+X*1.48,N,Zr?1.05:.86,Hot);
                        };
                        if(Zr)
                        {
                            const double S=FMath::Sign(F.U);
                            for(double Centre:{-.437,.434})
                            {
                                const auto U=[&](double A0){return S*(Centre+A0);};
                                Ink(U(-.37),-.54,U(.16),-.50);
                                Ink(U(.16),-.50,U(.34),-.30);
                                Ink(U(.34),-.30,U(.42),.06);
                                Ink(U(.42),.06,U(.31),.42);
                                // Reverse/reflective optics occupy the
                                // separate upper bay behind the red lens.
                                for(int J=0;J<6;++J)
                                {
                                    const double T0=-.333+J*.092,T1=T0+.072;
                                    Optics.Reflectors.Line(Rim(U(T0),.48)+X*1.11,
                                        Rim(U(T1),.48)+X*1.11,N,.65,Steel);
                                }
                            }
                        }
                        else
                        { Ink(-.69,-.48,.69,-.48); Ink(.69,-.48,.78,.31);
                          Ink(.78,.31,-.63,.42); Ink(-.63,.42,-.69,-.48); }
                    }
                }
                else if(F.Kind==0)
                {
                    if(!Zr && Front && F.W>.26)
                    {
                        // Physical staggered hexagonal mesh ahead of the core.
                        // Each full cell leaves six actual open edges and air.
                        const double Radius=F.H>.13?.151:.175;
                        for(int J=-4;J<=4;++J) for(int K=-12;K<=12;++K)
                        {
                            const double CU=(K+(J&1)*.5)*Radius, CV=J*Radius*.52;
                            if(Sq(CU/.79)+Sq(CV/.71)>.93) continue;
                            for(int E=0;E<3;++E)
                            {
                                const double A0=2.*UE_DOUBLE_PI*E/6.,B0=A0+UE_DOUBLE_PI/3.;
                                const auto At=[&](double T){return Rim(CU+Radius*.55*FMath::Cos(T),
                                    CV+Radius*.46*FMath::Sin(T))-N*2.6;};
                                M.Rod(At(A0),At(B0),.24,Black,5);
                            }
                        }
                    }
                    else
                    {
                        for(double H0:{-.45,0.,.45})
                            M.Rod(Rim(-.74,H0)-N*2.8,Rim(.74,H0)-N*2.8,.44,Carbon,6,.70);
                        for(double U:{-.36,.32}) M.Rod(Rim(U,-.60)-N*3.,Rim(U,.60)-N*3.,.38,Black,6);
                    }
                }
            }
    }

    #include "RoadZr1Diffuser.inl"

    void DeckTile(double Q0,double Q1,double U0,double U1)
    {
        Surface(M,EPressFace::Deck,26,33,[&](int J,int K){
            return FVector(FMath::Lerp(Q0,Q1,J/25.),FMath::Lerp(U0,U1,K/32.),1.);
        },Paint);
    }
    // The C8 nose lenses lie on the hood/fender slope, not on the bumper.
    // The GM Super-Track hood opening and both lenses share the original skin.
    void StockR8ZrDeckCut(double Q0,double Q1,double U0,double U1,int Mode,double S)
    {
        const bool Lens=Mode==1;
        const double QC=Lens?198.:159.,UC=Lens?S*.759:0.;
        const double W=Lens?.190:.575,H=Lens?16.2:(Zr?11.2:13.);
        auto P=[&](double U,double V) {
            return FVector(QC+H*V+(Lens?-10.7*S*U:0.),UC+W*U,1.);
        };
        auto At=[&](double U,double V){const auto A=P(U,V); return Skin(A.X,A.Y,A.Z);};
        const int N=80;
        auto Dir=[&](int K) {
            // Plan-view corner rays in the Q/U plane.
            const double Ang[]={FMath::Atan2(U1-UC,Q1-QC),FMath::Atan2(U1-UC,Q0-QC),
                FMath::Atan2(U0-UC,Q0-QC)+2.*UE_DOUBLE_PI,
                FMath::Atan2(U0-UC,Q1-QC)+2.*UE_DOUBLE_PI};
            const double A=FMath::Lerp(Ang[K/20],K<60?Ang[K/20+1]:Ang[0]+2.*UE_DOUBLE_PI,(K%20)/20.);
            const double X0=FMath::Cos(A),Y0=FMath::Sin(A);
            const double Dist=FMath::Min(FMath::Abs(X0)<1.e-9?1.e9:((X0>0.?Q1:Q0)-QC)/X0,
                FMath::Abs(Y0)<1.e-9?1.e9:((Y0>0.?U1:U0)-UC)/Y0);
            const FVector2D D(Y0/W,(X0+(Lens?10.7*S*Y0/W:0.))/H);
            return FVector4(QC+X0*Dist,UC+Y0*Dist,D.X,D.Y);
        };
        auto In=[&](int K){
            const auto D=Dir(K);
            const auto A=ApertureRay(D.Z,D.W,Lens?.70:.60);
            return A;
        };
        Surface(M,EPressFace::Deck,19,N,[&](int J,int K){
            const auto D=Dir(K); const auto A=In(K);
            return FMath::Lerp(FVector(D.X,D.Y,1.),P(A.X,A.Y),J/18.);
        },Paint,true);
        M.Patch(4,N,[&](int J,int K){
            const auto A=In(N-1-K);
            return At(A.X*(1.-.044*J),A.Y*(1.-.044*J))-Z*(Lens?1.04*J:1.82*J);
        },Black,true);
        const int I=M.P.Num();
        const double D=Lens?3.12:5.46;
        M.Vertex(At(0,0)-Z*D,Z,Inlet);
        for(int K=0;K<N;++K){auto A=In(K);M.Vertex(At(.868*A.X,.868*A.Y)-Z*D,Z,Inlet);}
        for(int K=0;K<N;++K) M.Tri(I,I+1+K,I+1+(K+1)%N);
        if(Lens)
        {
            Optics.Lens(false,{.26,0.,.966},[&](double U,double V){return At(.94*U,.94*V);},
                .70,.36,.19,80);
            Optics.Projector(M,At(S*.42,.12)-Z*1.48,FVector(.67,0,.74),1.62);
            Optics.Projector(M,At(S*.28,-.35)-Z*1.38,FVector(.67,0,.74),1.33);
            M.Line(At(-S*.80,.45)-Z*.79,At(S*.51,.57)-Z*.79,Z,.64,Ice);
        }
        else
        {
            for(double U:{-.54,.54}) M.Patch(2,8,[&](int J,int K){
                const double T=K/7.; return At(U+.04*J,.66-1.22*T)+Z*(3.5*FMath::Sin(UE_DOUBLE_PI*T)-1.1);
            },Carbon);
            if(Zr) M.Rod(At(-.86,-.62),At(.86,-.62),.51,Carbon,10,.74);
        }
    }
    // The unchanged Super-Track central extractor retains its own inward
    // duct. Adjacent lamp parts now roll through the front deck as one skin.
    void ZrCentreExtractor()
    {
        constexpr double Q0=135.,Q1=173.,U0=-.60,U1=.60;
        constexpr double QC=159.,UC=0.,W=.575,H=11.2;
        auto P=[&](double U,double V) {
            return FVector(QC+H*V,UC+W*U,1.);
        };
        auto At=[&](double U,double V){const auto A=P(U,V); return Skin(A.X,A.Y,A.Z);};
        const int N=80;
        auto Dir=[&](int K) {
            // Plan-view corner rays in the Q/U plane.
            const double Ang[]={FMath::Atan2(U1-UC,Q1-QC),FMath::Atan2(U1-UC,Q0-QC),
                FMath::Atan2(U0-UC,Q0-QC)+2.*UE_DOUBLE_PI,
                FMath::Atan2(U0-UC,Q1-QC)+2.*UE_DOUBLE_PI};
            const double A=FMath::Lerp(Ang[K/20],K<60?Ang[K/20+1]:Ang[0]+2.*UE_DOUBLE_PI,(K%20)/20.);
            const double X0=FMath::Cos(A),Y0=FMath::Sin(A);
            const double Dist=FMath::Min(FMath::Abs(X0)<1.e-9?1.e9:((X0>0.?Q1:Q0)-QC)/X0,
                FMath::Abs(Y0)<1.e-9?1.e9:((Y0>0.?U1:U0)-UC)/Y0);
            const FVector2D D(Y0/W,X0/H);
            return FVector4(QC+X0*Dist,UC+Y0*Dist,D.X,D.Y);
        };
        auto In=[&](int K){
            const auto D=Dir(K);
            const auto A=ApertureRay(D.Z,D.W,.60);
            return A;
        };
        Surface(M,EPressFace::Deck,19,N,[&](int J,int K){
            const auto D=Dir(K); const auto A=In(K);
            return FMath::Lerp(FVector(D.X,D.Y,1.),P(A.X,A.Y),J/18.);
        },Paint,true);
        M.Patch(4,N,[&](int J,int K){
            const auto A=In(N-1-K);
            return At(A.X*(1.-.044*J),A.Y*(1.-.044*J))-Z*(1.82*J);
        },Black,true);
        const int I=M.P.Num();
        constexpr double D=5.46;
        M.Vertex(At(0,0)-Z*D,Z,Inlet);
        for(int K=0;K<N;++K){auto A=In(K);M.Vertex(At(.868*A.X,.868*A.Y)-Z*D,Z,Inlet);}
        for(int K=0;K<N;++K) M.Tri(I,I+1+K,I+1+(K+1)%N);
        for(double U:{-.54,.54}) M.Patch(2,8,[&](int J,int K){
            const double T=K/7.; return At(U+.04*J,.66-1.22*T)+Z*(3.5*FMath::Sin(UE_DOUBLE_PI*T)-1.1);
        },Carbon);
        M.Rod(At(-.86,-.62),At(.86,-.62),.51,Carbon,10,.74);
    }
    #include "RoadZrFrontForm.inl"

    double ArchR(bool Front) const
    {
        // Static tyres + suspension/steering visibility allowance. The front
        // return is slightly wider in X than a posed straight-ahead tyre.
        return Zr?(Front?37.4:39.2):(Front?36.8:37.1);
    }
    double ArchHub(bool Front) const {return Zr?(Front?33.65:35.295):(Front?33.28:33.88);}
    double ArchLevel(double Q) const
    {
        const bool Front=Q>0.;
        const double T=(Q-(Front?Axle:-Axle))/ArchR(Front);
        if(FMath::Abs(T)>1.+1.e-8) return 0.;
        const double Height=ArchHub(Front)+ArchR(Front)*FMath::Sqrt(FMath::Max(0.,1.-Sq(T)));
        return Sat((Height-Bottom())/(DeckZ(Q,1.)-Bottom()));
    }
    void Flanks(double S)
    {
        // Bottom termination tracks the arch circle rather than stretching
        // the rocker across it. Integrate the lateral return to the liner.
        TArray<double> Station;
        for(int J=0;J<=161;++J)
        {
            const double Q=FMath::Lerp(-Tail,Nose,J/161.);
            if(FMath::Abs(FMath::Abs(Q)-Axle)>ArchR(Q>0.)) Station.Add(Q);
        }
        for(bool F:{false,true}) for(int J=0;J<=64;++J)
            Station.Add((F?Axle:-Axle)-ArchR(F)*FMath::Cos(J/64.*UE_DOUBLE_PI));
        const double U0=-91.,U1=6.,V0=.393,V1=.950;
        if(Zr) { Station.Add(U0);Station.Add(U1); }
        Station.Sort();
        auto Patch=[&](double A,double B,int R,double L,double H,bool Wheel) {
            Surface(M,EPressFace::Side,R,2,[&](int J,int K){
                const double Q=K?B:A,T=J/double(R-1);
                return FVector(Q,S,FMath::Lerp(Wheel?ArchLevel(Q):L,H,T));
            },Paint);
        };
        for(int J=1;J<Station.Num();++J)
        {
            const double A=Station[J-1],B=Station[J];
            if(Zr && A>=U0 && B<=U1)
            {Patch(A,B,9,0.,V0,false);Patch(A,B,5,V1,1.,false);}
            else Patch(A,B,17,0.,1.,true);
        }
        if(Zr)
        {
            // Moving aft, the narrow arrow under the shoulder opens up
            // behind the door and turns into the actual induction duct.
            const double Q=-49.,V=.735;
            auto Rim=[&](double U,double H){
                return FVector(Q+40.*U,S,V+.095*(H*(1.-.56*Ease((U+.30)/1.30))-.38*U));
            };
            auto At=[&](FVector T){return Skin(T.X,T.Y,T.Z);};
            auto Local=[&](int K) {
                const double Ang[]={FMath::Atan2(V1-V,(U1-Q)/100.),
                    FMath::Atan2(V1-V,(U0-Q)/100.),FMath::Atan2(V0-V,(U0-Q)/100.)+2.*UE_DOUBLE_PI,
                    FMath::Atan2(V0-V,(U1-Q)/100.)+2.*UE_DOUBLE_PI};
                const double T=FMath::Lerp(Ang[K/20],K<60?Ang[K/20+1]:Ang[0]+2.*UE_DOUBLE_PI,(K%20)/20.);
                const double C=FMath::Cos(T),H=FMath::Sin(T);
                const double F=FMath::Min(FMath::Abs(C)<1.e-8?1e8:((C>0.?U1:U0)-Q)/(100.*C),
                    FMath::Abs(H)<1.e-8?1e8:((H>0.?V1:V0)-V)/H);
                const auto P=ApertureRay(100.*C/40.,(H+.38*.095*100.*C/40.)/.095,.62);
                return FVector4(Q+100.*C*F,V+H*F,P.X,P.Y);
            };
            Surface(M,EPressFace::Side,17,80,[&](int J,int K){
                const auto P=Local(K);
                return FMath::Lerp(FVector(P.X,S,P.Y),Rim(P.Z,P.W),J/16.);
            },Paint,true);
            M.Patch(4,80,[&](int J,int K){
                auto D=Local(S>0?79-K:K);
                return At(Rim(D.Z*(1.-.041*J),D.W*(1.-.046*J)))-S*Y*(2.4*J);
            },Carbon,true);
            const int I=M.P.Num();
            M.Vertex(At(Rim(0,0))-S*Y*7.2,S*Y,Inlet);
            for(int K=0;K<80;++K) {auto D=Local(K);M.Vertex(At(Rim(.877*D.Z,.862*D.W))-S*Y*7.2,S*Y,Inlet);}
            for(int K=0;K<80;++K) M.Tri(I,I+1+K,I+1+(K+1)%80);
        }
        for(bool F:{false,true})
        {
            const double W=ArchR(F),Hub=ArchHub(F);
            const auto Cut=[&](int J,double Depth,double Rad){
                const double A=UE_DOUBLE_PI*J/64.;
                const double Q=(F?Axle:-Axle)-(W+Rad)*FMath::Cos(A);
                const double V0=Sat((Hub+(W+Rad)*FMath::Sin(A)-Bottom())/(DeckZ(Q,S)-Bottom()));
                return Skin(Q,S,V0)-S*Y*Depth;
            };
            M.Patch(4,65,[&](int J,int K){
                return Cut(S>0?64-K:K,J*2.65,-.17*J);
            },Black);
            // Wheel tubs wrap over tread and leave clear room for loaded
            // travel; there is no vertical sheet intersecting the tread.
            M.Patch(3,65,[&](int J,int K){
                const auto P=Cut(S>0?64-K:K,7.95,0.);
                return P-S*Y*(J*11.)+Z*(J*.6);
            },Black);
        }
        auto Door=[&](double T) {
            const double Q=Zr?63.-148.*T:74.-159.*T;
            const double V=.074+.035*Sq(T);
            return Skin(Q,S,V)+S*Y*.08;
        };
        for(int K=0;K<36;++K) M.Line(Door(K/36.),Door((K+1)/36.),S*Y,.26,Black);
        for(double X0:{Zr?63.:74.,Zr?-85.:-85.})
            for(int J=0;J<20;++J)
            {
                const auto A=[&](double T){return Skin(X0+(X0>0.?-4.:13.)*T,S,.94-.86*T)+S*Y*.085;};
                if(!Zr || X0>0.) M.Line(A(J/20.),A((J+1)/20.),S*Y,.28,Black);
            }
        if(!Zr)
        {
            FVector Handle=Skin(-47.,S,.859);
            M.Rod(Handle+X*5.,Handle-X*6.,1.36,Paint,12,.60);
            M.Line(Handle+X*5.3+S*Y*.66-Z*1.3,Handle-X*6.3+S*Y*.66-Z*1.3,S*Y,.54,Black);
        }
    }

    // Camaro roof and rear-glass buck were fitted together to the same
    // exact manual VIN side and independent front 3Q; do not peg the roof
    // or side windows to a copied flat half-width. Corvette stays frozen.
    const double FrontFoot=Zr?94.:62.;
    const double RearFoot=Zr?-151.:(GmR8PhotoControl()?-157.:-169.7);
    const double FrontRoof=Zr?23.:10.;
    const double RearRoof=Zr?-53.:(GmR8PhotoControl()?-83.:-86.);
    const double Roof=Zr?122.62:(GmR8PhotoControl()?132.84:131.35);
    const double RoofW=Zr?57.2:(GmR8PhotoControl()?61.2:59.7);
    FVector GlassPlane(bool Front,double T,double U) const
    {
        const double Q=Front?FrontFoot:RearFoot;
        const double Up=Front?FrontRoof:RearRoof;
        const double H=BeltWidth(Front);
        const auto Base=Skin(Q,U*H/Body(Q).W,1.);
        const double A=Sq(U);
        return {FMath::Lerp(Base.X,Up,T)+(Front?3.5:-3.)*(1.-A)*4.*T*(1.-T),
            FMath::Lerp(Base.Y,U*RoofW,T)+1.60*U*4.*T*(1.-T),
            FMath::Lerp(Base.Z,Roof-3.3*A,T)+3.44*(1.-.49*A)*4.*T*(1.-T)};
    }
    double BeltWidth(bool F) const {return F?(Zr?72.4:76.8):(Zr?73.0:71.9);}
    void Greenhouse()
    {
        for(bool F:{true,false})
        {
            auto Pane=[&](double T,double U){return GlassPlane(F,T,U);};
            const double Side=.936;
            const auto Quad=[&](FMesh& Part,double A,double B,double L,double H,FColor Color) {
                auto At=[&](double T,double U){return Pane(FMath::Lerp(L,H,T),
                    FMath::Lerp(A,B,U*.5+.5));};
                if(&Part==&Glass) BodyBuck::LaminatedPane(Part,27,35,[&](double T,double U){
                    return At(T,F?U:-U);
                });
                else Part.Patch(27,35,[&](int J,int K){return At(J/26.,F?K/17.-1.:1.-K/17.);},Color);
            };
            Quad(M,-1.,-Side,0.,1.,Paint);
            Quad(M,Side,1.,0.,1.,Paint);
            Quad(M,-Side,Side,0.,.052,Black);
            Quad(M,-Side,Side,.958,1.,Black);
            if(!F && Zr)
            {
                Quad(M,-.161,.161,.052,.958,Paint);
                for(int J=0;J<6;++J) {
                    const double T=.18+.092*J;
                    M.Rod(Pane(T,-.140)+Z*.30,Pane(T,.140)+Z*.30,.47,Carbon,7,.72);
                }
                Quad(Glass,-Side,-.161,.052,.958,Ice);
                Quad(Glass,.161,Side,.052,.958,Ice);
            }
            else Quad(Glass,-Side,Side,.052,.958,Ice);
            if(F) BodyBuck::ParkedWipers(M,Pane,false);
        }
        M.Patch(34,41,[&](int J,int K){
            const double T=J/33., U=K/20.-1.;
            const auto R=GlassPlane(false,1.,U),F=GlassPlane(true,1.,U);
            return FMath::Lerp(F,R,T)+Z*(.78*4.*T*(1.-T)*(1.-Sq(U)));
        },Paint);
        for(double S:{-1.,1.})
        {
            auto SideAt=[&](double H,double U) {
                const auto A=GlassPlane(false,H,S), B=GlassPlane(true,H,S);
                const double Q=FMath::Lerp(A.X,B.X,U);
                const double Belt=FMath::Lerp(BeltWidth(false)/Body(RearFoot).W,BeltWidth(true)/Body(FrontFoot).W,U);
                const double Bulge=1.98*FMath::Sin(UE_DOUBLE_PI*U)*FMath::Sin(UE_DOUBLE_PI*H);
                return FVector(Q,FMath::Lerp(A.Y,B.Y,U)+S*(Bulge+(Body(Q).W*Belt-FMath::Lerp(BeltWidth(false),BeltWidth(true),U))*(1.-H)),
                    FMath::Lerp(A.Z,B.Z,U)+(DeckZ(Q,S*Belt)-FMath::Lerp(GlassPlane(false,0.,S).Z,GlassPlane(true,0.,S).Z,U))*(1.-H));
            };
            auto Bound=[&](int I,double H) {
                const double R=Zr ? .274+.18*Sq(H-.67)+.19*Sq(1.-H) :
                    .110+.17*Bell((H-.89)/.31)+.240*Sq(1.-H);
                const double F=(Zr?.959:.949)-.025*Sq(H-.56);
                const double P=(Zr?.458:.404)+.030*(H-.50);
                switch(I) {case 0:return 0.; case 1:return R; case 2:return P-.026;
                    case 3:return P+.026; case 4:return F; default:return 1.;}
            };
            auto SidePiece=[&](FMesh& Part,int A,int B,double L,double H,FColor Color) {
                Part.Patch(21,27,[&](int J,int K){
                    const double V=FMath::Lerp(L,H,J/20.);
                    return SideAt(V,FMath::Lerp(Bound(A,V),Bound(B,V),(S>0.?26-K:K)/26.));
                },Color);
            };
            SidePiece(M,0,1,0.,1.,Paint);
            SidePiece(M,4,5,0.,1.,Paint);
            SidePiece(M,1,4,0.,.085,Black);
            SidePiece(M,1,4,.947,1.,Paint);
            SidePiece(M,2,3,.085,.947,Black);
            SidePiece(Glass,1,2,.085,.947,Ice);
            SidePiece(Glass,3,4,.085,.947,Ice);
            MirrorAssembly(M,Zr?0:2,SideAt(.06,.88),S,Zr?Paint:Black);
            // Upholstered door case with upper sill, sculpted hand rest,
            // silver pull and perforated forward speaker insert.
            M.Loft({{-88.,3.3,35.,69.,S*77.},{-64.,5.,30.,76.,S*77.},{-17.,7.,31.,77.,S*77.},
                {31.,6.4,31.,77.,S*78.},{60.,3.1,38.,77.,S*76.}},Hide,.61,18);
            M.Loft({{-60.,2.7,54.,60.,S*71.},{-21.,4.9,53.,62.,S*70.},{16.,5.,54.,65.,S*70.},
                {42.,2.2,60.,65.,S*73.}},Fabric,.65,17);
            M.Rod({16.,S*67.,64.},{38.,S*71.5,68.},.79,Steel,10,.53);
            M.Oval({43.,S*70.8,50.},{11.6,1.1,9.0},Black,23);
            for(int J=-3;J<=3;++J) for(int K=-3;K<=3;++K)
                if(J*J+K*K<14) M.Oval({43.+2.66*K,S*70.,50.+2.2*J},{.17,.16,.17},Steel,6);
        }
    }
    void Aero()
    {
        const auto Under=[&](double U,double T) {
            const double Q=Nose-(Zr?11.:8.)-T*24.;
            auto P=Skin(Q,U,0.);
            P.Z=Bottom()-2.5+1.9*Sq(U);
            return P;
        };
        if(Zr&&!GmR8PhotoControl()) ZrFrontSplitter();
        else {
        M.Patch(6,53,[&](int J,int K){return Under(K/26.-1.,1.-J/5.);},Carbon);
        M.Patch(3,53,[&](int J,int K){return Under(K/26.-1.,0.)+Z*(J*.82);},Carbon);
        }
        for(double S:{-1.,1.})
        {
            M.Loft({{Zr?-103.:-119.,3.8,Bottom()+.1,Bottom()+3.8,S*85.},
                {-62.,4.1,Bottom()-.4,Bottom()+4.3,S*86.},{16.,4.4,Bottom()-.1,Bottom()+4.7,S*85.7},
                {Zr?83.:91.,2.7,Bottom()+.3,Bottom()+3.2,S*86.}},Carbon,.63,14);
                if(Zr&&!GmR8PhotoControl()){
                // One continuous outboard ZTK blade, rooted on the actual
                // side press. Fixed-coordinate stacked rods floated after
                // the formerly flat radiator cheeks were swept aft.
                M.Skin(19,14,[&](int J,double Angle) {
                    const double T=J/18., C=.5-.5*FMath::Cos(Angle);
                    const double Q=FMath::Lerp(Nose,173.8,T);
                    const auto Root=Skin(Q,S,.092+.107*T*T);
                    const double Width=4.6+6.8*Ease(T/.71)-2.0*Ease((T-.74)/.26);
                    return Root + S*Y*(-.48+Width*C)
                         + X*((1.-T)*2.4*C-1.8*T*C)
                         + Z*(C*(1.1+7.1*Sq(T))+.44*FMath::Sin(Angle));
                },Carbon);
                }else
            for(int J=0;J<(Zr?2:1);++J)
            {
                const double X0=Nose-21.-J*5.,Z0=Zr?21.+J*8.:25.;
                M.Skin(4,12,[&](int K,double T){
                    const double A=K/3.;
                    return FVector(X0-26.*A+8.9*FMath::Cos(T)*(1.-.43*A),
                        S*(86.+13.*A+FMath::Sin(T)*1.31),Z0+18.*A*A+.57*FMath::Sin(T));
                },Carbon);
            }
        }
        const double WX=Zr?-206.:-208.,WZ=Zr?123.:116.,WY=Zr?96.:81.;
        const auto Wing=[&](double U,double T,double Upper) {
            const double F=FMath::Abs(U);
            const double Chord=(Zr?25.:19.)*(1.-.18*Sq(F));
            return FVector(WX+6.*Sq(F)+Chord*(.5-T),WY*U,WZ+3.9*Sq(Sq(F))+Chord*(
                .143*T+.18*Upper*FMath::Sqrt(T)*(1.-T)));
        };
        M.Skin(39,20,[&](int J,double T){return Wing(J/19.-1.,.5-.5*FMath::Cos(T),FMath::Sign(FMath::Sin(T)));},Carbon);
        for(double S:{-1.,1.})
        {
            const double Side=(Zr?51.:55.)*S;
            const FVector Base=Skin(WX+16.,Side/Body(WX+16.).W,1.);
            M.Skin(11,14,[&](int J,double A){
                const double T=J/10.;
                return FMath::Lerp(Base-Z*.5,FVector(WX+2.,Side,WZ+1.5),T)+
                    FVector((9.-2.5*T)*FMesh::Round(FMath::Cos(A),.57),1.8*FMath::Sin(A),0.);
            },Carbon);
            M.Loft({{WX-18.,.87,WZ+3.,WZ+TipHeight()-2.,S*WY},
                {WX-8.,1.19,WZ+2.,WZ+TipHeight(),S*WY},
                {WX+7.,1.21,WZ+2.,WZ+TipHeight()-5.1,S*WY},
                {WX+15.,.73,WZ+3.,WZ+5.1,S*WY}},Carbon,.60,13);
        }
        // Four open exhaust bores; C8 grouped amidships, ZL1 spread.
        for(double S:{-1.,1.}) for(int J=0;J<2;++J)
        {
            const double Y0=S*((Zr?6.62:52.9)+J*(Zr?12.84:11.1));
            const double Z0=Zr?23.0:18.9;
            const double U=Y0/Body(-Tail).W;
            const double Q=Zr?ZrLowerPoint(U,.135).X+2.23:Skin(-Tail,U,0.).X+1.5;
            const double R=Zr?5.36:4.78;
            M.Mouth({Q+.9,R+.58,Z0-R-.58,Z0+R+.58,Y0},{Q-.55,R,Z0-R,Z0+R,Y0},
                {Q+9.,R-.25,Z0-R+.25,Z0+R-.25,Y0},Steel,.91);
        }
    }
    double TipHeight() const {return Zr?14.:8.5;}

    void Cabin()
    {
        Greenhouse();
        const double F=Zr?55.:46.,R=Zr?-94.:-118.;
        const auto Rig=GmRoadRig(Zr);
        // Put a continuous carpeted floor, forward toe wall and upper cowl
        // behind the dash. The dark lower cut must reveal cabin, not asphalt.
        const double Toe=FrontFoot+1.;
        M.Patch(13,29,[&](int J,int K){
            const double T=J/12.,U=K/14.-1.;
            return FVector(FMath::Lerp(Toe,R-3.,T),U*(73.0+2.*Bell((T-.53)/.34)),
                25.6+2.4*Sq(U)+.42*Ease((T-.65)/.35));
        },Fabric);
        M.Patch(13,29,[&](int J,int K){
            const double T=J/12.,U=1.-K/14.;
            return FVector(Toe+1.7*Sq(U)*T,75.*U,25.+(DeckZ(FrontFoot,U*.78)-25.1)*T);
        },Black);
        for(double S:{-1.,1.}) M.Patch(13,31,[&](int J,int K){
            const double U=(S>0.?K:30-K)/30.;
            const double Q=FMath::Lerp(R-3.,Toe,U);
            return FVector(Q,S*(74.+3.6*J/12.),26.+J/12.*(DeckZ(Q,S*.83)-26.));
        },Fabric);
        M.Loft({{R-3.,71.,25.,68.},{R+4.,74.,25.,73.},{R+9.,74.,26.,71.}},Black,.62,23);

        // Contoured upper dash: sweep the passenger shelf backwards only
        // near the side register. Keep the cluster brow separate from both
        // the center stack and the windscreen gasket.
        auto DashAt=[&](double T,double U) {
            const double Y0=73.*U;
            const double Rear=F-13.-(Zr?3.4:5.2)*Bell((U-.66)/.39)
                +(Zr?1.5:2.8)*Bell((U+.48)/.26);
            const double Head=FMath::Lerp(Rear,FrontFoot+1.,T);
            const double Z0=(Zr?84.:89.)+3.9*Bell((U+.48)/.24)-2.2*Sq(U);
            const double Edge=GlassPlane(true,0.,.93*U).Z-.48;
            return FVector(Head,Y0,FMath::Lerp(Z0,Edge,T)+1.4*FMath::Sin(UE_DOUBLE_PI*T));
        };
        M.Patch(21,37,[&](int J,int K){return DashAt(1.-J/20.,K/18.-1.);},FColor(54,57,61,177));
        M.Patch(13,37,[&](int J,int K){
            const double T=J/12.; const auto A=DashAt(0.,K/18.-1.);
            return A+FVector(4.*T+2.*Sq(T),0.,-T*(Zr?24.:23.));
        },Hide);
        for(int J=0;J<28;++J)
        {
            const double U=.12+.78*J/28.,V=.12+.78*(J+1)/28.;
            const auto A=DashAt(.014,U)-Z*3.8, B=DashAt(.014,V)-Z*3.8;
            M.Line(A-X*.41,B-X*.41,-X,.31,Steel);
        }
        for(double S:{-1.,1.})
        {
            const double Y0=Rig.Grip.Y*S;
            const double Hip=Zr?-50.:-60.;
            const FColor Side=Zr?FColor(61,36,38,193):Hide;
            M.Loft({{Hip-21.,20.,32.,44.,Y0},{Hip-13.,22.8,32.,44.,Y0},{Hip+11.,23.,32.,49.,Y0},
                {Hip+31.,20.5,34.,48.,Y0},{Hip+35.,17.4,35.,44.,Y0}},Fabric,.57,24);
            M.Skin(19,20,[&](int J,double T){
                const double V=J/18.,W=21.3-4.*V+1.8*Bell((V-.63)/.24);
                const double Y1=Y0+W*FMesh::Round(FMath::Cos(T),.67);
                return FVector(Hip-14.-18.5*V+4.4*FMesh::Round(FMath::Sin(T),.51),
                    Y1,40.+V*(Zr?52.:58.)-1.2*Sq(FMath::Cos(T)));
            },Fabric);
            for(double E:{-1.,1.})
            {
                M.Rod({Hip+25.,Y0+E*18.,46.},{Hip-8.,Y0+E*20.,48.},4.09,Side,13,.78);
                M.Rod({Hip-9.,Y0+E*20.,45.},{Hip-27.,Y0+E*16.,81.},4.2,Side,13,.88);
                M.Line({Hip-8.,Y0+E*18.2,48.},{Hip-25.,Y0+E*15.9,80.},-X,.25,FColor(134,42,49,193));
            }
            M.Oval({Hip-30.,Y0,Zr?94.:103.},{6.7,11.4,8.9},Side,26);
            M.Rod({Hip-2.,Y0-S*26.,29.},{Hip+2.,Y0-S*26.,49.},1.63,Black,10);
            M.Oval({Hip+2.,Y0-S*26.,49.},{2.3,2.01,3.17},Ruby,11);
        }
        M.Loft({{-87.,11.5,28.,49.},{-58.,12.5,28.,54.},{-19.,13.,28.,54.},
            {2.,12.,31.,59.},{22.,14.,34.,65.},{43.,16.,36.,Zr?73.:67.},{55.,13.,41.,75.}},Hide,.58,24);
        // Screen, gasket and shell are nested in their own frame coordinates.
        // X depth is monotonic so no housing can cut through the lit display.
        const FVector Info=Zr?FVector(31.,-3.5,86.):FVector(26.,.1,80.);
        const double ScreenHalfW=Zr?9.2:10.4,ScreenHalfH=Zr?5.4:5.35;
        const FVector ScreenRight(Zr?-.255:-.045,.997,0.);
        const FVector ScreenUp(Zr?.091:.239,0.,.983);
        const FVector FrontN=-FVector::CrossProduct(ScreenRight,ScreenUp).GetSafeNormal();
        const auto On=[&](double U,double V,double D){
            return Info+ScreenRight*U+ScreenUp*V+FrontN*D;
        };
        constexpr int NS=64;
        const auto Rim=[&](int K,double Trim,double Depth){
            const double A=2.*UE_DOUBLE_PI*K/NS;
            return On((ScreenHalfW+Trim)*FMesh::Round(FMath::Cos(A),.19),
                (ScreenHalfH+Trim)*FMesh::Round(FMath::Sin(A),.19),Depth);
        };
        M.Patch(5,NS,[&](int J,int K) {
            const double Tr[]={-1.0,.65,1.22,.91,.29},D[]={-4.25,-2.85,-.97,.025,.14};
            return Rim(NS-1-K,Tr[J],D[J]);
        },Black,true);
        const int SI=M.P.Num();
        M.Vertex(Info+FrontN*.12,FrontN,Screen);
        for(int K=0;K<NS;++K) M.Vertex(Rim(K,.28,.12),FrontN,Screen);
        for(int K=0;K<NS;++K) M.Tri(SI,SI+1+K,SI+1+(K+1)%NS);
        for(int J=0;J<4;++J) for(int K=0;K<5;++K)
        {
            const double U=2.78*(K-2),V=1.91*(J-1.5);
            M.Line(On(U-.56,V,.20),On(U+.56,V,.20),FrontN,.61,
                FColor(J==0?91:75,J==0?149:115,J==0?162:140,19));
        }
        for(int J=0;J<5;++J) M.Line(On(1.43*(J-2)-.37,-4.11,.20),On(1.43*(J-2)+.37,-4.11,.20),
            FrontN,.21,J==2?Pixel:Ice);
        // 2025 C8 console divides the cockpit with the sloped row of small
        // climate buttons. ZL1 uses paired round outlets and a short manual gate.
        if(Zr)
        {
            M.Loft({{-72.,2.4,48.,54.,14.},{-35.,2.8,48.,61.,14.},{1.,2.8,51.,69.,14.},
                {34.,2.5,57.,77.,14.}},Carbon,.52,16);
            for(int J=0;J<22;++J)
            {
                const double T=J/21.;
                const FVector P(-68.+101.*T,14.,54.5+22.5*T);
                M.Line(P-Y*1.22,P+Y*1.22,Z,.79,J%4==0?Pixel:Steel);
            }
            for(double J:{-2.,4.,10.}) M.Oval({J,-7.,62.4},{1.7,2.8,.85},Steel,10);
        }
        else
        {
            for(double S:{-1.,1.})
            {
                const FVector P(21.,S*5.6,72.2);
                M.Rod(P+X*4.2,P+X*.52,4.45,Black,24);
                Optics.Projector(M,P,-X,4.07);
                for(int J=-2;J<=2;++J) M.Line(P-X*.22+Z*(J*.86)-Y*2.47,
                    P-X*.22+Z*(J*.86)+Y*2.47,-X,.33,Black);
            }
            M.Oval(Rig.Selector-Z*8.5,{6.,4.4,2.8},Hide,21);
        }
        const FVector Gauge=Zr?FVector(35.8,-35.,91.):FVector(23.2,-37.,97.);
        M.Loft({{Gauge.X-.55,13.4,Gauge.Z-8.3,Gauge.Z+6.8,Gauge.Y},
            {Gauge.X+5.2,14.4,Gauge.Z-7.3,Gauge.Z+8.0,Gauge.Y},
            {Gauge.X+15.,15.1,Gauge.Z-13.,Gauge.Z+3.8,Gauge.Y}},Black,.53,25);
        M.Rod(Rig.Grip+X*1.6,Rig.Grip+X*25.+Z*3.4,3.61,Black,17,.79);
        const int Pedals=Zr?2:3;
        for(int J=0;J<Pedals;++J)
        {
            const double Y0=Rig.Grip.Y+(J-.5*(Pedals-1))*8.;
            M.Rod({F+7.,Y0,47.},{F-4.1,Y0,30.},.79,Steel,8);
            M.Oval({F-4.4,Y0,30.5},{1.48,2.75,J==Pedals-1?5.1:3.4},Steel,13);
        }
        // Engine must not invade the C8 two-seat compartment. The two
        // plenums are visible beneath the split hatch, aft of the bulkhead.
        if(Zr)
        {
            M.Loft({{-153.,38.,37.,75.},{-124.,45.,33.,81.},{-102.,42.,39.,78.},{-97.,37.,45.,74.}},Black,.57,26);
            for(double S:{-1.,1.})
            {
                M.Loft({{-148.,8.,72.,80.,S*18.},{-129.,10.5,73.,84.,S*18.},{-102.,9.,73.,80.,S*18.}},Steel,.58,18);
                M.Rod({-109.,S*32.,69.},{-146.,S*38.,71.},3.42,Carbon,13);
            }
        }
        else
        {
            // Small +2 seats behind Camaro's front Recaros.
            for(double S:{-1.,1.})
            {
                M.Loft({{-139.,21.,34.,44.,S*32.},{-124.,22.,34.,45.,S*32.},
                    {-102.,19.,34.,46.,S*32.}},Fabric,.62,19);
                M.Oval({-135.,S*32.,57.},{8.8,18.8,15.8},Hide,20);
            }
        }
    }
    int32 Build()
    {
        if(Zr)
        {
            if(!GmR8PhotoControl()) ZrFrontFascia();
            else Bumper(true,{0.,.11,.91,1.},{-1.,-.568,.568,1.},
                {{-.780,.518,.173,.263,-.34,.46,0},{0.,.466,.551,.320,0.,.46,0},
                 {.780,.518,.173,.263,.34,.46,0}});
            // The broad C8 rear heat outlets cannot share the light-pair
            // separator: its old 0.61 cut fell through the hole, folding
            // the surrounding face. Partition each row by its own ports.
            Zr1Diffuser();
            Bumper(false,{.455,.718},{-1.,-.285,.285,1.},
                {{-.713,.573,.208,.081,.09,.49,0},{.713,.573,.208,.081,-.09,.49,0}});
            Bumper(false,{.718,1.},{-1.,-.390,.390,1.},
                {{-.696,.852,.263,.100,-.12,.46,2},{.696,.852,.263,.100,.12,.46,2}});
            for(int J=0;J<24;++J)
            {
                const auto P=[&](int K){return Skin(-Tail,FMath::Lerp(-.285,.285,K/24.),.947)-X*.20;};
                M.Line(P(J),P(J+1),-X,.40,Black);
                Stop.Line(P(J),P(J+1),-X,.34,Hot);
            }
            DeckTile(FrontFoot,135.,-1.,1.);
            if(GmR8PhotoControl())
            {
                DeckTile(135.,173.,-1.,-.60);
                DeckTile(135.,173.,.60,1.);
                StockR8ZrDeckCut(135.,173.,-.60,.60,0,1.);
                StockR8ZrDeckCut(173.,227.,-1.,-.565,1,-1.);
                StockR8ZrDeckCut(173.,227.,.565,1.,1,1.);
                DeckTile(173.,227.,-.565,.565);
                DeckTile(227.,Nose,-1.,1.);
            }
            else
            {
                ZrCentreExtractor();
                ZrFormedFrontDeck();
            }
        }
        else
        {
            Bumper(true,{0.,.088,.715},{-1.,-.650,.650,1.},
                {{-.794,.363,.135,.177,-.34,.52,0},{0.,.394,.649,.268,0.,.42,0},
                 {.794,.363,.135,.177,.34,.52,0}});
            Bumper(true,{.715,1.},{-1.,-.543,.543,1.},
                {{0.,.875,.523,.066,0.,.46,0},
                 {-.746,.885,.191,.096,-.11,.51,1},{.746,.885,.191,.096,.11,.51,1}});
            Bumper(false,{0.,.204,.46,.71},{-1.,-.370,.370,1.},
                {{-.626,.101,.139,.085,0.,.52,3},{.626,.101,.139,.085,0.,.52,3}});
            Bumper(false,{.71,1.},{-1.,-.648,-.357,.357,.648,1.},
                {{-.778,.845,.119,.092,-.02,.50,2},{-.504,.842,.133,.098,0.,.50,2},
                 {.504,.842,.133,.098,0.,.50,2},{.778,.845,.119,.092,.02,.50,2}});
            // Satin hood wrap stops at the shaped bonnet perimeter, against
            // the metal fenders; it is not a raised overlapping applique.
            Surface(M,EPressFace::Deck,36,41,[&](int J,int K){
                const double T=J/35.;
                return FVector(FMath::Lerp(FrontFoot,Nose,T),(K/20.-1.)*(.843-.076*Ease(T)),1.);
            },FColor(25,26,29,226));
            for(double S:{-1.,1.}) Surface(M,EPressFace::Deck,36,15,[&](int J,int K){
                const double T=J/35.,W=.843-.076*Ease(T);
                return FVector(FMath::Lerp(FrontFoot,Nose,T),S*FMath::Lerp(W,1.,K/14.),1.);
            },Paint);
        }
        DeckTile(-Tail,RearFoot,-1.,1.);
        // Shoulder deck outside the glazed volume. The floor, footwells,
        // roof and rear bulkhead enclose air without a hidden solid at the waist.
        for(double S:{-1.,1.})
        {
            Flanks(S);
            Surface(M,EPressFace::Deck,43,19,[&](int J,int K){
                const double T=J/42.,Q=FMath::Lerp(RearFoot,FrontFoot,T);
                const double W=FMath::Lerp(BeltWidth(false)/Body(RearFoot).W,
                    BeltWidth(true)/Body(FrontFoot).W,T);
                return FVector(Q,S*FMath::Lerp(W,1.,K/18.),1.);
            },Paint);
        }
        Aero();
        PlatePos=Skin(-Tail,0.,.585)-X*.27;
        const int I=M.P.Num();
        Cabin();
        return I;
    }
};

inline FMesh GmRoadSteering(bool Zr)
{
    FMesh M;
    const double W=GmRoadRig(Zr).RimHalf;
    const double Height=Zr?14.7:16.0;
    auto Rim=[&](double A,double O=0.){
        const double V=FMath::Sin(A);
        return FVector(.11+1.22*Sq(V), (W+O)*FMesh::Round(FMath::Cos(A),Zr?.71:.91),
            FMath::Max(Zr?-.868:-.901,FMesh::Round(V,Zr?.79:.92))*(Height+O));
    };
    M.Skin(67,16,[&](int J,double T){
        const double A=2.*UE_DOUBLE_PI*J/66.;
        auto P=Rim(A,1.75*FMath::Cos(T));
        return P+X*(1.55*FMath::Sin(T));
    },Hide,false);
    for(double S:{-1.,1.})
    {
        M.Rod({0.,S*3.9,0.},{.40,S*(W-1.0),1.23},2.26,Carbon,15,.55);
        M.Line({-1.66,S*7.0,-.61},{-1.24,S*12.8,1.25},-X,.61,Steel);
        for(int J=0;J<3;++J) M.Oval({-1.70,S*(8.0+J*1.7),.44+J*.41},{.45,.54,.48},Black,9);
        M.Rod({.73,S*2.9,-2.1},{1.24,S*(Zr?8.4:5.6),-Height+1.9},1.83,Carbon,13,.56);
        if(Zr) M.Rod({2.7,S*12.,-2.4},{2.9,S*13.,5.2},1.09,Steel,11,.54);
    }
    M.Loft({{-2.70,3.8,-3.12,3.16},{-2.17,Zr?6.5:6.24,-5.8,5.7},
        {-.46,Zr?6.7:6.75,-6.51,6.02},{2.70,5.31,-5.2,4.8}},Hide,Zr?.65:.84,32);
    return M;
}

inline FMesh GmRoadReadout(int Gear,int Band,bool Zr)
{
    FMesh M;
    const FVector C=Zr?FVector(35.0,-35.,91.):FVector(22.6,-37.,97.);
    auto At=[&](double U,double V){return C+FVector(-.035*V,U,V);};
    const auto Bar=[&](double A,double B,double D,double E,double W,FColor Color){
        M.Line(At(A,B),At(D,E),-X,W,Color);
    };
    M.Patch(2,2,[&](int J,int K){return At(K?-12.4:12.4,J?5.7:-5.7);},Screen);
    // Every sampled RPM/gear has identical vertex and triangle topology.
    // UE's UpdateMeshSection changes attributes, not the index buffer.
    if(Zr)
    {
        for(int J=0;J<18;++J) {
            const double T=J/17., U=-10.8+21.6*T;
            const double V=2.1+2.3*Ease(T);
            Bar(U,V,U+.51,V+.05,1.21,J>=Band?FColor(45,58,67,113):J>14?Hot:Pixel);
        }
        for(double S:{-1.,1.}) for(int J=0;J<5;++J)
            Bar(S*6.16,-.58-.80*J,S*(9.28+.18*J),-.58-.8*J,.28,S<0?Ice:Pixel);
    }
    else
    {
        for(double S:{-1.,1.})
        {
            const double H=S*7.92;
            for(int J=0;J<=32;++J)
            {
                const double T=(-.72+1.44*J/32.)*UE_DOUBLE_PI;
                const double U=FMath::Sin(T),V=FMath::Cos(T);
                Bar(H+3.68*U,3.78*V,H+3.99*U,4.17*V,J%4?.13:.27,J>28&&S<0?Ruby:Ice);
            }
            const double T=UE_DOUBLE_PI*(-.72+1.44*Sat(Band/18.));
            Bar(H+.4*FMath::Sin(T),.4*FMath::Cos(T),H+3.65*FMath::Sin(T),3.74*FMath::Cos(T),.29,Hot);
        }
    }
    if(!Zr)
    {
        for(int K=0;K<4;++K)
        {
            const double U=(K-1.5)*2.33,V=4.26;
            for(int J=0;J<9;++J)
            {
                const double A=UE_DOUBLE_PI*(-.87+J*.204),B=A+.115;
                Bar(U+.83*FMath::Sin(A),V+.83*FMath::Cos(A),
                    U+.83*FMath::Sin(B),V+.83*FMath::Cos(B),.116,Ice);
            }
            const double T=K==0?-.43:K==1?.23:K==2?-.11:.18;
            Bar(U,V,U+.65*FMath::Sin(T),V+.63*FMath::Cos(T),.14,Hot);
        }
    }
    static constexpr int Bits[10]={63,6,91,79,102,109,125,7,127,111};
    const int V=Bits[FMath::Clamp(Gear,0,9)];
    auto Segment=[&](int Bit,double A,double B,double D,double E) {
        Bar(A,B,D,E,.35,V&Bit?Pixel:Screen);
    };
    Segment(1,-1.1,1.9,1.1,1.9); Segment(2,1.1,1.9,1.1,0.);
    Segment(4,1.1,0.,1.1,-1.9); Segment(8,-1.1,-1.9,1.1,-1.9);
    Segment(16,-1.1,-1.9,-1.1,0.); Segment(32,-1.1,0.,-1.1,1.9);
    Segment(64,-1.1,0.,1.1,0.);
    return M;
}

struct FGmRoadAxle
{
    const bool Zr,Front;
    const double Side,R,H,B,Disc;
    const FVector Axis;
    FGmRoadAxle(bool bZr,bool bFront,double Sign):Zr(bZr),Front(bFront),Side(Sign),
        R(Zr?(Front?33.65:35.295):(Front?33.28:33.88)),
        H(Zr?(Front?13.75:17.25):(Front?15.25:16.25)),
        B(Zr?(Front?25.40:26.67):24.13),
        Disc(Zr?(Front?20.:19.5):(Front?19.5:18.25)),Axis(Side*Y) {}
    static FVector Radial(double A){return X*FMath::Cos(A)+Z*FMath::Sin(A);}
    void Revolve(FMesh& M,std::initializer_list<FVector2D> Profile,FColor Tint,int N=60) const
    {
        M.Patch(int32(Profile.size()),N,[&](int J,int K){
            const auto& P=Profile.begin()[J];
            return Axis*P.X+P.Y*Radial(Side*UE_DOUBLE_PI*2.*K/N);
        },Tint,true);
    }
    FMesh RollingMesh() const
    {
        FMesh M;
        const FVector2D P[]={{-H+1.6,B+.11},{-H+.22,B+1.33},{-H+.06,R-2.7},
            {-H+.76,R-1.24},{-H+2.6,R-.10},{-H+3.0,R},{-H*.51,R},{-H*.46,R-.55},
            {-H*.40,R},{-1.35,R},{-1.08,R-.63},{1.1,R-.63},{1.39,R},
            {H*.40,R},{H*.46,R-.55},{H*.51,R},{H-3.0,R},{H-2.6,R-.10},{H-.76,R-1.24},
            {H-.06,R-2.7},{H-.22,B+1.33},{H-1.6,B+.11}};
        M.Skin(UE_ARRAY_COUNT(P),72,[&](int J,double A){return Y*P[J].X+P[J].Y*Radial(A);},Rubber,false,true);
        const FColor Rim(49,51,56,136),Sheen(74,76,80,145);
        Revolve(M,{{-H+1.4,B-.07},{-H+1.5,B-.96},{H-1.75,B-.94},{H-.82,B-.66},
            {H-.55,B-.19},{H-.7,B+.18},{H-1.56,B+.31}},Rim,72);
        Revolve(M,{{H-.69,B-.71},{H-.46,B-.33},{H-.54,B-.06}},Sheen,72);
        const double Inner=H-(Zr?8.1:8.8);
        Revolve(M,{{Inner-.48,10.2},{Inner-.45,Disc-.21},{Inner-.22,Disc},
            {Inner+.54,Disc},{Inner+.67,Disc-.25},{Inner+.67,10.2}},Steel,58);
        Revolve(M,{{Inner+.67,10.2},{Inner+1.8,8.6},{H-3.3,6.4}},Rim,30);
        Revolve(M,{{H-3.4,6.4},{H-2.5,5.8},{H-2.10,2.8},{H-2.20,.15}},Rim,36);
        for(int K=0;K<5;++K) {
            const auto Face=Axis*(H-2.27)+Radial(K*2.*UE_DOUBLE_PI/5.)*(Zr?(Front?6.0:6.5):6.0);
            M.Rod(Face-Axis*.49,Face+Axis*.21,.51,Steel,8);
        }
        for(int K=0;K<(Zr?10:5);++K) for(double S:{-1.,1.})
        {
            const double A=2.*UE_DOUBLE_PI*K/(Zr?10.:5.),Split=Zr?.155:.133;
            if(Zr && S>0.) continue;
            M.Skin(13,12,[&](int J,double T){
                const double F=J/12.,R0=FMath::Lerp(Zr?5.86:5.72,B-.55,F);
                const double Sweep=A+S*Split*Ease(F)+(Zr?.056:-.035)*F;
                const auto Rad=Radial(Sweep),Tan=Radial(Sweep+UE_DOUBLE_PI*.5);
                return Axis*(H-3.89+2.85*F*F+.60*FMath::Sin(T))
                    +Rad*R0+Tan*((Zr?.71:1.35)-.26*F)*FMath::Cos(T);
            },Rim);
        }
        return M;
    }
    FMesh BrakeCaliper() const
    {
        FMesh M;
        const double H0=H-(Zr?8.1:8.8),A=Front?2.92:.27;
        const auto At=[&](double T,double H1,double D) {
            return Radial(A+.46*T)*(Disc-4.12+4.66*H1+.95*Sq(T))+Axis*(H0+D);
        };
        const FColor C=Zr?FColor(212,172,38,128):FColor(172,31,35,109);
        M.Skin(17,16,[&](int J,double T){
            const double F=J/8.-1.;
            return At(F,.5+.5*FMesh::Round(FMath::Sin(T),.58),
                (2.25-.27*Sq(F))*FMesh::Round(FMath::Cos(T),.57));
        },C);
        for(double T:{-.52,0.,.52}) M.Rod(At(T,.57,2.0),At(T,.57,2.37),.46,Steel,9);
        return M;
    }
};
