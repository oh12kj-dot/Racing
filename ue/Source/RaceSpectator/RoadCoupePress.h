// Included inside RoadArt (RoadCarGrid.cpp), after the headers above it there.
#pragma once

// The overhang on these three cars is sculpted in front elevation.
// Use physical cuts on the same formed sheet as the wing and hood.
// Y is a half-width and Z a height from the road (cm); the last few
// cm of the sheet wrap into the side. X is measured from mid-wheelbase.
struct FCoupePress
{
    int Id;
    const double Bay=Id==2?96.:90.;
    static constexpr double Bottom=15.5, Pitch=.75;
    const int Steps=Id==2?128:120;
    double Ridge() const { return Id==2?78.:Id==1?77.:74.; }

    // Horizontal depth sections, sampled at each of the transverse
    // rails. Interpolate the ordinates, not a displacement fitted to
    // every mark. Mirror the first slope at the centreline.
    struct FRail { double X, Sill, Throat, Ridge, Blade, Shoulder, Crown, Top; };
    template<int N>
    static double Press(const FRail (&Data)[N],const double (&Hts)[7],double W,double H)
    {
        const BodyBuck::TStation<FRail> Rail(Data,N,W);
        struct FDepth {double X,D;};
        const FDepth Sheet[]={
            {Hts[0],Rail.Read(&FRail::Sill)},{Hts[1],Rail.Read(&FRail::Throat)},
            {Hts[2],Rail.Read(&FRail::Ridge)},{Hts[3],Rail.Read(&FRail::Blade)},
            {Hts[4],Rail.Read(&FRail::Shoulder)},{Hts[5],Rail.Read(&FRail::Crown)},
            {Hts[6],Rail.Read(&FRail::Top)}
        };
        return BodyBuck::TStation<FDepth>(Sheet,7,H).Read(&FDepth::D);
    }
    double Draw(double W,double H) const
    {
        if(Id==1){
            // RZ34: the grille leans outwards over the lower inlet;
            // the wing turns back by almost half a metre at the lamp.
            static constexpr FRail Zed[]={
                //  y   15.5    20     27    52     57    66     77
                {-30.,211.1,214.2,207.9,214.1,214.7,206.2,181.9},
                {0., 213.9,216.8,210.4,216.4,217.6,208.4,184.7},
                {30.,211.1,214.2,207.9,214.1,214.7,206.2,181.9},
                {49.,207.2,210.2,203.7,209.9,210.6,203.2,178.3},
                {51.,207.1,210.1,203.2,209.3,209.8,201.1,177.7},
                {55.,205.2,207.6,201.5,206.1,204.4,196.3,176.8},
                {62.,200.2,202.5,197.1,198.2,194.8,188.3,174.1},
                {71.,193.1,195.2,191.2,190.5,186.9,178.2,164.1},
                {78.,186.1,187.3,185.7,184.6,181.6,172.5,156.4},
                {82.,181.6,181.9,182.0,182.4,179.0,167.1,152.4},
                {86.,176.4,176.3,176.9,175.9,170.6,160.7,148.1},
                {90.,169.9,169.8,169.6,167.6,164.6,156.1,145.4}
            };
            static constexpr double Heights[]={Bottom,20.,27.,52.,57.,66.,77.};
            const double Base=Press(Zed,Heights,W,H);
            // The two main press lines issue from the grille corner
            // and the exposed lower edge of the US parking lamp.
            const double Eye=55.94-3.63*Bell((W-67.)/9.);
            const double Return=Ease((W-49.)/4.)*Ease((84.-W)/9.);
            const double Rise=Bell((H-Eye)/3.5)*Return;
            const double Corner=Bell((W-81.1-.04*(H-39.))/3.6)
                *Ease((H-17.)/5.)*Ease((56.-H)/6.);
            const double Shoulder=Bell((W-53.)/3.1)*Bell((H-39.)/13.);
            const double Sidewall=Base+.54*Rise+.72*Corner-.48*Shoulder;
            // The C-section at the vertical ends of the cut is a
            // ruled surface; otherwise the chord of the rising side
            // wall would slice the entire painted edge diagonally.
            const double Rule=210.32-.002604*Sq(W)+.225*(H-27.);
            const double ReturnWall=Ease((H-21.)/6.)*Ease((59.-H)/3.)*Ease((54.-W)/3.6);
            return FMath::Lerp(Sidewall,Rule,ReturnWall);
        }
        if(Id==2){
            // MY24 GT. The leading edge of the hood stands over the
            // centre of the grille, not the plane of the lamps: the
            // two meet at the angled return beyond the air boxes.
            static constexpr FRail GT[]={
                //  y   15.5    24    38     51     61     70     78
                {-35.,226.1,228.4,225.4,224.7,225.6,225.4,213.9},
                {0.,  229.1,232.1,228.2,227.5,228.4,228.9,218.6},
                {35., 226.1,228.4,225.4,224.7,225.6,225.4,213.9},
                {45., 224.9,226.7,223.1,222.7,224.2,224.2,211.4},
                {50., 222.7,225.1,221.6,220.8,222.7,222.5,208.6},
                {54., 220.1,223.1,217.3,219.7,216.8,214.3,206.5},
                {59., 215.8,216.8,212.2,218.1,211.6,212.5,204.2},
                {62., 212.4,212.9,210.4,215.4,208.3,210.4,202.9},
                {69., 207.1,205.3,205.9,207.6,203.0,203.4,195.9},
                {76., 201.6,199.7,202.1,203.3,196.8,195.0,186.7},
                {80., 198.8,196.6,198.8,200.4,192.9,189.5,180.3},
                {85., 193.2,192.4,193.9,196.2,186.3,181.8,171.9},
                {87., 190.1,189.7,190.9,193.1,182.7,178.2,167.8},
                {90., 185.8,185.4,185.7,187.2,177.1,172.1,165.8},
                {96., 179.3,180.3,181.6,181.5,174.8,164.7,159.1}
            };
            static constexpr double Heights[]={Bottom,24.,38.,51.,61.,70.,78.};
            const double Base=Press(GT,Heights,W,H);
            const double Knife=53.01+2.11*Ease((W-61.)/21.);
            const double Lip=Ease((W-56.)/5.)*Ease((90.-W)/8.);
            const double Shelf=(.77*Bell((H-Knife)/2.42)-1.04*Bell((H-Knife+3.4)/3.92))*Lip;
            const double Flute=Bell((W-56.37+.64*(H-30.))/3.3)*Bell((H-30.)/6.4);
            const double Sweep=Sq(Ease((65.-W)/20.))*Sq(Sat((H-70.)/8.));
            const double Fold=7.30*Sweep*(1.-Sq(Sat((H-70.)/8.)));
            return Base+Shelf-1.14*Flute+Fold;
        }
        // A90: two deep chamfers either side of a forward central
        // beak. Note the extra 20 cm of wrap at the lamp corners.
        static constexpr FRail Supra[]={
            //   y,   15.5,  25,  44,   54,   61,   69,   74
            {-21., 216.2,217.6,218.0,214.4,210.2,201.2,191.0},
            {  0., 216.8,217.8,218.1,217.5,214.3,204.5,194.4},
            { 21., 216.2,217.6,218.0,214.4,210.2,201.2,191.0},
            { 37., 206.9,206.5,212.6,206.8,201.4,195.1,184.6},
            { 55., 196.5,195.3,204.1,196.2,192.3,184.9,175.5},
            { 67., 187.4,187.7,196.1,187.4,182.3,175.8,164.6},
            { 77., 178.3,178.9,180.4,177.3,172.5,166.7,157.5},
            { 84., 170.2,171.8,170.9,168.2,164.0,158.5,152.4},
            { 90., 164.7,165.2,163.5,161.0,157.8,154.1,149.3}
        };
        static constexpr double Heights[]={Bottom,25.,44.,54.,61.,69.,74.};
        const double Base=Press(Supra,Heights,W,H);
        // Return under the pointed blade, press over the outboard
        // ducts, and the hollow between the side cut and fender.
        const double Fold=Ease((W-19.)/10.)*Ease((74.-W)/12.);
        const double Scallop=Bell((H-50.7-.091*(W-43.))/4.5)*Fold;
        const double Lip=Bell((H-45.8-.067*(W-43.))/2.7)*Fold;
        const double Bridge=Bell((W-24.-.254*(43.-H))/6.6)*Ease((52.-H)/10.);
        const double Hollow=Bell((W-74.+.135*(50.-H))/8.1)*Bell((H-46.)/9.8);
        // On oblique views the side opening turns almost up to the
        // plane of the wheel. Form it into a diagonal return, with
        // the sweep of the lower wing carried around the duct.
        const double Rail=Ease((W-38.)/20.)*Ease((87.-W)/14.);
        const double Outer=Ease((W-62.)/11.)*Ease((85.-W)/10.);
        const double Blade=Rail*1.81*Ease((55.-H)/8.)*Ease((H-30.)/14.);
        const double Wing=7.54*Outer*Ease((46.-H)/16.);
        const double Surface=Base-1.08*Scallop+.53*Lip
            -.97*Bridge-.88*Hollow+Blade+Wing;
        const double Slit=172.74-.79*(H-50.)-.106*(W-80.);
        const double T=W-79.19-.245*(H-50.)-.019*Sq(H-50.);
        const double Span=Ease((10.47+T)/7.5)*Ease((7.3-T)/5.1);
        const double Depth=Ease((H-32.)/10.)*Ease((59.04+.39*(W-80.)-H)/5.44);
        // Keep the painted bumper face continuous outside the cut.
        // The throat behind it is formed separately in Well().
        const double Relief=Slit-Surface;
        const double PressedReturn=Relief/FMath::Sqrt(1.+Sq(Relief/1.1));
        return Surface+PressedReturn*Span*Depth;
    }

