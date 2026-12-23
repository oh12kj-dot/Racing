// Included inside RoadArt after the shared mesh and colour definitions.
// Reference dimensions in cm, +X forward, +Y passenger side, Z=0 road plane.
// These coachworks have separate panel paths from the FR starter models.
#pragma once

constexpr FShape NewDimensions[]={
    // G87 notchback: the roof runs back to about the rear axle and a steep
    // backlight lands on a short (~48 cm) boot lid (rear 3/4 photo, 2023 car).
    {137.35,222.25,236.32,94.35,140.3,33.755,33.95, 74.,188.,7.,140.,56.5,BodyBuck::Two},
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
    // The G87 cabin tapers towards the boot while the wing keeps its width,
    // so the quarter shows a rounded shelf below the window. The glazing seam
    // therefore moves inboard behind the door.
    double Open(double Q) const
    {
        return Mid?Opening:FMath::Lerp(Opening,.785,Ease((-Q-45.)/95.));
    }
    FVector Skin(double Q,double U,double V=1.) const
    {
        DressCorner(D,Mid?4:3,Q,U,V);
        FVector P=Section(Q,U,V);
        // Above the arch, the G87 optical cover returns aft of the
        // wheelhouse front tangent. Repartition the upper wing instead
        // of pinning the tip to the bumper. The opening itself and the
        // bonnet seam are fixed points of this relief.
        if(!Mid && Q>150. && Q<180. && FMath::Abs(U)>.875)
        {
            const double StopAt=FMath::Lerp(D.Axle+D.FrontR+3.9,150.,Ease((P.Z-54.)/24.));
            const double Runout=FMath::Max(0.,Q-StopAt);
            const double Blend=Ease((180.-Q)/12.)*Ease((FMath::Abs(U)-.875)/.125);
            P.X-=.608*Blend*(Runout-3.*(1.-FMath::Exp(-Runout/3.)));
        }
        return P;
    }
    FVector Section(double Q,double U,double V=1.) const
    {
        const bool Front=Q>0.;
        const double End=Front?D.Nose:D.Tail,T=FMath::Abs(U),A=FMath::Abs(Q);
        const double Over=Sat((A-D.Axle)/(End-D.Axle));
        const double Tuck=Ease((A-D.Axle-40.)/(End-D.Axle-40.));
        const double Hip=Bell((A-D.Axle)/(Mid?59.:60.));
        const double Haunch=Front||Mid?0.:Ease((-Q-50.)/75.);
        const BodyBuck::FSection Loft=D.Sections.At(Q);
        // Measure the inward sweep separately from the side elevation.
        // At the corners the bumper turns in toward the undersill, rather
        // than retaining the vertical wall of the fender.
        const double Roll=(Mid?7.4:Front?4.4:2.2)*Tuck*Sq(1.-V);
        const double Bulge=Loft.Ridge*(1.-.85*Haunch)*Bell((T-(Mid?.80:.79))/(Front?(Mid?.25:.203):(Mid?.22:.14)))
            +(Mid?4.3*Tuck*Bell((T-.78)/(Front?.285:.24)):0.);
        const double Fold=Mid ? 3.65*Bell((V-.56)/.28) : 1.83*Bell((V-.58)/.18)-.89*Bell((V-.74)/.13);
        const double Edge=Mid ? 5.1 : 3.6;
        // A shallow concavity travels from the front door edge to the
        // side intake on the 982. The fold is in the actual door surface,
        // not a separate bar casting a straight shadow across the door gap.
        const double Door=Mid ? Ease((78.-Q)/43.)*Ease((Q+80.)/31.) : 0.;
        const double RollLine=.221+.145*Ease((9.-Q)/74.);
        const double ShoulderReturn=Door*(2.03*Bell((V-RollLine)/.07)
            -2.64*Bell((V-.483)/.172)+1.36*Bell((V-.784)/.054))+
            (Mid?0.:1.57*Bell((V-.756)/.103)*Hip-1.62*Bell((V-.335)/.166)*Bell(Q/68.));
        const double Outer=Loft.Span-(1.-Hip)*Fold-5.5*Sq(1.-V)+ShoulderReturn
             -FMath::Lerp(Edge*Sq(Sq(Sq(V))),FMath::Lerp(8.5,4.5,Tuck)*Sq(Sq(Sq(Sq(V)))),Haunch)+1.08*Hip*Bell((V-.62)/.24)-Roll
             +(Mid?1.35*Bell((V-.672)/.113):1.38*Bell((V-.772)/.072))*Bell(Q/81.)
             -(Mid?3.8:2.7)*Sq(Over)*Sq(Sq(T))*Tuck;
        // There is a low central valley between the 982 lamp nacelles;
        // the G87 has a much flatter front rail between the two wings.
        // Die out the blade lines above it, not through the whole bumper.
        const double Crease=Front ? (Mid ? -.64*Bell((T-.531)/.117) :
            .51*Bell((T-.376)/.13)+.73*Bell((T-.69)/.13)
            -.25*Bell((T-.551)/.14))*Ease(Q/80.)*Ease((End-Q)/(Mid?49.:38.)) : 0.;
        const double Height=Loft.Z+Bulge+Crease-(Mid?4.98:2.91)*Sq(Sq(Sq(T)))
            -(Front?(Mid?5.14:1.07):(Mid?6.6:3.7*(1.-Haunch)))*Tuck*Sq(Sq(T))
            -Haunch*FMath::Lerp(13.,11.,Tuck)*Ease((T-.68)/.32);
        const double Rebate=Mid ? 2.2*Bell((V-.735)/.063)*Ease((.60-T)/.19) :
            6.4*Bell((V-.532)/.126)*Ease((.792-T)/.21)+2.15*Bell((V-.341)/.054);
        const double Shoulder=Front ? (Mid ? 1.6 : 2.43)*Bell((V-(Mid?.619:.476))/.157)*Bell((T-.732)/.26)
            : Rebate+(Mid?10.7:8.6)*Sq(1.-V)+(Mid?2.1:3.1)*Bell((V-.248)/.111)*Ease((T-.52)/.34)
              ;
        // A long, draped 982 lens on a rounded quarter, or a short and
        // tightly turned G87 under a proud boot lip with a faceted cheek.
        const double RearPress=Front?0.:Mid?
            2.4*Bell((V-.855)/.115)*Ease((T-.315)/.31)
            -2.4*Bell((V-.533)/.225)*Bell((T-.66)/.34):
            3.28*Bell((V-.690+.073*Ease((T-.414)/.199))/.083)*Ease((.932-T)/.286)
            // Corner recess: shallow beside the plate panel, deepest against
            // the upright wall that carries the reflector.
            // The wall is upright in the car, so place it in centimetres.
            +FMath::Lerp(3.,7.6,Sat((T*Outer-56.)/22.))*Ease((T*Outer-55.6)/1.5)
                *Ease((FMath::Min(RecessWall,.94*Outer)+1.1-T*Outer)/2.2)
                *Ease((V-.165-.15*(.92-T))/.03)*Ease((.615-V)/.03);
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
        const double EndTravel=Depth-Plane+RearPress+FrontDraw+(Mid?12.2:6.1)*Sq(Sq(T))*(.62+.38*Sq(1.-V));
        // A monotone longitudinal sweep keeps the welded fender normal
        // from turning backwards when a corner is heavily tucked.
        const double Along=Sat((A-D.Axle-40.)/Run);
        const double XShift=FMath::Pow(Along,1.12)*DrawLimit(EndTravel,.83*Run);
        const FVector P=BodyBuck::JoinGlass({Q+(Front?-1.:1.)*XShift,U*Outer,
            FMath::Lerp(12.+(Front?(Mid?3.8:2.8):(Mid?8.3:6.65))*Tuck*Sq(T),Height,V)},
            Mid?4:3,D,Q,U,V,Open(Q),Loft.Z,Height);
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
            // The tail aperture turns in over a painted radius to a black
            // gasket, with the lens seated below the surrounding sheet.
            const bool Rolled=Lens&&Out.X<0.;
            const double Scale=J<=1 ? 1. : J==2 ? (Rolled?.984:1.) : J==3 ? .947 : .90;
            const double Inset=J==1 ? 0. : J==2 ? (Rolled?.62:.08) : J==3 ? (Rolled?1.75:.92) : Depth;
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
        Ring(1,2,Lens&&Out.X<0.?Surround:Edge); Ring(2,2,Edge); Ring(3,2,Lens?Black:Carbon);
        const auto Cover=[&](FMesh& Part,int Row,FVector Centre,FColor Colour){
            const int I=Part.P.Num();
            Part.Vertex(Centre,Out,Colour);
            for(int K=0;K<N;++K) Part.Vertex(Loop(K,Row),Out,Colour);
            for(int K=0;K<N;++K) Part.Tri(I,I+1+K,I+1+(K+1)%N);
        };
        Cover(M,4,Rim(0.,0.)-Depth*Out,Inlet);
        if(Lens) Optics.Lens(Out.X<0. && Mid,Out,[&](double U,double V){return Out.X<0.?Rim(.982*U,.982*V):Rim(U,V);},Power,Out.X<0.?.86:.08,Out.X<0.?.63:1.14,N);
    }
    // The lens is not confined to the old front plane. Unroll the whole
    // nose, including both ends of the deck, up to the wheelhouse seam.
    // See docs/road-pair-982-g87.md for input views, held views and units.
    struct FForebody
    {
        FNewCoach& Car;
        FMesh& M;
        FOpticalHardware& Optics;
        using UV=FVector2D;
        struct FBand
        {
            double H;
            double XPos[9];    // longitudinal sections, in cm
            double Turn[5];    // true Y of the outer five stations
            double Lift[9]{};  // local Z minus the approximately horizontal datum
        };
        static constexpr int32 Rows=15,Cols=10;
        static constexpr double Stations[Cols]={0.,29.,45.,58.,68.,75.,82.,90.,98.,108.};
        FVector Net[Rows][Cols];
        double Levels[Rows];
        static int CrestIndex(bool IsMidEngine) { return IsMidEngine?44:45; }
        static double Join(const FNewCoach& Owner)
        {
            const double A=(CrestIndex(Owner.Mid)-6)*UE_DOUBLE_PI/64.;
            return Owner.D.Axle-(Owner.D.FrontR+3.9-.32)*FMath::Cos(A);
        }
        // The wing continues around the actual opening, including six
        // short tangent intervals. Keep those very vertices, not another
        // sampling of their curve (a source of cracks in grazing light).
        int Wing[2][77]{};
        int BonnetStart=0;
        static constexpr int DeckSegments=88;
        struct FRailPoint { double At; int Index; };
        struct FRail
        {
            TArray<FRailPoint> Nodes;
            void Add(double P,int Index)
            {
                int I=0;
                while(I<Nodes.Num() && Nodes[I].At<P-1.e-6) ++I;
                if(I<Nodes.Num() && FMath::Abs(Nodes[I].At-P)<1.e-6) return;
                for(int J=Nodes.Add(FRailPoint{P,Index});J>I;--J) Swap(Nodes[J],Nodes[J-1]);
            }
        };
        FRail Outer[2],Crown;

        void Stitch(const FRail& Edge,const TArray<int>& Back)
        {
            int I=0,J=0;
            const auto& Front=Edge.Nodes;
            // The two charts supply different one-sided derivatives.
            // Where they meet, share the opposite limiting normal over
            // the last few centimetres. Keep positions and cut edges fixed.
            TArray<FVector> Blended;
            const auto Average=[&](int A,int Count,auto Fetch) {
                FVector Sum=FVector::ZeroVector;
                double Weight=0.;
                const FVector P=M.P[A],N=M.N[A];
                for(int K=1;K<Count;++K)
                {
                    const int B=Fetch(K-1),C=Fetch(K);
                    const double Length=FMath::Sqrt((M.P[C]-M.P[B]).SizeSquared());
                    const double Q=(P-(M.P[B]+M.P[C])*.5).SizeSquared();
                    if(Q>49.) continue;
                    const double W=Length*Sq(1.-Q/49.);
                    Sum+=(M.N[B]+M.N[C])*(.5*W);
                    Weight+=W;
                }
                return Weight>1.e-6 ? (N+.53*Sum.GetSafeNormal()).GetSafeNormal() : N;
            };
            for(const FRailPoint& Node:Front)
                Blended.Add(Average(Node.Index,Back.Num(),[&](int K){return Back[K];}));
            for(int K0=1;K0<Back.Num()-1;++K0)
                M.N[Back[K0]]=Average(Back[K0],Front.Num(),[&](int K){return Front[K].Index;});
            for(int K=1;K<Front.Num()-1;++K) M.N[Front[K].Index]=Blended[K];

            while(I+1<Front.Num() || J+1<Back.Num())
            {
                const int A=Front[I].Index,B=Back[J];
                if(J+1==Back.Num() || (I+1<Front.Num() &&
                    (M.P[Front[I+1].Index]-M.P[B]).SizeSquared()<(M.P[A]-M.P[Back[J+1]]).SizeSquared()))
                    M.Tri(A,B,Front[++I].Index);
                else M.Tri(A,B,Back[++J]);
            }
        }
        void Marry()
        {
            for(int I=0;I<2;++I)
            {
                TArray<int> Back;
                for(int J=21;J>0;--J) Back.Add(Wing[I][76]+J);
                for(int K=76;K>=CrestIndex(Car.Mid);--K) Back.Add(Wing[I][K]);
                const int A=Wing[I][CrestIndex(Car.Mid)],B=BonnetStart+I*DeckSegments;
                M.N[A]=M.N[B]=(M.N[A]+M.N[B]).GetSafeNormal();
                Stitch(Outer[I],Back);
            }
            TArray<int> Deck;
            for(int K=0;K<=DeckSegments;++K) Deck.Add(BonnetStart+K);
            Stitch(Crown,Deck);
        }
        UV Hem(UV A) const
        {
            const double Top=Levels[Rows-1];
            A.X-=4.*FMath::Sign(A.X)*Ease((FMath::Abs(A.X)-96.)/12.);
            A.Y-=1.67*Ease((A.Y-Top+4.8)/4.8);
            return A;
        }

        explicit FForebody(FNewCoach& In):Car(In),M(In.M),Optics(In.Optics)
        {
            // X,Y,Z are vehicle-space. The diagonal to the outboard
            // returns is *not* a copy of a photographed pixel curve.
            // Width and rake change independently through each lamp.
            static constexpr FBand Porsche[Rows-1]={
                {12.,  {217.5,216.5,213.,208.,203.,198.,193.,184.,173.}, {68.,74.6,78.9,81.4,82.3}, {0.,0.,0.,.1,.3,.5,.6,.6,.2}},
                {16.5, {223.4,221.4,217.,211.8,205.5,200.6,194.9,189.5,177.}, {68.,74.9,80.2,82.6,83.2}, {0.,0.,-.1,.13,-.8,-.8,-.8,-.9,-.5}},
                {20.5, {221.8,220.4,216.6,210.7,204.8,199.7,194.6,188.9,177.2}, {68.,74.9,80.3,82.6,83.4}},
                {26.,  {223.1,220.8,215.6,210.3,204.1,199.2,194.2,188.5,177.3}, {68.,74.9,80.1,82.5,84.}},
                {34.3, {223.414,221.6,216.5,211.8,205.3,200.3,195.,189.1,177.6}, {68.,74.8,79.7,82.8,84.7}},
                {38.7, {222.9,220.,215.4,210.7,204.6,199.7,194.,189.2,177.5}, {68.,74.5,79.,82.8,84.9}},
                {41.4, {222.,219.5,214.6,209.5,203.6,198.6,193.6,188.7,177.8}, {68.,74.4,78.8,82.8,85.2}},
                {46.,  {219.9,217.6,212.6,208.1,202.8,197.7,192.7,187.7,177.}, {68.,74.4,78.8,82.8,85.7}},
                {51.,  {214.2,211.9,207.6,203.4,198.5,193.5,188.9,183.5,175.}, {68.,74.3,78.8,82.7,85.7}},
                {58.,  {205.,202.6,196.8,192.97,189.82,183.8,178.05,171.7,166.9}, {68.,74.3,78.7,82.7,85.5}},
                {63.5, {193.9,192.,189.47,187.63,184.27,179.55,174.48,167.35,164.4}, {68.,74.3,78.6,82.4,84.1}, {0.,0.,0.,0.,0.,0.,0.,.1,.87}},
                {70.,  {172.8,174.,178.4,179.66,174.3,168.13,164.84,162.93,161.99}, {68.,74.4,78.4,81.3,82.}, {0.,0.,0.,0.,0.,0.,0.,.64,.79}},
                {75.,  {155.9,158.2,164.25,169.37,166.4,160.5,157.4,154.87,152.45}, {68.,74.5,78.1,80.9,82.1}, {-1.1,-.9,-.3,0.,0.,0.,0.,-.1,.13}},
                {79.,  {144.2,145.3,150.42,154.5,155.6,154.3,151.2,148.6,145.9}, {68.,74.6,78.1,80.7,82.2}, {-2.7,-2.4,-1.1,.24,.47,0.,-.54,-1.4,-2.2}}
            };
            static constexpr FBand Two[Rows-1]={
                {12., {214.6,214.3,213.6,212.1,209.7,205.9,201.5,195.8,186.1}, {68.,74.9,81.2,84.7,86.8}},
                {15., {217.,216.3,215.4,214.7,212.6,209.2,205.7,198.4,188.2}, {68.,75.,81.8,85.8,87.4}},
                {19., {218.8,218.2,217.5,216.1,213.5,209.4,205.7,198.2,188.5}, {68.,75.,81.9,86.2,88.1}},
                {29., {219.1,218.8,217.6,215.9,213.8,209.9,205.9,198.6,188.4}, {68.,75.,82.,86.5,89.1}},
                {39., {220.1,219.9,218.7,216.4,213.6,210.3,205.8,198.3,188.2}, {68.,75.,82.,86.8,89.9}},
                {44., {220.2,220.1,218.8,214.6,210.5,207.7,204.,197.9,188.}, {68.,75.,82.,87.,90.2}},
                {49., {221.8,221.3,218.9,211.,206.9,204.,201.1,195.8,187.3}, {68.,75.,82.,87.,90.4}},
                {56., {222.1,221.2,218.6,211.3,207.3,203.4,199.2,193.3,185.3}, {68.,75.,82.,87.,90.4}},
                {61., {222.,221.1,218.,211.2,207.1,203.44,198.72,191.8,182.91}, {68.,75.,81.4,86.6,90.1}},
                {67., {221.4,220.3,216.15,207.4,201.5,196.2,191.21,181.5,175.02}, {68.,75.,81.,85.8,90.17}, {0.,0.,0.,0.,0.,0.,0.,.3,1.6}},
                {72., {218.4,217.7,212.47,200.15,192.8,186.62,180.37,174.83,169.9}, {68.,75.,80.6,85.2,88.34}, {0.,0.,0.,0.,0.,0.,0.,0.,1.9}},
                {77., {210.3,209.2,203.3,194.3,184.15,177.,173.2,171.02,168.66}, {68.,75.,80.3,84.7,87.84}, {0.,0.,0.,0.,0.,0.,0.,0.,1.5}},
                {82., {195.3,194.8,191.7,184.9,177.9,172.1,169.6,167.37,164.9}, {68.,75.,80.2,84.5,87.45}, {-.45,-.31,0.,.3,.4,.3,0.,1.13,2.46}},
                {87., {173.6,173.4,172.2,168.8,166.1,164.,162.46,161.3,159.26}, {68.,75.,80.3,84.5,87.2}, {-.25,-.1,.1,.7,1.,.9,.58,.63,.44}}
            };
            const double Split=Car.Mid?70.:82.,Top=Car.Mid?84.:92.;
            const double End=Car.D.Axle+Car.D.FrontR+3.9,Seam=Join(Car);
            for(int J=0;J<Rows-1;++J)
            {
                const FBand& B=Car.Mid?Porsche[J]:Two[J];
                Levels[J]=B.H;
                for(int K=0;K<Cols-1;++K)
                    Net[J][K]=FVector(B.XPos[K],K<4?Stations[K]:B.Turn[K-4],B.H+B.Lift[K]);
                Net[J][Cols-1]=B.H<=Split ? Car.Skin(End,1.,(B.H-12.)/(Split-12.)) :
                    Car.Skin(FMath::Lerp(End,Seam,(B.H-Split)/(Top-Split)),1.);
            }
            Levels[Rows-1]=Top;
            for(int K=0;K<Cols;++K) Net[Rows-1][K]=Car.Skin(Seam,TopU(Stations[K]));
        }
        double TopU(double T) const
        {
            constexpr double MR[]={0.,.34,.528,.679,.797,.875,.922,.951,.974,1.};
            constexpr double FR[]={0.,.32,.496,.64,.75,.828,.891,.934,.964,1.};
            return Interpolate(Stations,Cols,FMath::Abs(T),[&](int K){return Car.Mid?MR[K]:FR[K];});
        }
        template<class Fn>
        static auto Interpolate(const double* Knots,int Count,double Value,Fn Read)->decltype(Read(0))
        {
            int I=0;
            while(I+2<Count && Value>Knots[I+1]) ++I;
            const double L=Knots[I+1]-Knots[I],U=Sat((Value-Knots[I])/L);
            const auto A=Read(I),B=Read(I+1);
            const auto A0=I==0 ? A*2.-B : Read(I-1);
            const auto B1=I+2==Count ? B*2.-A : Read(I+2);
            const auto DA=(B-A0)*(L/(I==0 ? L*2. : Knots[I+1]-Knots[I-1]));
            const auto DB=(B1-A)*(L/(I+2==Count ? L*2. : Knots[I+2]-Knots[I]));
            const auto Delta=B-A;
            return A+U*(DA+U*((3.*Delta-2.*DA-DB)+U*(DA+DB-2.*Delta)));
        }
        FVector At(double S,double H) const
        {
            const double T=FMath::Abs(S);
            FVector P=Interpolate(Levels,Rows,H,[&](int J) {
                return Interpolate(Stations,Cols,T,[&](int K) { return Net[J][K]; });
            });
            if(T<29.)
            {
                // C1 through the reflection plane; retain an exact
                // horizontal coordinate, including on the centre duct.
                const double A=T/29.;
                const FVector Delta=Interpolate(Levels,Rows,H,[&](int J) { return Net[J][1]-Net[J][0]; });
                P-=FVector(Delta.X,0.,Delta.Z)*(A*Sq(1.-A));
            }
            if(H>Levels[Rows-2])
            {
                // The upper boundary terminates at the existing buck.
                // Match both its position and tangent into the bonnet.
                const double R=Levels[Rows-1],U=Sat((H-Levels[Rows-2])/(R-Levels[Rows-2]));
                const double Q=Join(Car),V=TopU(T);
                const FVector A=Car.Skin(Q,V);
                const FVector L=Interpolate(Stations,Cols,T,[&](int K){return Net[Rows-1][K];});
                const FVector B=Interpolate(Stations,Cols,T,[&](int K){return Net[Rows-2][K];});
                const FVector Delta=(Car.Skin(Q-.1,V)-A)*((B.X-A.X)*10.);
                P+=(A-L)*Ease(U)+(Delta-(L-B))*(U*U*(U-1.));
            }
            if(!Car.Mid)
            {
                // The pressed return sweeps up from the lower brace to
                // the outside shoulder, flattened into the two duct lands.
                const double Weight=Ease((T-40.)/8.)*Ease((105.-T)/16.);
                const double Fold=41.19+13.51*(1.-FMath::Pow(.36787944,FMath::Max(0.,T-41.44)/9.28))
                    +.174*FMath::Max(0.,T-62.);
                const double Offset=H-Fold;
                P.X+=Weight*(1.18*Bell((Offset+1.12)/2.88)-1.46*Bell((Offset-1.92)/3.61));
            }
            if(T>0.) P.Y*=FMath::Sign(S);
            return P;
        }

        FVector Normal(double S,double H) const
        {
            return FVector::CrossProduct(At(S+.043,H)-At(S-.043,H),
                At(S,H+.041)-At(S,H-.041)).GetSafeNormal();
        }
        template<class Fn>
        void Sheet(int NR,int NC,Fn Parameter,bool Closed=false)
        {
            const int Start=M.P.Num();
            for(int J=0;J<NR;++J) for(int K=0;K<NC;++K)
            {
                const UV A=Parameter(J,K);
                if(FMath::Abs(A.X)>107.9999) Outer[A.X>0.?1:0].Add(A.Y,M.P.Num());
                if(A.Y>Levels[Rows-1]-.0001) Crown.Add(A.X,M.P.Num());
                const UV Q=Hem(A);
                M.Vertex(At(Q.X,Q.Y),Normal(Q.X,Q.Y),Car.Paint);
            }
            for(int J=1;J<NR;++J) for(int K=0;K<NC-(Closed?0:1);++K)
            {
                const int A=Start+J*NC+K,B=Start+J*NC+(K+1)%NC;
                if((M.P[A-NC]-M.P[B]).SizeSquared()<(M.P[A]-M.P[B-NC]).SizeSquared())
                {
                    M.Tri(A-NC,B-NC,B); M.Tri(A-NC,B,A);
                }
                else { M.Tri(A-NC,B-NC,A); M.Tri(A,B-NC,B); }
            }
        }
        struct FBox
        {
            double L,R,B,T;
            int NX,NY;
            UV Edge(int K) const
            {
                if(K<NX) return {FMath::Lerp(L,R,double(K)/NX),B};
                K-=NX;
                if(K<NY) return {R,FMath::Lerp(B,T,double(K)/NY)};
                K-=NY;
                if(K<NX) return {FMath::Lerp(R,L,double(K)/NX),T};
                return {L,FMath::Lerp(T,B,double(K-NX)/NY)};
            }
        };
        void Fill(FBox Box)
        {
            Sheet(Box.NY+1,Box.NX+1,[&](int J,int K){
                return UV(FMath::Lerp(Box.L,Box.R,double(K)/Box.NX),
                          FMath::Lerp(Box.B,Box.T,double(J)/Box.NY));
            });
        }
        static double Cross(UV A,UV B) { return A.X*B.Y-B.X*A.Y; }
        enum class EPort { Lens, Kidney, Duct, Marker, Grille };
        // Cast from an interior point onto the surveyed, rounded contour.
        // Both rings are sampled along the same rays, including all four
        // corners of the tile. Never triangulate across another aperture.
        template<int32 N>
        void Cut(double Side,FBox Box,UV C,const UV (&Points)[N],EPort Type,
                 FVector Axis,double Depth,int Bands)
        {
            constexpr int32 MSteps=N*6;
            const int Count=2*(Box.NX+Box.NY);
            const bool Lens=Type==EPort::Lens, Running=Type==EPort::Marker;
            const bool Bevel=Type==EPort::Duct || Type==EPort::Kidney;
            const FVector Out=Axis.GetSafeNormal();
            UV Curve[MSteps];
            for(int K=0;K<MSteps;++K)
            {
                const int I=K/6;
                const double A=(K%6)/6.,B=1.-A;
                Curve[K]=Points[(I+N-1)%N]*(.5*B*B)+Points[I]*(.5+A*B)+Points[(I+1)%N]*(.5*A*A);
            }
            TArray<UV> Ring;
            for(int K=0;K<Count;++K)
            {
                // Wide valances need distributed rays: a single point
                // grazes the step under the registration shelf and can
                // skip over an entire roll at the outer cheek.
                const UV Origin=Type==EPort::Grille?UV(.68*Box.Edge(K).X,C.Y):C;
                const UV Delta=Box.Edge(K)-Origin;
                double R=1.;
                for(int J=0;J<MSteps;++J)
                {
                    const UV Start=Curve[J]-Origin,Step=Curve[(J+1)%MSteps]-Curve[J];
                    const double Denom=Cross(Delta,Step);
                    if(FMath::Abs(Denom)<1.e-10) continue;
                    const double U=Cross(Start,Delta)/Denom,T=Cross(Start,Step)/Denom;
                    if(U>=-1.e-8 && U<=1.+1.e-8 && T>=0. && T<R) R=T;
                }
                Ring.Add(Origin+Delta*R);
            }
            Sheet(Bands+1,Count,[&](int J,int K){
                const UV Q=FMath::Lerp(Box.Edge(K),Ring[K],double(J)/Bands);
                return UV(Side*Q.X,Q.Y);
            },true);
            const auto Sample=[&](int K,double Radius,double Inset) {
                UV Q=FMath::Lerp(C,Ring[Side>0.?K:(Count-K)%Count],Radius);
                // G87 upper grille: 50.7..68.1 cm inside a 46.1..70.0 cm
                // painted shoulder. The cheek at its foot is much wider.
                if(Type==EPort::Kidney) Q.Y+=Ease((1.-Radius)/.114)*(1.19-.179*(Q.Y-59.));
                return At(Side*Q.X,Q.Y)-Out*Inset;
            };
            const auto Border=[&](FMesh& Part,double R0,double D0,double R1,double D1,FColor Colour) {
                Part.Patch(2,Count,[&](int J,int K) {
                    return Sample(K,J?R1:R0,J?D1:D0);
                },Colour,true);
            };
            const auto Floor=[&](FMesh& Part,double R0,double D0,double Bow,FColor Colour,int Layers) {
                const int Base=Part.P.Num();
                Part.Patch(Layers,Count,[&](int J,int K) {
                    const double R=1.-double(J)/Layers;
                    return Sample(K,R0*R,D0-Bow*(1.-R*R));
                },Colour,true);
                const int Centre=Part.P.Num(),Last=Base+(Layers-1)*Count;
                Part.Vertex(Sample(0,0.,D0-Bow),Out,Colour);
                for(int K=0;K<Count;++K) Part.Tri(Centre,Last+K,Last+(K+1)%Count);
            };
            const bool PaintedLens=Lens && !Car.Mid;
            const double Bead=Bevel?.965:Running?.943:PaintedLens?.976:.987;
            const double Seat=Bevel?.886:Running?.83:Lens?.953:.973;
            const double Rear=Bevel?.773:Running?.72:Lens?.894:.91;
            const double Step=Bevel?.42:PaintedLens?.19:.11;
            const double Groove=Bevel?2.21:Running?.81:Lens?.684:.92;
            Border(M,1.,0.,Bead,Step,Bevel || PaintedLens?Car.Paint:Black);
            Border(M,Bead,Step,Seat,Groove,Bevel?Car.Paint:FColor(28,32,38,103));
            Border(M,Seat,Groove,Rear,Depth,Lens?FColor(23,27,34,87):Carbon);
            Floor(M,Rear,Depth,0.,Inlet,5);
            if(Lens || Running)
            {
                Border(Optics.Reflectors,Seat,Groove,Seat-.017,Groove+.066,
                    FColor(114,124,133,119));
                Floor(Optics.Polycarbonate,Bead,Step,Running?.12:Car.Mid?.74:.63,Ice,Car.Mid?8:10);
            }
            else if(Type==EPort::Kidney)
            {
                Border(M,Seat,Groove,Seat-.024,Groove-.22,FColor(51,56,62,92));
                Border(M,Seat-.024,Groove-.22,Seat-.043,Groove+.16,Black);
            }
        }

        // A ribbon in surface coordinates. Sample the corner turn and the
        // bonnet roll, rather than a straight chord between the end points.
        template<int32 N>
        void Ribbon(FMesh& Part,double S,const UV (&Path)[N],double Width,
                    FVector Out,double Depth,FColor Colour)
        {
            Part.Patch(3,(N-1)*6+1,[&](int J,int K){
                const int I=FMath::Min(N-2,K/6);
                const UV A=Path[I],B=Path[I+1],Delta=B-A;
                const double L=FMath::Sqrt(Sq(Delta.X)+Sq(Delta.Y));
                const UV P=FMath::Lerp(A,B,(K-6*I)/6.)+UV(-Delta.Y,Delta.X)*((J-1)*.5*Width/L);
                return At(S*P.X,P.Y)-Out*(Depth+.057*Sq(J-1.));
            },Colour);
        }
        void Sensor(double S,double T,double H,double Radius)
        {
            const FVector N=Normal(S*T,H),P=At(S*T,H);
            M.Rod(P-.46*N,P+.061*N,Radius,Hide,24);
            M.Rod(P-.23*N,P+.081*N,Radius*.85,Car.Paint,24);
        }
        // The radiator is recessed, so the gap to the shell reads as
        // thickness in the side view. The visible vanes have a bevel.
        void Matrix(double S,double A,double B,double Low,double High,double Recess,bool Vertical)
        {
            const int Count=Vertical?25:18;
            for(int I=0;I<Count;++I)
            {
                M.Patch(3,17,[&](int J,int K) {
                    const double Q=(I+.5+(J-1)*.192)/Count,T=K/16.;
                    const double W=FMath::Lerp(A,B,Vertical?Q:T);
                    const double H=FMath::Lerp(Low,High,Vertical?T:Q);
                    return At(S*W,H)-X*(Recess+(J==1?0.:.31));
                },FColor(54,57,60,178));
            }
        }

        void Cayman()
        {
            // One open cooling mouth. Its upper centre drops behind the
            // plate area, the outer slots rise under the running lights.
            // The black Z-section linking both side returns is a separate
            // three-dimensional part INSIDE that opening, not painted slots.
            const UV OpeningPath[]={
                {-90.6,23.4},{-90.6,28.1},{-86.,36.4},{-82.4,38.9},{-72.,38.8},
                {-44.,38.1},{-34.,37.69},{-28.,35.53},{-23.,35.2},{0.,35.1},
                {23.,35.2},{28.,35.53},{34.,37.69},{44.,38.1},{72.,38.8},{82.4,38.9},
                {86.,36.4},{90.6,28.1},{90.6,23.4},{87.6,22.2},{76.,21.1},
                {46.,19.8},{0.,19.6},{-46.,19.8},{-76.,21.1},{-87.6,22.2}
            };
            Cut(1.,{-108.,108.,12.,39.35,216,26},{0.,27.},OpeningPath,EPort::Grille,X,18.,10);
            Fill({-43.,43.,39.35,49.,86,10});
            Fill({-45.,45.,49.,84.,90,36});
            Matrix(1.,-18.,18.,21.,33.,8.4,false);
            for(double S:{-1.,1.})
            {
                const FVector Out=FVector(.53,.25*S,.81).GetSafeNormal();
                // Distinct knee, falling tip and flat lower return. The
                // outboard shoulder wraps onto the wing above the hub.
                const UV Lamp[]={
                    {50.36,59.4},{50.71,62.},{52.26,64.96},{55.16,69.09},
                    {58.97,72.85},{63.09,75.66},{66.89,77.51},{70.65,78.76},
                    {75.,79.26},{79.9,78.68},{85.,77.75},{90.7,74.84},
                    {92.23,71.6},{91.,68.4},{87.2,64.27},{82.39,61.01},
                    {78.96,59.54},{73.4,58.34},{67.,57.81},{60.,57.37},
                    {53.6,57.38},{51.,57.94}
                };
                Cut(S,{45.,108.,49.,84.,63,36},{69.7,67.},Lamp,EPort::Lens,Out,8.3,11);
                const UV DRL[]={
                    {49.03,40.11},{50.7,42.57},{52.2,43.13},{56.,43.44},
                    {70.,44.02},{74.5,44.02},{77.9,42.99},{80.67,40.7},
                    {74.9,40.73},{65.5,40.4},{55.,40.18},{49.43,40.11}
                };
                Fill({S*95.,S*108.,39.35,49.,13,10});
                Cut(S,{43.,95.,39.35,49.,52,10},{64.,41.9},DRL,EPort::Marker,X,3.7,6);
                M.Patch(4,35,[&](int J,int K){
                    const double U=K/34.,T=51.7+25.44*U;
                    return At(S*T,40.76+.66*U+.421*J)-X*(1.07+.26*Sq(J-1.5));
                },FColor(109,119,127,101));
                // Four flush light guides, an inset collimator, a sculpted
                // cut-off blade, and a separate lower optical well.
                const FVector Centre=At(70.65*S,69.99)-3.18*Out;
                Optics.Projector(M,Centre,FVector(.89,.18*S,.43),3.98);
                const UV Brow[]={{57.3,67.65},{60.,70.95},{62.,72.68},{65.18,74.54},{67.78,75.41},
                    {70.91,76.39},{75.7,76.81},{78.2,76.6},{81.83,75.61}};
                Ribbon(Optics.Reflectors,S,Brow,1.48,Out,2.06,FColor(66,82,101,87));
                Ribbon(Optics.Reflectors,S,Brow,.36,Out,1.89,Steel);
                const UV Cutoff[]={{64.,64.12},{65.,64.83},{72.6,64.95},{74.2,64.23}};
                Ribbon(Optics.Reflectors,S,Cutoff,.69,Out,1.62,Bright);
                const UV Return[]={{62.1,62.56},{64.9,63.11},{71.6,63.22},{74.7,62.87}};
                Ribbon(M,S,Return,2.35,Out,2.18,Black);
                Ribbon(Optics.Reflectors,S,Return,.28,Out,2.07,Steel);
                // Four short projector surrounds on the AU GTS. Their
                // horizontal trapezoids follow the lens instead of facing
                // forward as four round studs. Surface samples use the
                // same chart as the polycarbonate.
                for(const UV G : {UV(62.4,71.7),UV(83.12,72.45),UV(59.5,64.8),UV(80.1,65.7)})
                {
                    const auto GuidePoint=[&](UV T,double Depth) {
                        const double W=G.X+(G.X>74.?3.41:2.45)*T.X-.51*T.Y;
                        const double H=G.Y+.702*T.Y+.114*T.X;
                        return At(S*W,H)-Depth*Out;
                    };
                    constexpr int N=24;
                    const auto GuideWall=[&](FMesh& Part,double Start,double End,
                                              double R0,double R1,FColor Colour) {
                        Part.Patch(2,N,[&](int J,int K) {
                            const double A=K*(2.*UE_DOUBLE_PI/N);
                            const UV D=ApertureRay(FMath::Cos(A),FMath::Sin(A),.40);
                            return GuidePoint(D*(J?R1:R0),J?End:Start);
                        },Colour,true);
                    };
                    GuideWall(M,3.48,1.56,1.20,1.05,Black);
                    GuideWall(Optics.Reflectors,1.56,1.4,1.05,.88,Steel);
                    GuideWall(Optics.Reflectors,1.4,1.88,.88,.78,FColor(63,72,83,114));
                    GuideWall(Optics.Reflectors,1.88,1.62,.78,.01,FColor(87,108,131,77));
                    Optics.Reflectors.Patch(3,6,[&](int J,int K) {
                        return GuidePoint({(K/2.5-1.)*.58,(J-1.)*.24},1.49+.12*Sq(J-1.));
                    },FColor(177,196,212,106));
                }
                M.Oval(At(S*65.2,56.9),{.92,.94,.72},Black,12);
                Sensor(S,71.37,46.4,1.01);
                Sensor(S,29.4,46.5,.74);
                // Measured inner wall behind the upper lip: Y32/Z37
                // reaches X206, a full 13cm back from the cover.

                M.Patch(6,29,[&](int J,int K) {
                    const double U=K/28.,T=J/5.;
                    const FVector A=At(S*(29.2+10.56*U),34.96-8.17*U)-X*(.34+1.41*U);
                    const FVector B(206.37-.4*U,S*(32.14+11.55*U),37.-9.65*U);
                    return FMath::Lerp(A,B,T)-Z*(.28*U*(1.-U));
                },FColor(40,45,53,113));
                Matrix(S,50.,77.,22.2,37.4,9.4,false);
                for(double T:{55.,72.})
                    M.Rod(At(S*T,21.1)-8.9*X,At(S*T,37.5)-8.9*X,.28,Black,5);

                // Chamfered outer intake nose; the web shares the same
                // wall as the dark cooling mesh and has its own trailing edge.
                M.Patch(6,19,[&](int J,int K){
                    const double U=K/18.,T=77.2+.84*J+5.8*U;
                    return At(S*T,38.58-U*11.1)-X*(.68+.42*Sq(J-2.5));
                },FColor(38,41,45,186));
                static constexpr double W[]={0.,19.,26.45,29.2,31.2,39.9,42.3,44.,56.,72.,85.,89.2};
                static constexpr double Height[]={34.24,34.24,34.22,34.01,32.91,25.94,25.69,25.74,25.87,26.42,27.25,27.69};
                M.Patch(7,79,[&](int J,int K){
                    const double T=89.19*K/78.;
                    const double H=Interpolate(W,UE_ARRAY_COUNT(W),T,[&](int I){return Height[I];});
                    const double Delta[]={11.6,1.61,.37,.11,.34,1.38,11.6};
                    const double V[]={1.86,1.49,1.27,.77,.19,-.29,-.64};
                    const double Offset=1.47*Bell((T-40.)/9.8);
                    return At(S*T,H+V[J])-X*(Delta[J]+Offset);
                },FColor(53,57,64,133));
                M.Patch(5,69,[&](int J,int K) {
                    const double T=86.2*K/68.;
                    const double Depth[]={3.1,.57,.19,.73,4.3},Lift[]={-2.9,-2.72,-2.03,-.87,-.73};
                    return At(S*T,16.5)-X*Depth[J]+Z*Lift[J];
                },FColor(48,52,57,138));

                // The bonnet shut line lands between the two headlamps,
                // not on the old upper edge of the bumper.
                const UV Bonnet[]={{0.,57.98},{25.,58.03},{34.24,58.25},{38.9,59.17},
                    {41.9,61.},{44.1,63.48},{47.5,68.1},{50.2,72.2},{54.,76.4},{59.1,80.6},{62.,84.}};
                Ribbon(M,S,Bonnet,.25,-Z,.087,Hide);
            }
        }

        // The G87 uses a single boxed module per side. The shaded
        // projector is flanked by a stepped reflector and a light guide;
        // there are no round DRL rings on this generation.
        void BoxedOptic(double S)
        {
            const FVector Base=At(73.14*S,69.23);
            const auto Point=[&](double U,double V,double Recess) {
                const double W=73.14+4.48*U+.18*V;
                const FVector P=At(S*W,69.23+3.81*V+.19*U);
                return P-X*(Recess+FMath::Clamp(.36*(P.X-Base.X),-1.33,2.93));
            };
            const auto Ring=[&](FMesh& Part,double A,double B,double Start,double End,FColor Colour) {
                Part.Patch(3,40,[&](int J,int K) {
                    const double Angle=K*UE_DOUBLE_PI/20.;
                    const UV P=ApertureRay(FMath::Cos(Angle),FMath::Sin(Angle),.45)*FMath::Lerp(A,B,J*.5);
                    return Point(P.X,P.Y,FMath::Lerp(Start,End,J*.5)-.05*(J==1));
                },Colour,true);
            };
            Ring(M,1.14,1.03,7.5,3.43,Black);
            Ring(Optics.Reflectors,1.03,.93,3.43,3.13,FColor(65,73,87,113));
            Ring(M,.93,.75,3.13,4.13,FColor(32,36,46,74));
            Ring(M,.75,.65,4.13,3.72,FColor(58,64,73,113));
            Ring(M,.65,.002,3.72,3.27,FColor(43,57,75,41));
            for(int R:{-1,1}) for(int T:{-1,1})
            {
                Optics.Reflectors.Patch(6,7,[&](int J,int K) {
                    const double A=K/3.-1.,B=J/2.5-1.;
                    const double U=.273*T+.237*A,V=.268*R+.223*B;
                    return Point(U,V,3.05+.16*(A*A+B*B)+.13*A*R);
                },R==T?FColor(115,146,173,67):FColor(76,91,104,88));
                Optics.Reflectors.Patch(2,6,[&](int J,int K) {
                    return Point(.27*T+.218*(K/2.5-1.),.266*R+.067*J-.036,2.99);
                },R<0?Steel:FColor(196,210,215,106));
            }
        }

        void M2()
        {
            // The June '24 three-view gives 51 to 85cm at the side ducts,
            // 2 to 45.6cm at the kidney surrounds and 50 to 87.5cm for the
            // lamp. Its outer end runs back over the wing in plan view.
            const UV Centre[]={
                {-48.15,18.71},{-48.08,35.2},{-47.71,38.99},{-45.23,40.81},{-41.41,41.23},
                {0.,41.29},{41.41,41.23},{45.23,40.81},{47.71,38.99},{48.08,35.2},
                {48.15,18.71},{46.79,18.39},{0.,18.34},{-46.79,18.39}
            };
            Cut(1.,{-50.,50.,12.,45.,100,33},{0.,30.},Centre,EPort::Grille,X,14.1,7);
            Matrix(1.,-28.6,28.6,21.3,39.9,9.97,false);
            for(double S:{-1.,1.})
            {
                Fill({48.*S,50.*S,45.,48.,2,3});
                const UV Kidney[]={
                    {1.87,66.72},{2.11,68.46},{3.91,69.9},{6.22,69.98},{36.3,69.98},
                    {41.9,69.56},{44.7,68.55},{45.64,66.41},{45.59,57.45},
                    {44.34,54.27},{37.88,48.99},{32.,46.43},{27.7,46.16},{5.1,46.14},
                    {2.78,46.64},{1.98,48.53},{1.86,50.11}
                };
                Cut(S,{0.,48.,45.,92.,48,47},{21.,59.},Kidney,EPort::Kidney,X,11.9,9);
                // Deep black bars with a thin turned leading edge. The
                // shortened bottom blade follows the clipped outside knee.
                for(int I=0;I<3;++I)
                    M.Patch(6,32,[&](int J,int K){
                        const double H=53.6+5.12*I;
                        const double Delta[]={7.51,3.18,2.5,2.46,3.17,7.51};
                        const double V[]={-.97,-.91,-.41,.46,.93,.99};
                        return At(S*FMath::Lerp(4.37,I==0?38.1:42.67,K/31.),H+V[J])-X*Delta[J];
                    },FColor(47,51,55,97));
                const UV Duct[]={
                    {51.4,21.71},{51.47,38.31},{52.81,42.63},{55.96,44.15},
                    {80.77,46.11},{85.91,45.91},{86.81,44.96},{87.84,37.8},
                    {87.85,23.8},{86.72,20.44},{83.8,20.13},{53.51,20.21},{51.73,20.49}
                };
                Cut(S,{50.,108.,12.,48.,58,36},{69.2,32.2},Duct,EPort::Duct,X+.32*S*Y,14.7,11);
                Matrix(S,55.6,78.1,23.6,41.2,11.3,true);
                M.Patch(4,29,[&](int J,int K){
                    const double T=K/28.;
                    const double Delta[]={10.62,4.98,5.11,10.44};
                    return At(S*(54.8+29.8*T),30.43+1.68*T+.64*J)-X*Delta[J];
                },Black);
                const FVector Probe=At(79.8*S,41.6)-X*3.6;
                M.Loft({{Probe.X-5.8,2.38,Probe.Z-2.53,Probe.Z+1.83,Probe.Y},
                        {Probe.X,2.45,Probe.Z-2.16,Probe.Z+1.79,Probe.Y}},Black,.42,12);
                M.Rod(Probe-X*.4,Probe+.23*X,1.43,Hide,18);
                M.Rod(Probe,Probe+X*.34,1.02,FColor(31,39,50,57),16);
                // The two vertical strakes and twin doglegs are not a
                // generic square mesh. They brace the split lower throat.
                M.Patch(5,25,[&](int J,int K) {
                    const double R=K/24.;
                    const double Delta[]={10.3,2.52,1.82,2.54,10.4};
                    const double T=6.44+5.15*Ease((R-.022)/.661);
                    return At(S*(T+.398*(J-2.)),20.31+20.53*R)-X*Delta[J];
                },FColor(44,48,53,94));
                for(double T:{29.1,43.2})
                    M.Patch(4,24,[&](int J,int K) {
                        const double Delta[]={11.6,2.24,2.47,11.7};
                        return At(S*(T+.55*(J-1.5)),20.16+19.49*K/23.)-X*Delta[J];
                    },Black);
                M.Patch(3,23,[&](int J,int K) {
                    const double R=K/22.;
                    return At(S*(28.83+15.5*R),36.1+.58*J+2.53*R)-X*(1.97+.32*Sq(J-1.));
                },FColor(64,71,79,95));
                const FVector Bolt=At(S*33.14,37.59)-X*1.78;
                M.Rod(Bolt-.87*X,Bolt+.12*X,.92,Hide,16);

                const UV Lamp[]={
                    {50.34,62.79},{50.37,68.97},{51.45,70.91},{56.53,72.67},
                    {63.43,74.49},{76.92,78.58},{81.44,78.63},{87.57,77.32},
                    {93.72,75.46},{96.1,72.42},{94.9,67.64},{91.03,63.45},
                    {85.31,62.08},{78.5,61.72},{55.23,60.48},{51.41,60.56},{50.29,61.22}
                };
                const FVector Out=FVector(1.,.52*S,.12).GetSafeNormal();
                Cut(S,{48.,108.,48.,92.,60,44},{70.4,69.25},Lamp,EPort::Lens,Out,9.3,10);
                BoxedOptic(S);
                for(int I=0;I<4;++I)
                    M.Patch(3,21,[&](int J,int K){
                        const double T=K/20.;
                        return At(S*(52.8+(11.72-1.03*I)*T),62.51+1.51*I+.241*J+.48*T)-Out*2.2;
                    },FColor(54,61,69,107));
                // The molded running light takes a shallow dog-leg before
                // wrapping upward, with a narrow top fold and dark root.
                const UV Guide[]={{52.35,68.44},{58.84,68.93},{60.06,68.59},
                    {65.11,64.36},{66.73,63.88},{77.32,64.42},{80.22,64.86},
                    {81.87,65.72},{83.23,67.53},{84.84,73.83},{87.26,74.31}};
                Ribbon(M,S,Guide,2.18,Out,1.77,Black);
                Ribbon(M,S,Guide,1.72,Out,1.02,FColor(236,242,250,19));
                const UV Eyebrow[]={{52.4,69.5},{60.73,72.05},{74.16,75.7},{80.4,76.58}};
                Ribbon(Optics.Reflectors,S,Eyebrow,.52,Out,1.67,Steel);
                const UV Hood[]={{0.,77.16},{24.,76.96},{47.64,75.81},{63.,74.53}};
                Ribbon(M,S,Hood,.27,-X,.081,Hide);
                const UV Shut[]={{77.52,78.51},{79.67,80.03},{82.69,82.44},{84.72,87.16},{85.37,92.}};
                Ribbon(M,S,Shut,.24,-Z,.066,Hide);
            }
            // Model badge on the upper blade of the driver-side kidney.
            {
                const double Face=At(-32.4,64.).X-1.55;
                const auto Stroke=[&](double A,double B,double C,double E,double W,FColor Tint) {
                    M.Line(FVector(Face,-32.4-A,63.9+B),FVector(Face,-32.4-C,63.9+E),X,W,Tint);
                };
                const FColor Stripe[]={{58,140,201,116},{29,52,110,116},{196,33,41,116}};
                for(int K=0;K<3;++K) Stroke(-4.+.8*K,-1.,-3.4+.8*K,1.,.58,Stripe[K]);
                const FVector2D Word[]={{-1.5,-1.},{-1.1,1.},{-.2,-.5},{1.,1.},{1.2,-1.}};
                for(int K=0;K<4;++K) Stroke(Word[K].X,Word[K].Y,Word[K+1].X,Word[K+1].Y,.44,Bright);
                const FVector2D Two[]={{2.1,.85},{3.7,.85},{3.6,.1},{2.1,-.1},{2.,-.85},{3.7,-.85}};
                for(int K=0;K<5;++K) Stroke(Two[K].X,Two[K].Y,Two[K+1].X,Two[K+1].Y,.4,Bright);
            }
            // The small towing-eye cap on the passenger-side cheek
            // follows the compound curvature just below the kidney.
            // Only the groove is visible; the centre is the actual wing.
            M.Patch(3,48,[&](int J,int K){
                const double A=-K*UE_DOUBLE_PI/24.,R=3.04+.096*(J-1.);
                return At(41.75+R*FMath::Cos(A),45.57+R*FMath::Sin(A))+X*(.115+.013*J);
            },Hide,true);
            M.Patch(5,79,[&](int J,int K) {
                const double T=K/39.-1.;
                const double Delta[]={4.6,1.85,.24,.03,2.4},H[]={13.29,13.57,14.83,16.62,16.73};
                return At(T*75.82,H[J]+.96*Sq(Sq(T)))-X*Delta[J];
            },FColor(31,35,40,112));
            // Keep the registered number at the existing shared socket.
            const FVector P=Car.Skin(Car.D.Nose,0.,.426)+X*1.96;
            M.Loft({{P.X-2.54,26.81,P.Z-5.83,P.Z+5.83},{P.X,26.19,P.Z-5.58,P.Z+5.58}},Black,.17,40);
            M.Loft({{P.X-.42,25.89,P.Z-5.3,P.Z+5.3},{P.X+.22,25.76,P.Z-5.22,P.Z+5.22}},Steel,.14,40);
            for(double S:{-1.,1.}) M.Rod(P+X*.22+S*23.25*Y,P+X*.48+S*23.25*Y,.42,Black,10);
        }

        // The repeater crosses the wing/bonnet stitching. Seat its
        // mounting grid on the actual triangulated skin on both sides
        // of that joint. A tangent extrapolation leaves the tip floating.
        void Repeater()
        {
            TArray<int32> Patch;
            for(int32 I=0;I<M.I.Num();I+=3)
            {
                const FVector& A=M.P[M.I[I]];
                if(A.X>142. && A.X<176. && A.Z>50. && A.Z<68. && A.Y>76.) Patch.Add(I);
            }
            const auto Seat=[&](double U,double V) {
                const double Q=FMath::Lerp(151.87+3.91*V,167.12,U);
                const double H=60.82-.34*U-V*(4.22*(1.-U*U)+.09);
                double Height=0.;
                for(int32 I:Patch)
                {
                    const FVector A=M.P[M.I[I]],B=M.P[M.I[I+1]]-A,C=M.P[M.I[I+2]]-A;
                    const double D=B.X*C.Z-B.Z*C.X;
                    if(FMath::Abs(D)<1.e-9) continue;
                    const double L=((Q-A.X)*C.Z-(H-A.Z)*C.X)/D;
                    const double R=(B.X*(H-A.Z)-B.Z*(Q-A.X))/D;
                    if(L>=0. && R>=0. && L+R<=1.) Height=FMath::Max(Height,A.Y+L*B.Y+R*C.Y);
                }
                return FVector(Q,Height,H);
            };
            const auto Cover=[&](FMesh& Part,int RowsN,double U0,double U1,double V0,double V1,
                                  double Depth,double CrownHeight,FColor Colour) {
                constexpr int Columns=23;
                FVector Grid[7][Columns];
                for(int J=0;J<RowsN;++J) for(int K=0;K<Columns;++K)
                {
                    const double T=double(J)/(RowsN-1);
                    Grid[J][K]=Seat(U0+U1*(K/22.),V0+V1*T);
                    if(Grid[J][K].Y<76.) return;
                    Grid[J][K].Y+=Depth+CrownHeight*4.*T*(1.-T);
                }
                for(double S:{-1.,1.})
                {
                    Part.Patch(RowsN,Columns,[&](int J,int K){
                        FVector P=Grid[J][S<0.?Columns-1-K:K];
                        P.Y*=S;
                        return P;
                    },Colour);
                }
            };
            Cover(M,7,0.,1.,0.,1.,.062,0.,Black);
            Cover(M,7,.012,.93,.073,.836,.134,.077,FColor(111,124,134,80));
            Cover(Optics.Reflectors,2,.027,.839,.53,.13,.23,0.,Steel);
        }

        void Form()
        {
            if(Car.Mid) Cayman(); else M2();
            Marry();
            if(Car.Mid) Repeater();
            const double End=Car.D.Axle+Car.D.FrontR+3.9;
            // Continue the bottom hem into the floor. The former apron
            // followed the old bumper, leaving painted holes at the sides.
            M.Patch(9,145,[&](int J,int K){
                const double S=(K-72.)*1.5;
                const FVector A=At(Hem({S,12.}).X,12.),B(End,A.Y,12.);
                return FMath::Lerp(A,B,J/8.)-.17*Z*Sq(J/8.);
            },Carbon);
            M.Patch(17,49,[&](int J,int K){
                const double T=J/16.,U=1.-K/24.;
                const FVector P=Car.Skin(FMath::Lerp(-Car.D.Tail,-(Car.D.Axle+4.5+Car.D.RearR),T),U,0.);
                return P-Z*(.17*Sq(T)*(1.-Sq(U)));
            },Carbon);
        }


    };
    static constexpr double Opening=.895;
    static constexpr double RecessWall=79.4;
    void Shell()
    {
        const auto Deck=[&](double From,double To,double L,double R,int Rows,int Cols) {
            PressPanel(*this,EPressFace::Deck,Rows,Cols,[&](int J,int K) {
                return FVector(FMath::Lerp(To,From,double(J)/(Rows-1)),FMath::Lerp(L,R,double(K)/(Cols-1)),1.);
            },Paint);
        };
        Deck(-D.Tail,-D.Hatch,-1.,1.,20,49);
        FForebody NoseSkin(*this);
        const double Seam=FForebody::Join(*this);
        NoseSkin.BonnetStart=M.P.Num();
        Deck(D.Cowl,Seam,-1.,1.,24,FForebody::DeckSegments+1);
        for(double S:{-1.,1.})
        {
            const int Shelf=Mid?9:19;
            PressPanel(*this,EPressFace::Deck,61,Shelf,[&](int J,int K) {
                const double Q=FMath::Lerp(D.Cowl,-D.Hatch,J/60.),T=double(K)/(Shelf-1);
                return FVector(Q,S*FMath::Lerp(S>0.?Open(Q):1.,S>0.?1.:Open(Q),T),1.);
            },Paint);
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
                PressArch(*this,Count,[&](int K){
                    const FVector Q=SideAt(K,0.);
                    if(Q.X>0.) NoseSkin.Wing[S>0.?1:0][S>0.?K:Count-1-K]=M.P.Num();
                    return Q;
                });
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
                },Mid?Inlet:FColor(5,5,6,245));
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
            }
            else Run(-D.Axle+RearArc,D.Axle-FrontArc);
            for(double End:{-1.,1.})
                M.Patch(2,45,[&](int J,int K){
                    const double T=K/44.;
                    const double W=1.-T;
                    // G87 door cuts measured against the hubs: 132 cm wide.
                    const double Q=Mid ? (End>0.?D.Cowl-7.-7.*Sq(T):-55.+13.*Sq(W)) :
                        End>0.?65.5+3.*T+7.*T*W:-65.5+9.5*W*W*W+3.5*T*T*T;
                    return Skin(Q+J*.36,S,.105+.895*T)+.25*S*Y;
                },Black);
            if(Mid)
            {
                // The lower door cut joins the two upright seams without
                // passing through the separate rear-quarter air intake.
                M.Patch(2,61,[&](int J,int K){
                    const double U=K/60.;
                    const double Q0=FMath::Lerp(-42.,D.Cowl-7.,U);
                    return Skin(Q0,S,.105+.007*J-.022*Bell((U-.5)/.47))+.25*S*Y;
                },Black);
            }
            M.Patch(3,45,[&](int J,int K){
                const double U=K/44., Q0=FMath::Lerp(-D.Axle+RearArc,D.Axle-FrontArc,U);
                return Skin(Q0,S,.124+.027*J+.07*Sq(2.*U-1.))+.38*S*Y;
            },Paint);
            for(int J=0;J<41;++J) {
                const auto At=[&](double T) {
                    const double Q=FMath::Lerp(-D.Hatch,-D.Tail+(Mid?4.7:2.8),T);
                    return Skin(Q,S*(Mid?.706-.106*Ease(T):.715-.035*T))+Z*.148;
                };
                M.Line(At(J/41.),At((J+1.)/41.),Z,.341,Black);
            }
            const FVector Handle=Skin(Mid?-31.:-42.,S,Mid?.831:.84);
            M.Oval(Handle,{Mid?8.4:12.1,1.84,2.43},Black,16);
            M.Oval(Handle+Y*S*1.48,{Mid?7.72:11.4,1.45,1.68},Paint,18);
            SillLip(*this,Mid?4:3,S);
            MirrorAssembly(M,Mid?4:3,Skin(Mid?Windows[4].Foot-1.:39.,S,.969),S,Paint);
            M.Patch(2,39,[&](int J,int K){
                const double T=K/38.;
                return Skin(FMath::Lerp(D.Cowl,Seam,T),S*FMath::Lerp(Mid?.658:.806,
                    Mid?.724:.907,T)+S*J*.0032)+.11*Z;
            },Hide);
        }
        NoseSkin.Form();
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
            // G87: the roof falls ~10 cm from its crest to the backlight
            // break (side photo scaled on the two hubs).
            const double H=T<Peak ? (Mid?6.64:9.8)*Sq(1.-T/Peak)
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
                const double Seat=S>0.?D.Cowl:-D.Hatch;
                const FVector A=Skin(Seat,U*Open(Seat));
                return FMath::Lerp(A,Roof(S>0.?1.:0.,U),T)+Z*Fit.Rise(T,S>0.?1.:0.);
            };
            const auto Pane=[&](double T,double U){
                const double Seat=FMath::Lerp(-D.Hatch,D.Cowl,U);
                const FVector Base=Skin(Seat,S*Open(Seat));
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

    void RearFascia()
    {
        const double Q=-D.Tail;
        const FVector Out=-X;
        const auto At=[&](double U,double V,double Depth=0.){return Skin(Q,U,V)-Out*Depth;};
        // Rear lamp drawn from the 2024 press rear view, in |Y| and Z (cm).
        // Solve the station on the pressed skin instead of guessing fractions.
        const auto Station=[&](double Yc,double Zc) {
            double U=Yc/84.,V=(Zc-14.)/86.;
            for(int I=0;I<14;++I) {
                const FVector P=Skin(Q,U,V);
                U=FMath::Clamp(U+.9*(Yc-P.Y)/84.,-.985,.985);
                V=FMath::Clamp(V+.9*(Zc-P.Z)/84.,.02,.985);
            }
            return FVector(Q,U,V);
        };
        // Lateral fraction at which the skin reaches a given |Y| in this row.
        const auto Across=[&](double Yc,double V) {
            double U=Yc/84.;
            for(int I=0;I<7;++I) U=FMath::Clamp(U+(Yc-Skin(Q,U,V).Y)/84.,0.,.945);
            return U;
        };
        // Columns of the lower bumper run parallel to the recess wall and
        // crowd together there; a skewed grid shows as saw teeth.
        const auto Column=[&](double T,double V) {
            if(T<.25) return 2.4*T;
            const double W=Across(RecessWall,V);
            return T<.55?FMath::Lerp(.6,W-.035,(T-.25)/.3):
                T<.8?FMath::Lerp(W-.035,W+.035,(T-.55)/.25):FMath::Lerp(W+.035,1.,(T-.8)/.2);
        };
        const FVector2D LampCentre=Mid?FVector2D(59.,68.6):FVector2D(66.,79.6);
        TArray<FVector2D> LampRim;
        if(Mid)
        {
            // Inner edge keys into the black crossbar; the lens rises and
            // thickens at the shoulder before wrapping around the quarter.
            LampRim={{34.5,66.1},{36.4,70.7},{46.3,73.0},{56.3,75.2},
                {66.2,78.3},{74.9,79.2},{80.3,76.1},{82.0,71.0},
                {81.2,63.0},{77.0,60.9},{67.0,60.7},{51.7,62.9},{40.,64.2}};
        }
        else
        {
            LampRim={{48.2,82.2},{50.,84.6},{58.6,86.8},{68.5,88.3},{72.5,87.9},{78.6,85.2},{80.6,82.9},
                {81.6,76.8},{81.4,72.6},{79.8,71.6},{64.4,71.7},{54.8,72.9},{50.,76.6}};
        }
        for(int Pass=0;Pass<2;++Pass) {
            TArray<FVector2D> Next;
            for(int I=0;I<LampRim.Num();++I) {
                const FVector2D A=LampRim[I],B=LampRim[(I+1)%LampRim.Num()];
                Next.Add(A*.75+B*.25); Next.Add(A*.25+B*.75);
            }
            LampRim=Next;
        }
        const auto LampEdge=[&](FVector2D Dir) {
            double Best=1.;
            for(int I=0;I<LampRim.Num();++I) {
                const FVector2D A=LampRim[I]-LampCentre,E=LampRim[(I+1)%LampRim.Num()]-LampRim[I];
                const double Den=Dir.X*E.Y-Dir.Y*E.X;
                if(FMath::Abs(Den)<1.e-9) continue;
                const double R=(A.X*E.Y-A.Y*E.X)/Den,T=(A.X*Dir.Y-A.Y*Dir.X)/Den;
                if(R>0. && T>=-1.e-9 && T<=1.+1.e-9) { Best=R; break; }
            }
            return Dir*Best;
        };
        // Lower limit of the paint: level over the pipes, then falling to
        // the bottom of the bumper corner.
        const auto PaintLine=[](double U) { return U<.58?.27:.25*Sat((.97-U)/.39); };
        enum class ETile { Paintwork, Lamp, Pipes, Strip };
        const auto Tile=[&](double A,double B,double Low,double High,ETile Type){
            const double S=A+B>0.?1.:-1.;
            const auto P=[&](double U,double V){return FVector(Q,FMath::Lerp(A,B,.5+.5*U),FMath::Lerp(Low,High,.5+.5*V));};
            const bool Lamp=Type==ETile::Lamp,Pipes=Type==ETile::Pipes,Centre=A*B<0.;
            const FColor Surround=Pipes||Type==ETile::Strip?Carbon:Paint;
            if(Type==ETile::Paintwork||Type==ETile::Strip)
            {
                const bool Rebate=Centre && Low>.22 && Low<.63;
                // Fine, matching columns carry the walls of the G87 corner recess.
                const bool Corner=!Mid && !Centre && High<.3;
                const int Cols=!Mid&&Rebate?201:Corner?77:Rebate?(B-A>1.1?113:65):B-A>1.1?61:25;
                const int Rows=!Mid&&Rebate?61:Corner?37:Rebate?25:17;
                PressPanel(*this,EPressFace::End,Rows,Cols,[&](int J,int K){
                    FVector C=P(1.-2.*K/(Cols-1),2.*J/(Rows-1)-1.);
                    if(!Mid&&Low<.3&&(Rebate||Corner)) {
                        const double T=FMath::Abs(C.Y);
                        C.Y=FMath::Sign(C.Y)*Column(Corner?FMath::Lerp(.58/2.4,1.,Sat((T-.58)/.42)):T,C.Z);
                    }
                    return C;
                },Surround);
                return;
            }
            const auto Well=[&](double U,double V){
                const double T=U*S;
                if(Pipes) return P(.878*U,.796*V);
                {
                    const double R=FMath::Sqrt(U*U+V*V);
                    if(R<1.e-6) return Station(S*LampCentre.X,LampCentre.Y);
                    const FVector2D E=LampEdge(FVector2D(T,V)/R)*R;
                    return Station(S*(LampCentre.X+E.X),LampCentre.Y+E.Y);
                }
            };
            const auto Rim=[&](double U,double V){const FVector C=Well(U,V);return Skin(C.X,C.Y,C.Z);};
            Recess(P,Well,EPressFace::End,Out,Pipes?.34:Mid?.683:1.,
                Lamp?5.8:16.,Surround,Pipes?Carbon:Black,Lamp&&Mid);
            if(Pipes)
            {
                const int Count=Mid?1:2;
                for(int I=0;I<Count;++I)
                {
                    const FVector C=Rim(Mid?0.:S*(I?.438:-.438),Mid?.01:-.3)+Out*(Mid?1.5:3.);
                    const double R=Mid?5.9:5.;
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
                if(Mid)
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
                        },FColor(80,88,98,95));
                    }
                    M.Patch(5,43,[&](int J,int K) {
                        const double U=K/21.-1.;
                        return Rim(S*.88*U,.34+.048*(J-2)+.11*Ease(U))-Out*(2.42+.13*Sq(J-2));
                    },FColor(125,20,34,77));
                    Stop.Patch(3,43,[&](int J,int K) {
                        const double U=K/21.-1.;
                        return Rim(S*.86*U,.34+.079*(J-1)+.11*Ease(U))-Out*2.11;
                    },Hot);
                }
                else
                {
                    // One red band: level beside the boot lid, a raised knee,
                    // then a short vertical end. Clear section underneath.
                    const auto Point=[&](FVector2D P,double Depth) {
                        const FVector C=Station(S*P.X,P.Y);
                        return Skin(C.X,C.Y,C.Z)+X*Depth;
                    };
                    static const FVector2D Band[]={{50.6,81.5},{63.2,81.8},{65.6,82.6},{70.,85.},
                        {72.,85.3},{76.8,83.1},{78.4,81.1},{78.9,75.6}};
                    static const FVector2D Chrome[]={{54.4,77.5},{64.8,77.8},{70.6,80.6},{75.6,79.}};
                    const auto Ribbon=[&](FMesh& Part,const FVector2D* Path,int Count,double Half,double Depth,double Dish,FColor Tint) {
                        const int Cols=(Count-1)*5+1;
                        const auto Side=[&](int I) {
                            const FVector2D A=(Path[FMath::Max(1,I)]-Path[FMath::Max(1,I)-1]).GetSafeNormal();
                            const FVector2D B=(Path[FMath::Min(Count-1,I+1)]-Path[FMath::Min(Count-1,I+1)-1]).GetSafeNormal();
                            const FVector2D T=(A+B).GetSafeNormal();
                            return FVector2D(-T.Y,T.X)/FMath::Max(.6,A.X*T.X+A.Y*T.Y);
                        };
                        Part.Patch(5,Cols,[&](int J,int K0) {
                            const int K=S>0.?K0:Cols-1-K0, I=FMath::Min(Count-2,K/5);
                            const double T=(K-5*I)/5.,W=1.-J*.5;
                            return Point(FMath::Lerp(Path[I],Path[I+1],T)+FMath::Lerp(Side(I),Side(I+1),T)*(W*Half),Depth+Dish*W*W);
                        },Tint);
                    };
                    const auto Under=[&](double Yc) {
                        int I=0; while(I<6 && Yc>Band[I+1].X) ++I;
                        return FMath::Lerp(Band[I].Y,Band[I+1].Y,Sat((Yc-Band[I].X)/(Band[I+1].X-Band[I].X)))-2.1;
                    };
                    // Smoked, wrapped lens as one opaque gloss shell. A clear
                    // cover over the socket turned white at grazing angles.
                    M.Patch(9,64,[&](int J,int K) {
                        const double A=-S*2.*UE_DOUBLE_PI*K/64.,R=.975*(1.-J/8.*.985);
                        const FVector C=Rim(S*R*FMath::Cos(A),R*FMath::Sin(A));
                        return C+X*.35;
                    },FColor(9,10,12,46),true);
                    M.Patch(6,25,[&](int J,int K0) {
                        const double Yc=FMath::Lerp(53.6,76.8,(S>0.?K0:24-K0)/24.);
                        const double Low=73.4+1.8*Ease((56.5-Yc)/3.);
                        return Point({Yc,FMath::Lerp(Under(Yc),Low,J/5.)},.12);
                    },FColor(25,27,31,84));
                    Ribbon(Optics.Reflectors,Chrome,UE_ARRAY_COUNT(Chrome),.2,-.12,0.,Bright);
                    static const FVector2D Clear[]={{58.,73.9},{75.6,73.9}};
                    Ribbon(Optics.Reflectors,Clear,UE_ARRAY_COUNT(Clear),.45,-.1,0.,FColor(116,122,130,110));
                    Ribbon(M,Band,UE_ARRAY_COUNT(Band),1.4,-.3,.5,FColor(206,20,34,52));
                    Ribbon(Stop,Band,UE_ARRAY_COUNT(Band),1.25,-.55,.45,Hot);
                }
                return;
            }
        };
        const double Top=Mid?.563:.623;
        const double Split=Mid?.35:.529;
        if(Mid)
        {
            Tile(-Split,Split,Top,.771,ETile::Paintwork);
            Tile(-Split,Split,.771,.834,ETile::Strip);
            Tile(-Split,Split,.834,1.,ETile::Paintwork);
            M.Patch(7,73,[&](int J,int K){
                const double U=(K/36.-1.)*.446;
                const double T=J/6.;
                const double Rise=.013*Ease((FMath::Abs(U)-.32)/.126);
                return At(U,.767+.071*T+Rise,-.38-.27*FMath::Sin(PI*T));
            },Black);
        }
        else {
            Tile(-Split,Split,Top,1.,ETile::Paintwork);
            M.Patch(2,57,[&](int J,int K){
                const double U=.549*(K/28.-1.);
                return At(U,.777+.022*Sq(U)+.0047*J,-.31);
            },Hide);
        }
        const double Wall=Mid?.579:.58;
        Tile(-1.,1.,.27,Top,ETile::Paintwork);
        Tile(-.214,.214,0.,.27,ETile::Strip);
        for(double S:{-1.,1.})
        {
            Tile(S>0.?Split:-1.,S>0.?1.:-Split,Top,1.,ETile::Lamp);
            Tile(S>0.?.214:-Wall,S>0.?Wall:-.214,0.,.27,ETile::Pipes);
            Tile(S>0.?Wall:-1.,S>0.?1.:-Wall,0.,.27,ETile::Paintwork);
            if(Mid) {
                M.Patch(5,27,[&](int J,int K){
                    const double U=K/26.,V=J/4.;
                    return At(S*(.673+.272*U),.344+.012*U+(.030-.012*U)*V,-.48-.28*FMath::Sin(V*PI));
                },Ruby);
                // One shallow moulded lower apron in the 982. The pipes
                // carry individual collars, not four vertical strakes.
                M.Patch(9,55,[&](int J,int K){
                    const double U=(S>0.?K:54-K)/54.,V=J/8.;
                    const double Turn=Ease((U-.68)/.32);
                    const double H=.316-.204*Turn;
                    return At(S*.821*U,FMath::Lerp(.265-.184*Turn,H,V),-.43-.28*FMath::Sin(PI*V));
                },Carbon);
            } else {
                // Upright housing at the outer wall of each corner recess:
                // a red reflector above a round parking sensor.
                const auto Upright=[&](double U0,double U1,double V0,double V1,double Raise,FColor Tint) {
                    M.Patch(17,7,[&](int J,int K0) {
                        const int K=S>0.?K0:6-K0;
                        const double Edge=(J==0||J==16||K==0||K==6)?0.:1.;
                        const double V=FMath::Lerp(V1,V0,J/16.);
                        return At(S*Across(FMath::Lerp(U0,U1,K/6.),V),V,-.12-Raise*Edge);
                    },Tint);
                };
                Upright(72.2,77.9,.205,.592,.95,Black);
                Upright(73.6,76.6,.345,.575,1.6,FColor(188,22,32,52));
                const FVector Sensor=At(S*Across(75.1,.272),.272,-1.05);
                M.Rod(Sensor,Sensor+Out*.5,1.7,Hide,20);
                M.Rod(Sensor+Out*.3,Sensor+Out*.62,1.25,Black,20);
                // Rolled black edge along the bottom of the paint.
                M.Patch(6,46,[&](int J,int K0){
                    const double U=.95*(S>0.?K0:45-K0)/45.,V=J/5.;
                    return At(S*U,PaintLine(U)+.018*(1.-V)-.012,-.42-.9*FMath::Sin(UE_DOUBLE_PI*V));
                },Black);
                // Four upright diffuser fins, either side of each pair of pipes.
                for(double U0:{.222,.585}) M.Patch(12,7,[&](int J,int K){
                    const double Proud[]={-.1,3.1,4.2,4.5,4.2,3.1,-.1};
                    const double V=.252*(1.-J/11.);
                    return At(S*(U0+.0032*(K-3)),V,-Proud[K]*(.55+.45*Ease((.252-V)/.12)));
                },FColor(49,52,58,66));
            }
        }
        M.Patch(5,55,[&](int J,int K){
            const double T=K/27.-1.,U=(Mid?.873:.70)*T;
            const double Rise[]={.03,1.1,3.5,3.75,.04},Dist[]={8.,5.,1.5,-1.,0.};
            return Skin(Q+Dist[J],U)+Z*(Rise[J]*(Mid?1.-Sq(U):1.-Sq(Sq(T))));
        },Paint);
        // A continuous inset diffuser bridges the open exhaust pockets.
        for(double S:{-1.,1.})
        {
            M.Patch(7,25,[&](int J,int K){
                const double U=.578+.422*K/24.;
                const double H=Mid?.27-.213*Ease((U-.578)/.27):PaintLine(U);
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
            },Mid?Carbon:Paint);
            if(!Mid) M.Patch(2,51,[&](int J,int K){
                const double U=.655*K/50.;
                return At(S*U,.545+.005*J+.128*Ease((U-.505)/.15),-.31);
            },Hide);
        }
        if(!Mid)
        {
            // The transverse silencer hangs in view below the diffuser. The
            // departure sweep lifts these stations by about six centimetres.
            const FVector A(-D.Tail+25.,-46.,14.9),B(-D.Tail+25.,46.,14.9);
            M.Rod(A,B,5.2,FColor(122,124,126,122),28);
            for(double E:{-1.,1.}) M.Rod(FVector(A.X,E*46.,A.Z),FVector(A.X,E*47.,A.Z),5.5,Black,28);
            for(double Yc:{-44.,-22.,-9.,9.,22.,44.}) M.Rod(FVector(A.X,Yc-.5,A.Z),FVector(A.X,Yc+.5,A.Z),5.42,Steel,28);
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
            // Keep the trunk walls inside the wheel tubs; only the parcel
            // shelf spans over them.
            M.Loft({{-178.,61.,76.5,92.},{-145.,65.,76.5,94.},{-134.,65.,76.5,85.}},Leather,.24,20);
            M.Loft({{-178.,50.,19.,84.},{-145.,50.,18.,84.},{-134.,50.,18.,84.},
                {-126.,50.,16.,42.},{-100.,51.,17.,37.},{-83.,58.,18.,34.}},Leather,.24,20);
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
                const FVector B=Skin(Q,S*Open(Q));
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
        Shell(); Canopy(); RearFascia();
        const int32 CabinStart=M.P.Num();
        Cabin();
        return CabinStart;
    }
};