    FVector Form(double Sy,double H) const
    {
        const double W=FMath::Abs(Sy);
        const double Tuck=Id==2?2.36+1.42*Ease((H-53.)/25.)+2.74*Ease((27.-H)/12.):
            Id==1?1.21+2.33*Ease((H-62.)/15.):
            1.36+1.88*Ease((H-52.)/22.)+1.94*Ease((27.-H)/12.);
        const double Turn=Sq(Sat(1.-.445*(Bay-W)/Tuck));
        return {Draw(W,H),Sy-FMath::Sign(Sy)*Turn*Tuck,H};
    }

    // One new surface all the way to the near-vertical return of the
    // arch. Its start is behind the lamp only at shoulder height, never
    // in the tyre tub. Preserve the old end of the bonnet at the cowl.
    template<class Sheet>
    FVector Join(const FShape& D,double Q,double U,double V,Sheet Stock) const
    {
        const double Start=D.Axle+(Id==2?39.23-(34.96-1.86*Ease((.86-FMath::Abs(U))/.5))*Ease((V-.45)/.55):
            Id==1?39.16-23.75*Ease((V-.52)/.48)-12.62*Ease((V-.836)/.164):38.-19.5*Ease((V-.455)/.545));
        if(Q<=Start) return Stock(Q,U,V);
        const FVector A=Stock(Start,U,V),B=Form(U*Bay,FMath::Lerp(Bottom,Ridge(),V));
        const FVector Tangent=(A-Stock(Start-.23,U,V))/.23;
        const double Run=B.X-A.X,T=Sat((Q-Start)/(D.Nose-Start));
        // Preserve the tangent plane across the return. Prescribing
        // a common bonnet slope across this whole section leaves a
        // false panel line over the lamp and a pinch in the shoulder.
        const FVector N=Normal(U*Bay,B.Z);
        const double Side=Ease((FMath::Abs(U)-.8)/.2);
        const FVector Rim=Normal(Bay,B.Z);
        const double CornerSlope=-(Id==1?.52:.38)*Ease((V-.83)/.17);
        const double Bend=-(Rim.X+Rim.Z*CornerSlope)/FMath::Max(.3,Rim.Y);
        const double Dy=U*FMath::Lerp(-.023,Bend,Side);
        const double Crown=-(N.X+N.Y*Dy)/FMath::Max(.061,N.Z);
        const double Dz=FMath::Lerp(CornerSlope,FMath::Clamp(Crown,-1.2,-.14),Ease((V-.986)/.014));
        // The GT extractor sits on a short central rise between
        // sloping shoulders. A90 carries its spine further forward.
        // Fair the profile across the bonnet, not the vertical lamp or
        // the cowl. The easing also preserves both boundary tangents.
        const double Width=FMath::Abs(U);
        const double CrownDelta=Id==2 ?
            (1.72*Ease((.59-Width)/.27)*Ease((T-.16)/.26)*Ease((.84-T)/.31)
            -2.66*Ease((Width-.382)/.258)*Ease((1.-Width)/.225)) :
            Id==1?-.61*Sq(1.-Sq(Width)):.38*Sq(1.-Sq(Width));
        const double CrownBlend=Ease((V-(Id==0?.60:.78))/(Id==0?.40:.22));
        const double Relief=CrownDelta*16.*Sq(T*(1.-T))*CrownBlend;
        return {FMath::Lerp(A.X,B.X,T),
                BodyBuck::Segment(A.Y,B.Y,Tangent.Y*Run,Dy*Run,T),
                BodyBuck::Segment(A.Z,B.Z,Tangent.Z*Run,Dz*Run,T)+Relief};
    }

    struct FLand { double X,Lo,Hi; };
    enum EKind { Centre,Duct,Curtain,Light,PortCount };
    struct FCut
    {
        const FLand* Points;
        int32 Count;
        template<int32 N> constexpr FCut(const FLand (&In)[N]):Points(In),Count(N) {}
        constexpr FCut():Points(nullptr),Count(0){}
        double First() const {return Points[0].X;}
        double Last() const {return Points[Count-1].X;}
        bool Active(double W) const {return Count && W>=First() && W<=Last();}
        FVector2D Range(double W) const
        {
            const BodyBuck::TStation<FLand> S(Points,Count,W);
            return {S.Read(&FLand::Lo),S.Read(&FLand::Hi)};
        }
    };
    FCut Outline(int Port) const
    {
        if(Id==1){
            // Near and far corners, crown and change of curvature of
            // both returns solved jointly in profile and elevation.
            static constexpr FLand ZedLamp[]={
                {54.75,61.66,61.66},{58.71,58.98,68.48},{62.1,57.76,72.21},
                {66.,57.22,73.18},{70.,57.42,73.88},{75.,58.63,74.16},
                {78.,59.89,74.06},{81.4,62.51,73.60},{83.5,66.79,73.02},
                {85.5,72.29,72.29}
            };
            static constexpr FLand ZedMouth[]={
                {0.,27.09,56.07},{26.,27.06,56.26},{46.5,27.02,56.42},
                {48.75,27.04,56.36},{49.5,27.67,55.58},{50.25,41.53,41.53}
            };
            if(Port==Centre) return ZedMouth;
            if(Port==Light) return ZedLamp;
            return {};
        }
        if(Id==2){
            static constexpr FLand GTLower[]={
                {0.,23.99,35.35},{34.,24.28,36.05},{43.1,24.43,36.55},
                {44.25,24.47,36.38},{49.5,24.63,30.39},{54.,24.91,24.91}
            };
            static constexpr FLand GTSide[]={
                {58.5,36.15,36.15},{61.5,32.29,37.22},{66.,26.69,39.38},
                {72.,27.14,44.86},{75.66,27.46,47.25},{82.29,27.92,48.19},
                {84.,28.42,48.27},{86.25,30.03,42.93},{87.75,34.47,34.47}
            };
            static constexpr FLand GTUpper[]={
                {0.,40.26,68.52},{31.,40.58,68.59},{45.55,41.02,68.88},
                {48.24,41.21,68.93},{50.25,41.82,68.73},{52.5,43.45,65.71},
                {57.,47.48,57.28},{59.25,50.18,52.31},{60.,51.14,51.14}
            };
            static constexpr FLand GTLight[]={
                {54.,68.66,68.66},{56.,65.96,68.81},{59.75,60.89,69.24},
                {63.,60.4,69.68},{69.,60.75,70.18},{74.,61.09,70.39},
                {80.,61.54,70.55},{85.,62.19,70.88},{87.,63.45,71.07},
                {88.5,66.02,71.21},{90.,71.09,71.09}
            };
            switch(Port){
                case Centre: return GTLower;
                case Duct: return GTSide;
                case Curtain: return GTUpper;
                default: return GTLight;
            }
        }
        // Edges were picked on the full resolution straight-on photo,
        // then back-projected using the fitted depth (not bbox ratios).
        // Cross section knots describe the physical opening, not the
        // diffuse black shadow below it or the front number plate.
        static constexpr FLand SupraLamp[]={
            {24.,53.29,53.29},{24.75,52.43,54.43},{27.5,52.53,55.46},
            {35.,53.,57.05},{37.3,53.18,57.49},{39.8,53.36,59.07},
            {45.4,53.81,63.84},{49.,54.12,66.64},{53.5,54.54,68.34},
            {62.1,55.29,69.54},{72.4,56.49,70.04},{76.1,56.95,69.67},
            {79.6,57.79,68.93},{81.4,58.34,67.98},{82.5,58.73,66.91},
            {83.25,59.29,65.45},{84.,62.46,62.46}
        };
        static constexpr FLand SupraMouth[]={
            {0.,21.04,51.95},{13.5,21.12,51.93},{15.75,21.22,51.67},
            {17.25,21.26,49.67},{19.5,21.28,43.59},{22.5,21.31,31.96},
            {23.25,21.34,28.97},{24.,23.34,23.34}
        };
        static constexpr FLand SupraDuct[]={
            {23.25,44.17,44.17},{24.75,38.65,44.56},{27.75,30.09,44.92},
            {30.75,25.5,45.21},{33.,24.49,45.37},{36.,23.95,45.64},
            {48.,23.54,46.38},{56.75,23.33,47.02},{59.,23.29,46.93},
            {61.7,23.23,45.44},{63.75,23.18,43.63},{66.,22.74,40.84},
            {69.,21.29,35.81},{72.,20.5,29.83},{73.5,20.22,25.71},
            {74.25,20.13,20.13}
        };
        static constexpr FLand SupraCurtain[]={
            {75.75,46.01,46.01},{76.5,41.65,50.86},{77.25,41.09,52.33},
            {78.75,41.58,54.29},{80.25,44.51,56.11},{81.75,49.91,57.53},
            {82.5,53.49,58.32},{83.25,58.61,58.61}
        };
        switch(Port){
            case Centre: return SupraMouth;
            case Duct: return SupraDuct;
            case Curtain: return SupraCurtain;
            default: return SupraLamp;
        }
    }
    // Each column contains only solid runs. Join the common runs by
    // their actual heights rather than stretching a rectangular patch
    // around a curved hole. A cut opens at a single vertex and ends
    // at a single vertex, including on the narrow end of the lamp.
    struct FColumn
    {
        int32 First=0,Last=0;
        int32 Lower[PortCount]={},Upper[PortCount]={};
    };
    FVector Normal(double Sy,double H) const
    {
        const FVector Across=Form(FMath::Min(Bay,Sy+.026),H)-Form(FMath::Max(-Bay,Sy-.026),H);
        const FVector Up=Form(Sy,FMath::Min(Ridge(),H+.026))-Form(Sy,FMath::Max(Bottom,H-.026));
        return FVector::CrossProduct(Across,Up).GetSafeNormal();
    }
    // Match the existing vertices on the wing, floor and bonnet, down
    // to the linear chord between each pair of samples on those skins.
    FVector Boundary(double Sy,double H) const
    {
        if(FMath::Abs(Sy)>=Bay) {
            const double Level=(H-Bottom)*21./(Ridge()-Bottom);
            const int K=FMath::Clamp(int(Level),0,20);
            return FMath::Lerp(Form(Sy,FMath::Lerp(Bottom,Ridge(),K/21.)),
                               Form(Sy,FMath::Lerp(Bottom,Ridge(),(K+1)/21.)),Level-K);
        }
        if(H>=Ridge() || H<=Bottom) {
            const int N=Id==2 && H>=Ridge()?32:24;
            const double U=FMath::Abs(Sy)*N/Bay;
            const int K=int(U);
            const double Step=FMath::Sign(Sy)*Bay/N;
            return FMath::Lerp(Form(K*Step,H),Form((K+1)*Step,H),U-K);
        }
        return Form(Sy,H);
    }
    void Stamp(FMesh& M,FColor Paint,double S) const
    {
        FColumn Last;
        for(int L=0;L<=Steps;++L) {
            const double W=L*Pitch;
            FColumn Now;
            const auto Dot=[&](double H){
                M.Vertex(Boundary(S*W,H),Normal(S*W,H),Paint);
                return M.P.Num()-1;
            };
            Now.First=Dot(Bottom);
            const auto Fill=[&](double H){
                const double A=M.P[M.P.Num()-1].Z;
                const bool Shoulder=Id==0 && W>=72. && W<=85.5 && H>41. && A<59.;
                const int Rows=1+int((H-A)/(Shoulder?.73:1.37));
                for(int K=1;K<Rows;++K) Dot(FMath::Lerp(A,H,double(K)/Rows));
                return Dot(H);
            };
            for(int Port=0;Port<PortCount;++Port){
                const FCut Cut=Outline(Port);
                if(!Cut.Active(W)) continue;
                const FVector2D Bounds=Cut.Range(W);
                Now.Lower[Port]=Fill(Bounds.X);
                Now.Upper[Port]=Bounds.Y>Bounds.X?Dot(Bounds.Y):Now.Lower[Port];
            }
            if(L==Steps) {
                // Identical stations along the wing avoid slivers.
                for(int K=1;K<=21;++K) Now.Last=Dot(FMath::Lerp(Bottom,Ridge(),K/21.));
            } else Now.Last=Fill(Ridge());
            if(L>0) {
                int A=Last.First,B=Now.First;
                const auto Zip=[&](int A1,int B1) {
                    while(A<A1 || B<B1) {
                        if(B==B1 || (A<A1 && M.P[A+1].Z<M.P[B+1].Z)) {
                            M.Tri(A,B,A+1);
                            ++A;
                        } else {
                            M.Tri(A,B,B+1);
                            ++B;
                        }
                    }
                };
                for(int Port=0;Port<PortCount;++Port){
                    if(!Last.Lower[Port] || !Now.Lower[Port]) continue;
                    Zip(Last.Lower[Port],Now.Lower[Port]);
                    A=Last.Upper[Port]; B=Now.Upper[Port];
                }
                Zip(Last.Last,Now.Last);
            }
            Last=Now;
        }
    }

    void Well(FMesh& M,FOpticalHardware& Optics,int Port,double S,FColor Paint) const
    {
        const FCut Cut=Outline(Port);
        if(!Cut.Count) return;
        const bool Lamp=Port==Light;
        const int N=FMath::RoundToInt((Cut.Last()-Cut.First())/Pitch);
        const bool SupraLamp=Id==0 && Lamp;
        const double CoverSeat=SupraLamp?.43:.29;
        const double Depth=Lamp?(SupraLamp?8.2:6.4):Port==Curtain && Id==0?5.15:10.6;
        const auto CoverPoint=[&](double W,double V) {
            const auto Span=Cut.Range(W);
            const double H=FMath::Lerp(Span.X,Span.Y,.5+.5*V*.953);
            const double TipBlend=Ease((Span.Y-Span.X)/6.);
            const double Bow=(SupraLamp?1.14:.78)*(1.-Sq(V));
            return Form(S*W,H)-X*((CoverSeat-Bow)*TipBlend);
        };
        const auto At=[&](int K,double V,double Dp){
            const double W=Cut.First()+Pitch*K;
            const auto Span=Cut.Range(W);
            return Form(S*W,FMath::Lerp(Span.X,Span.Y,.5+.5*V))-X*Dp;
        };
        // Same knots as the pressed edge. Fold the rolled gasket into
        // the throat. The rear baffle is separate from the front grille.
        for(double Sign:{-1.,1.}) {
            const auto Edge=[&](int J,int K) {
                const double Dp[]={0.,.18,.91,1.24,Depth};
                const double Scale[]={1.,.979,.933,.905,.897};
                const int C=Sign*S<0.?K:N-K;
                if(Lamp) {
                    // Shared edges between the pressing, gasket, cover and housing.
                    const double RollDepth[]={0.,.024,.15,CoverSeat,1.06,0.};
                    constexpr double RollSpan[]={1.,.982,.961,.953,.914,.897};
                    const auto Span=Cut.Range(Cut.First()+Pitch*C);
                    const double TipBlend=Ease((Span.Y-Span.X)/6.);
                    return At(C,Sign*RollSpan[J],J==5?Depth:RollDepth[J]*TipBlend);
                }
                if(Id==0 && Port==Duct && Sign<0.) {
                    // The painted sill rolls inward through the lower
                    // half of the opening. Extend its depth around the
                    // inner heel; leave a dark cavity behind the mesh.
                    const double W=Cut.First()+Pitch*C;
                    const double Seat=2.18+5.97*Bell((W-32.9)/6.8);
                    const double Fraction[]={0.,.24,.58,.96,0.};
                    return At(C,-Scale[J],Dp[J]+Fraction[J]*Seat);
                }
                return At(C,Sign*Scale[J],Dp[J]);
            };
            const bool Sill=Id==0 && Port==Duct && Sign<0.;
            const bool CurtainLip=Id==0 && Port==Curtain;
            if(Lamp) {
                M.Patch(3,N+1,Edge,Paint);
                M.Patch(2,N+1,[&](int J,int K){return Edge(J+2,K);},Black);
                M.Patch(3,N+1,[&](int J,int K){return Edge(J+3,K);},Hide);
            } else if(Sill) {
                M.Patch(2,N+1,[&](int J,int K){
                    return FMath::Lerp(Edge(0,K),Edge(1,K),.095*J);
                },FColor(49,52,56,132));
                M.Patch(4,N+1,[&](int J,int K){
                    if(!J) return FMath::Lerp(Edge(0,K),Edge(1,K),.095);
                    return Edge(J,K);
                },Paint);
                M.Patch(2,N+1,[&](int J,int K){return Edge(J+3,K);},Hide);
            } else if(CurtainLip) {
                M.Patch(3,N+1,Edge,Paint);
                M.Patch(3,N+1,[&](int J,int K){return Edge(J+2,K);},Hide);
            } else {
                M.Patch(3,N+1,Edge,Lamp?Black:FColor(49,52,56,132));
                M.Patch(3,N+1,[&](int J,int K){return Edge(J+2,K);},
                        Lamp?FColor(58,63,69,112):FColor(37,40,43,171));
            }
        }
        const auto Sheet=[&](FMesh& Part,int Rows,bool Glass,FColor Tint) {
            int Start=0;
            for(int K=0;K<=N;++K) {
                const int Base=Part.P.Num();
                const double W=Cut.First()+Pitch*K;
                const auto Span=Cut.Range(W);
                const bool Tip=Span.Y-Span.X<.001;
                const int Segments=Tip?0:Rows;
                for(int J=0;J<=Segments;++J) {
                    const double T=Tip?0.:2.*J/Rows-1.;
                    const double V=T*(Glass?.953:.897);
                    const double H=FMath::Lerp(Span.X,Span.Y,.5+.5*V);
                    if(Glass) {
                        const double L=FMath::Max(Cut.First(),W-.08);
                        const double R=FMath::Min(Cut.Last(),W+.08);
                        const FVector Across=CoverPoint(R,T)-CoverPoint(L,T);
                        const FVector Up=CoverPoint(W,FMath::Min(1.,T+.02))-
                            CoverPoint(W,FMath::Max(-1.,T-.02));
                        const FVector Nrm=S*FVector::CrossProduct(Across,Up);
                        Part.Vertex(CoverPoint(W,T),Tip?Normal(S*W,H):Nrm.GetSafeNormal(),Tint);
                    } else {
                        Part.Vertex(At(K,V,Depth),Normal(S*W,H),Tint);
                    }
                }
                if(K) {
                    const bool Point=Start+1==Base;
                    for(int J=0;J<Rows;++J) {
                        const int A=Point?Start:Start+J,B=Tip?Base:Base+J;
                        if(!Point) Part.Tri(A,B,A+1);
                        if(!Tip) Part.Tri(A+(Point?0:1),B,B+1);
                    }
                }
                Start=Base;
            }
        };
        Sheet(M,Lamp?5:4,false,Lamp?FColor(27,33,40,110):Inlet);
        if(Lamp) Sheet(Optics.Polycarbonate,14,true,Ice);
    }

    // A moulded rib or a light pipe swept in the same coordinates as
    // the opening. Width is measured across, not vertically: the elbow
    // of the guide keeps its section as it turns through the corner.
    struct FNode {double X,W,H,R;};
    template<int N>
    void Rib(FMesh& M,double S,const FNode (&Points)[N],double Depth,FColor Colour) const
    {
        const int Samples=FMath::Max(10,int(Points[N-1].X*1.3));
        const auto Rail=[&](double D){
            const BodyBuck::TStation<FNode> At(Points,N,D);
            return FVector(At.Read(&FNode::R),At.Read(&FNode::W),At.Read(&FNode::H));
        };
        M.Patch(5,Samples+1,[&](int J,int K){
            const double D=Points[N-1].X*double(S>0.?K:Samples-K)/Samples;
            const FVector Mark=Rail(D),Tangent=Rail(D+.14)-Rail(D-.14);
            const FVector Across=FVector(0.,-Tangent.Z,Tangent.Y).GetSafeNormal();
            const double V=J*.5-1.;
            const FVector P=Mark+Across*V*Mark.X;
            return Form(S*P.Y,P.Z)-X*(Depth+Sq(V)*FMath::Min(.36,Mark.X*.44));
        },Colour);
    }

    void Diamond(FMesh& M,double S,int Port,double Step,double Rise,double Dp,double VerticalJoin=0.) const
    {
        const FCut Cut=Outline(Port);
        const double Origin=Cut.First();
        const double Radius=.53*Step;
        for(int J=0;J<2.*(Ridge()-Bottom)/Rise;++J) for(int K=0;K<16;++K) {
            const double W=Origin+(K+.5*(J%2))*Step,H=Bottom+(J+1)*Rise*.5;
            if(W+Radius>Cut.Last() || H>=Ridge()) continue;
            if(!K && !(J%2) && (Port!=Centre || S<0.)) continue;
            bool Clear=true;
            for(int L=-1;L<=1;++L) {
                const double Y0=FMath::Abs(W+L*Radius);
                if(!Cut.Active(Y0)) { Clear=false;break; }
                const auto Span=Cut.Range(Y0);
                const double Gap=(Span.Y-Span.X)*.434-(L==0?.51*Rise:0.);
                if(FMath::Abs(H-.5*(Span.X+Span.Y))>Gap) {Clear=false;break;}
            }
            if(!Clear) continue;
            const int Sides=VerticalJoin>0.?6:4;
            const auto Cell=[&](int J0,int L) {
                const double A=S*L*UE_DOUBLE_PI*.5;
                const double R=J0?.85:1.;
                double DY=Radius*FMath::Cos(A),DZ=.51*Rise*FMath::Sin(A);
                if(Sides==6) {
                    const int Corner=S>0.?L:(6-L)%6;
                    static constexpr double Lateral[]={.5,.5,0.,-.5,-.5,0.};
                    const double HalfJoin=.5*VerticalJoin;
                    const double Vertical[]={-HalfJoin,HalfJoin,.51,HalfJoin,-HalfJoin,-.51};
                    DY=Step*Lateral[Corner];
                    DZ=Rise*Vertical[Corner];
                }
                return Form(S*(W+R*DY),H+R*DZ)-
                       X*(Dp+(J0==0?.13:J0==1?0.:1.28));
            };
            M.Patch(2,Sides,Cell,FColor(69,74,80,137),true);
            M.Patch(2,Sides,[&](int J0,int L){return Cell(J0+1,L);},Black,true);
        }
    }
    void ZedHardware(FMesh& M,FOpticalHardware& Optics,double S) const
    {
        // Four rows of six round-ended dark metallic ports on the
        // Performance. These are open tubes in front of a deeper
        // baffle. The lower intake has a different pitch and finish.
        const auto Slot=[&](double W,double H,double Rx,double Rz,double Seat,bool Upper) {
            const auto Loop=[&](int J,int K) {
                const double A=K*UE_DOUBLE_PI/12.;
                const double End=FMath::Cos(A);
                const double U=FMath::Sign(End)*(Rx-Rz)+Rz*End;
                const double R[]={1.,.96,.916,.90};
                const double Depth[]={.8,.0,.13,3.2};
                // Follow the bowed grille centreline, not a series
                // of straight bars on the face of a flat box.
                const double B=Upper?R[J]:FMath::Lerp(R[J],1.,.54);
                const double L=W+U*B;
                const double Z0=H+S*B*Rz*FMath::Sin(A);
                return Form(S*L,Z0)-X*(Seat+Depth[J]);
            };
            M.Patch(3,24,Loop,Upper?FColor(135,142,146,112):FColor(55,60,65,138),true);
            M.Patch(2,24,[&](int J,int K){return Loop(J+2,K);},Hide,true);
        };
        for(int Col=0;Col<3;++Col) for(int Row=0;Row<4;++Row)
            Slot(8.24+16.28*Col,41.18+3.94*Row,8.04,1.91,1.94,true);
        for(int Col=0;Col<2;++Col) for(int Row=0;Row<2;++Row)
            Slot(18.8+19.64*Col,31.6+4.79*Row,9.84,2.36,4.43,false);
        M.Patch(4,34,[&](int J,int K){
            const double W=(S>0.?K:33-K)*1.46;
            return Form(S*W,38.69+.299*J)-X*(2.18+.193*Sq(J-1.));
        },FColor(65,71,74,144));
        M.Patch(9,18,[&](int J,int K){
            const double V=J/8.,T=S>0.?K:17-K,W=T*(.49+.052*V);
            return Form(S*W,28.49+10.5*V+.96*Sq(Sq(Sq(T/17.))))-X*(3.36+.14*V);
        },FColor(50,54,57,166));

        // The two swept half-moons are independent. The outer amber
        // marker sits between their tapered ends on the US car.
        static constexpr FNode ArcTop[]={
            {0.,58.4,66.61,.14},{4.,62.35,68.73,.62},
            {9.,67.35,70.35,.95},{14.,72.35,71.2,.92},
            {20.,78.35,71.95,.7},{24.,82.35,71.21,.29}
        };
        static constexpr FNode ArcBottom[]={
            {0.,58.91,61.02,.25},{1.35,60.26,60.28,.69},{6.,64.91,59.19,1.14},
            {10.,68.91,59.29,1.02},{14.,72.91,59.93,.82},
            {18.,76.91,61.12,.71},{22.,80.8,63.74,.36}
        };
        static constexpr FNode Reflector[]={
            {0.,80.74,63.94,.28},{2.5,81.53,66.69,1.34},
            {5.,82.37,69.09,1.22},{6.5,82.94,70.47,.4}
        };
        Rib(M,S,ArcTop,1.21,FColor(225,231,235,89));
        Rib(M,S,ArcBottom,1.07,FColor(220,226,230,89));
        Rib(M,S,Reflector,.88,FColor(228,127,28,113));
        // The reflector pocket sweeps from the emitter bank to
        // the upper guide. The module sits ahead of this pocket.
        Optics.Reflectors.Patch(7,27,[&](int J,int K){
            const double U=(S>0.?K:26-K)/26.,V=J/6.;
            const double W=57.27+22.75*U;
            const double H=62.12+3.25*U+5.6*V+2.41*Bell((U-.61)/.37)-.98*Sq(1.-U);
            return Form(S*W,H)-X*(3.58+1.26*Bell((V-.44)/.31));
        },FColor(65,76,88,96));
        const FVector Bowl=Form(S*76.1,65.89)-X*3.02;
        Optics.Projector(M,Bowl,X+S*Y*1.27+Z*1.18,2.38);
        for(int I=0;I<6;++I) {
            const double W=62.26+1.46*I;
            Optics.Reflectors.Patch(4,16,[&](int J,int K){
                const double A=K*S*UE_DOUBLE_PI/8.;
                const auto P=ApertureRay(FMath::Cos(A),FMath::Sin(A),.53);
                const double R=1.-J*.29;
                return Form(S*(W+.69*P.X*R),65.2+.976*P.Y*R)-X*(2.03+.28*Sq(R));
            },FColor(136,155,169,99),true);
        }
        static constexpr FNode Hood[]={
            {0.,0.,67.22,.153},{19.,19.,67.36,.152},{39.,39.,67.67,.148},
            {54.,54.,68.41,.159},{58.84,58.84,68.68,.162}
        };
        Rib(M,S,Hood,-.24,FColor(32,34,37,145));
        static constexpr FNode Return[]={
            {0.,62.1,72.21,.128},{4.9,64.,77.,.129}
        };
        Rib(M,S,Return,-.26,FColor(32,34,37,145));
        static constexpr FNode Corner[]={
            {0.,85.5,72.29,.151},{5.2,90.,69.06,.138}
        };
        Rib(M,S,Corner,-.267,FColor(38,41,43,144));
        // The plastic chin turns under a body-coloured outer ledge.
        M.Patch(6,Steps+1,[&](int J,int K){
            const double W=(S>0.?Steps-K:K)*Pitch;
            const double Level[]={4.17,3.88,3.15,2.51,1.27,-.16};
            const double Depth[]={.19,.46,.82,.94,.81,-.73};
            const double H=Bottom+Level[J]-.82*Ease((W-53.)/15.);
            return Form(S*W,H)+X*Depth[J];
        },FColor(38,42,46,164));
    }
    void FastbackHardware(FMesh& M,FOpticalHardware& Optics,double S) const
    {
        // Each GT unit has three U-shaped return guides *beneath*
        // separate flat light bars. The flags are not emitters.
        for(int I=0;I<3;++I){
            const double W[]={62.62,71.47,80.72},Z0[]={62.08,62.47,63.06};
            const double U=W[I],H=Z0[I];
            const FNode Foot[]={
                {0.,U-4.16,H+4.02,.16},{3.4,U-3.26,H+.45,.32},
                {4.,U-2.55,H-.18,.342},{6.5,U,H,.35},{9.,U+2.55,H+.18,.341},
                {9.8,U+3.19,H+.67,.334},{13.6,U+3.84,H+4.12,.17}
            };
            Rib(M,S,Foot,.75,FColor(217,225,231,84));
            const FNode Blade[]={
                {0.,U-4.25,H+5.06,.47},{.44,U-3.81,H+5.15,.81},
                {4.21,U,H+5.35,.92},{8.21,U+4.,H+5.55,.83},{8.54,U+4.33,H+5.61,.45}
            };
            Rib(Optics.Reflectors,S,Blade,1.07,FColor(188,196,201,95));
            const auto Tray=[&](double A,double B,double Depth) {
                const double Y0=U+2.86*A+.34*B;
                return Form(S*Y0,H+2.27+1.82*B+.17*A)-X*Depth;
            };
            Optics.Reflectors.Patch(6,28,[&](int J,int K){
                const double A=K*S*UE_DOUBLE_PI/14.;
                const auto UV=ApertureRay(FMath::Cos(A),FMath::Sin(A),.41);
                const double Scale[]={1.,.948,.893,.863,.736,.589};
                const double Dp[]={3.75,2.17,1.93,1.93,2.88,3.48};
                return Tray(Scale[J]*UV.X,Scale[J]*UV.Y,Dp[J]);
            },FColor(101,111,121,123),true);
            M.Patch(7,11,[&](int J,int K){
                const double A=S*(K/5.-1.),B=J/3.-1.;
                return Tray(.708*A,.713*B,2.26+.77*Sq(A)+.96*Sq(B));
            },FColor(62,74,84,66));
            M.Patch(3,9,[&](int J,int K){
                const double A=S*(K/4.-1.);
                return Tray(.61*A,.197+.094*J-.153*Sq(A),2.26-.35*A+.54*Sq(A));
            },FColor(156,163,171,99));
        }
        // Elliptical hex cells from the grille close-up. Both sides
        // of each tube are formed; the dark rear surface remains set
        // behind it. The two high air intakes have a rolled edge.
        for(int Port:{Centre,Duct,Curtain}){
            const FCut Cut=Outline(Port);
            const double Dx=11.18,Dz=1.752,First=Port==Duct?60.:0.;
            for(int Row=0;Row<11;++Row) for(int Col=0;Col<6;++Col){
                if(!Col && !(Row%2) && Port!=Duct && S<0.) continue;
                const double W=First+(Col+.5*(Row%2))*Dx;
                const double H=(Port==Curtain?51.64:Port==Centre?26.53:29.67)+Row*Dz;
                // A half cell seats against the inside wall, never
                // through the painted eyebrow or the lower returns.
                if(W+3.76>Cut.Last() || H>66.61 || (Port==Curtain && W>39.24-.245*(H-49.))) continue;
                bool Clear=true;
                for(int E=-1;E<2;++E){
                    const double U=FMath::Abs(W+3.75*E);
                    const auto Slot=Cut.Range(U);
                    if(!Cut.Active(U) || FMath::Abs(H-.5*(Slot.X+Slot.Y))+(E?0.:1.74)>.447*(Slot.Y-Slot.X)){
                        Clear=false; break;
                    }
                }
                if(!Clear) continue;
                const auto Cell=[&](int J,int K){
                    const double A=K*S*UE_DOUBLE_PI/3.,R=J?.87:1.02;
                    const double Dp=Port==Duct?4.61:5.36;
                    const double W0=W+3.74*R*FMath::Cos(A),H0=H+2.012*R*FMath::Sin(A);
                    return Form(S*W0,H0)-X*(Dp+(J==0?.13:J==1?0.:1.48));
                };
                M.Patch(2,6,Cell,FColor(83,86,89,127),true);
                M.Patch(2,6,[&](int J,int K){return Cell(J+1,K);},Hide,true);
            }
        }
        // The two narrow outboard air boxes each have their own
        // set of textured upright blades, downstream of the lip.
        for(int I=0;I<4;++I) {
            M.Patch(3,8,[&](int J,int K){
                const double U=(K/7.-.5)*S;
                const double W=39.71+2.64*I+U+.46*(8.-J);
                const double H=52.44+5.86*J+.36*I;
                return Form(S*W,H)-X*(7.07+Sq(U));
            },FColor(58,63,68,135));
        }
        static constexpr FNode Box[]={
            {0.,35.74,66.88,.62},{10.,38.36,57.14,1.04},{17.,40.33,50.52,1.18},
            {19.,41.87,49.64,1.16},{28.,50.81,50.63,1.16},{33.,55.38,52.58,.91}
        };
        Rib(M,S,Box,2.61,FColor(73,77,81,122));
        static constexpr FNode Sill[]={
            {0.,0.,47.78,.44},{17.,17.,47.88,.47},{35.,35.,48.05,.53},
            {49.,49.,48.69,.54},{56.,55.94,50.45,.32}
        };
        Rib(M,S,Sill,2.11,FColor(105,110,114,113));
        M.Patch(6,46,[&](int J,int K){
            const double U=S>0.?K/45.:1.-K/45.,V=J/5.;
            const double W=56.93*U;
            const double H1=40.65+.84*Sq(U)+6.46*Sq(Sq(Sq(U)));
            const double H2=47.74+.36*Sq(U)+2.56*Sq(Sq(Sq(U)));
            return Form(S*W,FMath::Lerp(H1,H2,V))-X*(2.05+.76*Sq(V-.19));
        },FColor(34,36,41,155));
        // The chamfer above the duct shares the edge of the opening.
        const auto Side=Outline(Duct);
        M.Patch(10,51,[&](int J,int K){
            const double U=S>0.?K/50.:1.-K/50.,V=J/9.;
            const double W=58.5+29.25*U;
            const double Hi=51.43+3.57*Ease((W-59.)/24.)-16.88*Sq(Sq(Sq(Sq(U))));
            const double H=FMath::Lerp(Side.Range(W).Y,Hi,V);
            return Form(S*W,H)+X*(.338+.25*Bell((H-Hi+1.11)/1.19));
        },FColor(49,53,58,151));
        static constexpr FNode DuctLip[]={
            {0.,58.67,36.46,.18},{8.,66.18,39.46,.44},{18.,73.99,46.47,.59},
            {22.,77.64,47.87,.69},{29.,84.43,48.45,.53}
        };
        Rib(M,S,DuctLip,-.55,FColor(72,76,81,134));
        static constexpr FNode Hood[]={
            {0.,0.,76.11,.12},{38.,38.,75.64,.134},{53.,53.,74.54,.154},
            {56.,56.,73.94,.136},{66.,65.96,69.94,.119}
        };
        Rib(M,S,Hood,-.282,FColor(35,38,42,162));
        static constexpr FNode Return[]={
            {0.,79.8,70.68,.151},{7.46,80.4,78.,.135}
        };
        Rib(M,S,Return,-.274,FColor(31,34,39,145));
        static constexpr FNode Corner[]={
            {0.,90.,71.11,.124},{6.4,96.,69.48,.133}
        };
        Rib(M,S,Corner,-.277,FColor(39,42,46,153));
        // Painted sill folds over the separate lower air dam.
        M.Patch(7,Steps+1,[&](int J,int K){
            const double W=(S>0.?Steps-K:K)*Pitch;
            const double H=Bottom+3.41+.84*Ease((W-52.)/4.)+.84*Ease((W-67.)/14.);
            const double R[]={1.,.95,.8,.62,.29,.06,-.02},Dp[]={-.13,.14,.47,.62,.68,.44,-1.13};
            return Form(S*W,FMath::Lerp(Bottom,H,R[J]))+X*Dp[J];
        },FColor(34,38,41,168));
    }
    void SupraHardware(FMesh& M,FOpticalHardware& Optics,double S) const
    {
        // The lower edge continues past the six emitters as a long,
        // very thin blade. Neither the guide nor the bowls emit by day.
        static constexpr FNode DRL[]={
            {0.,30.42,54.29,.15},{1.,31.19,54.75,.51},{6.,36.,55.21,.66},
            {19.,49.,56.44,.63},{39.,68.21,58.12,.66},{44.,73.44,58.90,.69},
            {46.,75.05,59.39,.7},{47.,75.95,60.02,.68},
            {51.,77.44,63.86,.65},{54.,78.61,66.72,.44}
        };
        Rib(M,S,DRL,2.12,FColor(211,223,229,79));
        static constexpr FNode Bead[]={
            {0.,25.41,53.13,.11},{10.,35.,53.88,.16},{30.,55.,55.68,.18},
            {44.,69.,57.08,.19},{54.,78.8,58.6,.13}
        };
        Rib(Optics.Reflectors,S,Bead,2.46,Steel);

        // Lens column centres and stagger from two rows of independent
        // picks. A module leans under the clamshell, not over the DRL.
        for(int Row=0;Row<2;++Row) for(int Col=0;Col<3;++Col) {
            const double WC[]={56.92,64.19,71.42},HC[]={63.83,64.71,65.73};
            const auto Module=[&](double U,double V,double Dp){
                const double W=WC[Col]-.72*Row+2.83*U+.31*V;
                const double H=HC[Col]-3.79*Row+1.73*V+.296*U;
                return Form(S*W,H)-X*(Dp+1.44);
            };
            Optics.Reflectors.Patch(5,24,[&](int J,int K){
                const double A=K*S*UE_DOUBLE_PI/12.;
                const auto UV=ApertureRay(FMath::Cos(A),FMath::Sin(A),.331);
                const double Depth[]={3.15,2.0,1.87,2.27,3.37}, R[]={1.,.976,.893,.82,.708};
                return Module(UV.X*R[J],UV.Y*R[J],Depth[J]);
            },FColor(121,132,148,104),true);
            M.Patch(6,9,[&](int J,int K){
                const double U=S*(K/4.-1.),V=J/2.5-1.;
                return Module(.79*U,.8*V,2.48+.318*Sq(U)+.424*Sq(V));
            },FColor(87,101,114,75));
            M.Patch(3,9,[&](int J,int K){
                const double U=S*(K/4.-1.);
                return Module(.72*U,.35+.053*J-.21*Sq(U),2.42+.30*Sq(U));
            },FColor(164,181,188,113));
            // Two different facets of the prismatic bowl catch the
            // sky and the dark lower reflector under the clear cover.
            Optics.Reflectors.Patch(4,13,[&](int J,int K) {
                const double A=K*S*UE_DOUBLE_PI/6.,R=1.-J*.28;
                return Module(.32+.188*R*FMath::Cos(A),-.44+.15*R*FMath::Sin(A),2.32-.11*J);
            },FColor(219,225,233,93),true);
            M.Patch(3,9,[&](int J,int K) {
                const double V=S*(K/4.-1.);
                return Module(-.43-.15*Sq(V)+.058*J,.57*V,2.38+.14*Sq(V));
            },FColor(145,156,163,104));
        }
        // A90 center grille: short vertical joins span 18% of a row pitch.
        Diamond(M,S,Centre,9.25,2.24,4.38,.18);
        // The side intake mesh has shorter vertical joins than the center grille.
        Diamond(M,S,Duct,9.25,2.24,5.04,.13);
        Diamond(M,S,Curtain,2.34,1.06,1.85);
        static constexpr FNode Crossbar[]={
            {0.,34.46,44.44,.86},{8.,37.86,37.54,.87},{10.,39.32,35.81,.87},
            {13.,41.56,34.97,.77},{24.,52.,34.88,.68},{36.,64.45,34.99,.64}
        };
        Rib(M,S,Crossbar,3.71,FColor(74,78,82,145));
        // Blank behind the parking equipment on the shallow outer
        // shelf, inset ahead of the lattice rather than painted on it.
        const auto Insert=[&](double U,double V) {
            const double W=49.21+11.6*U-.53*V-.94*Sq(V)*U;
            return Form(S*W,39.57+4.4*V-.76*Sq(U)*V+.39*U)-X*(4.02+.21*Sq(U));
        };
        M.Patch(9,22,[&](int J,int K) {
            return Insert(S*(K/10.5-1.),J/4.-1.);
        },FColor(45,48,53,170));
        // The upper blank has its own molded hexagonal relief. Clip the
        // rails in the insert's coordinates before following its curvature.
        const auto Rail=[&](FVector2D A,FVector2D B) {
            const FVector2D D=B-A;
            double Low=0.,High=1.;
            const auto Clip=[&](double P,double Step) {
                constexpr double Extent=.965;
                if(FMath::Abs(Step)<1.e-6) return FMath::Abs(P)<=Extent;
                const double T0=(-Extent-P)/Step,T1=(Extent-P)/Step;
                Low=FMath::Max(Low,FMath::Min(T0,T1));
                High=FMath::Min(High,FMath::Max(T0,T1));
                return High>Low;
            };
            if(!Clip(A.X,D.X) || !Clip(A.Y,D.Y)) return;
            const FVector2D Across=FVector2D(-D.Y,D.X).GetSafeNormal()*.025;
            M.Patch(5,3,[&](int J,int K) {
                const FVector2D P=A+D*FMath::Lerp(Low,High,J/4.)+Across*(S*(K-1.));
                return Insert(P.X,P.Y)+X*(K==1?.22:.12);
            },FColor(25,28,31,146));
        };
        constexpr double PitchU=.60,PitchV=.66,Join=.044;
        for(int J=-4;J<=4;++J) for(int K=-3;K<=3;++K) {
            const FVector2D C(PitchU*(K+.5*(J&1)),PitchV*.5*J);
            const FVector2D L=C+FVector2D(-.5*PitchU,Join);
            const FVector2D R=C+FVector2D(.5*PitchU,Join);
            const FVector2D Tip=C+FVector2D(0.,.5*PitchV-Join);
            Rail(L,Tip);
            Rail(Tip,R);
            Rail(R,R-FVector2D(0.,2.*Join));
        }
        // Recessed parking transducers on the bumper cheeks.
        const FVector2D Pick[]={{22.82,38.37},{70.24,39.86},{86.92,45.13}};
        for(const auto& C:Pick){
            M.Patch(3,24,[&](int J,int K){
                const double A=K*S*UE_DOUBLE_PI/12.,R[]={.954,.884,.812};
                return Form(S*(C.X+R[J]*FMath::Cos(A)),C.Y+R[J]*FMath::Sin(A))+X*(J==1?.09:.168);
            },FColor(62,65,66,131),true);
        }
        static constexpr FNode Hood[]={
            {0.,0.,69.84,.136},{16.3,16.3,69.59,.135},{37.6,37.6,68.73,.138},
            {51.,51.,68.71,.129},{53.65,53.65,68.41,.11}
        };
        Rib(M,S,Hood,-.21,FColor(40,42,43,152));
        static constexpr FNode Corner[]={
            {0.,83.25,65.36,.181},{3.5,86.75,66.01,.181},{6.75,90.,66.33,.181}
        };
        Rib(M,S,Corner,-.276,FColor(40,42,43,152));
    }

    void Build(FMesh& M,FOpticalHardware& Optics,FColor Paint) const
    {
        for(double S:{-1.,1.}){
            Stamp(M,Paint,S);
            for(int Port=0;Port<PortCount;++Port) Well(M,Optics,Port,S,Paint);
            if(Id==2) FastbackHardware(M,Optics,S);
            else if(Id==1) ZedHardware(M,Optics,S);
            else SupraHardware(M,Optics,S);
        }
        if(Id!=0) return;
        SupraToyotaBadge(M,[&](double W,double H){return Form(W,64.4+H);},1.,13.3,6.5);
        // The centre lip and two winglets are one continuous folded
        // return. Its outer ends rise towards the exposed wheel.
        M.Patch(7,Steps*2+1,[&](int J,int K){
            const double Sy=(Steps-K)*Pitch,W=FMath::Abs(Sy);
            const double Lift=5.52-2.76*Ease((W-24.)/33.)+11.78*Ease((W-80.)/10.);
            const double Level[]={1.,.92,.61,.31,.04,-.04,-.02};
            const double Edge[]={-.23,.23,.56,.81,.81,.38,-.88};
            const double H=Bottom+Lift*Level[J];
            return Form(Sy,H)+X*Edge[J];
        },FColor(39,43,49,154));
    }
};
