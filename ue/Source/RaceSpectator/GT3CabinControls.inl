// The parts of a GT3 cabin that differ by maker: switch console and steering wheel; and the driver in it.
// Included inside the unnamed namespace of GT3Cockpit.cpp.

/** Which of the makers' cabins this is. Several can be true: a mesa is a crest, an ion is a flare. */
struct FCabinLook { bool bPorsche,bMesa,bIon,bCrest,bFlare,bRidge,bCoachCrest; };

/** Where the console has to fit, in car-local cm. */
struct FConsoleSite
{
    FVector W,H;            // wheel hub, hip point
    FVector Screen;         // centre of the display, its turn and half size
    FQuat ScreenQ;
    double WH,HT;
    double FloorZ,ToeX,DoorSide,Sign; // Sign: -1 when the driver sits at negative Y
};

/** The tilted switch panel on its tunnel. Apron = lower edge of the dashboard. */
void SwitchConsole(FShape& Cabin,const FCabinLook& Look,const FConsoleSite& Site,
    const TArray<FVector>& Apron,double& MinConsoleGap,double& MinConsoleDashGap)
{
    const bool bMesa=Look.bMesa, bIon=Look.bIon, bCrest=Look.bCrest, bFlare=Look.bFlare, bRidge=Look.bRidge, bCoachCrest=Look.bCoachCrest;
    const FVector W=Site.W, H=Site.H;
    const double WH=Site.WH, HT=Site.HT, FloorZ=Site.FloorZ, ToeX=Site.ToeX, DoorSide=Site.DoorSide;
    const auto DisplayAt=[&](double X,double Y,double Z){ return Site.Screen+Site.ScreenQ.RotateVector(FVector(X,Y,Z)); };
    const FColor DarkMetal(73,77,83,131);
    // Locate a single switch plane before building the tunnel. The loft stays
    // behind the panel face even at the rear edge of the upright consoles.
    const double TX=W.X;
    const FVector Bank(TX+(bCoachCrest?-.8:bMesa?4.2:bIon?4.8:bFlare?5.2:7.2), bIon?3.4:bFlare?2.5:bRidge?1.:0.,
        W.Z+(bCoachCrest?-14.3:bMesa?-9.6:bIon?-6.7:bFlare?-5.0:-6.5));
    const double PanelTilt=bCoachCrest?-.36:bMesa?-.69:bIon?-.81:bFlare?-.85:-.98;
    const FQuat Q(FVector::RightVector,PanelTilt);
    const double PanelLength=bMesa?12.7:bIon?11.8:bFlare?13.4:bRidge?12.1:15.8;
    const double PanelWidth=bCoachCrest?8.95:bMesa?8.5:bIon?8.25:bFlare?10.:8.9;
    const FVector Up=Q.GetUpVector();
    const auto OnPanel=[&](double Xv,double Yv,double Z){return Bank+Q.RotateVector(FVector(Xv,Yv,Z));};
    const double PX[]={H.X-12.,H.X+9.,TX-9.,TX+5.,TX+12.,TX+19.,TX+27.,TX+35.,TX+43.};
    const double PanelSpan=Q.GetForwardVector().X*PanelLength+1.55;
    TArray<double> Stops;
    Stops.Append(PX,UE_ARRAY_COUNT(PX));
    Stops.Add(Bank.X-PanelSpan);
    Stops.Add(Bank.X+PanelSpan);
    Stops.Sort();
    double Clearance=1000.;
    const int32 ClipCols=25;
    const double HW[]={5.8,6.5,7.5,8.4,8.8,9.1,9.4,10.3,11.3};
    const double DZ[]={-18.,-16.5,-14.2,-12.9,-10.9,-9.7,-8.1,-11.6,-16.2};
    TArray<FVector> Tunnel;
    for(double X : Stops)
    {
        int32 R=0;
        while(R<7 && X>PX[R+1]) ++R;
        const double Tm=FMath::Clamp((X-PX[R])/(PX[R+1]-PX[R]),0.,1.);
        for(int32 C=0;C<ClipCols;++C)
        {
            const double Angle=FMath::Lerp(-PI*.5,PI*.5,double(C)/(ClipCols-1));
            const double Y=FMath::Lerp(HW[R],HW[R+1],Tm)*FMath::Sin(Angle);
            const double Z=W.Z+FMath::Lerp(DZ[R],DZ[R+1],Tm)-(bFlare?2.3:bRidge?1.1:0.);
            FVector P(X,Y,FMath::Lerp(FloorZ+.4,Z,FMath::Pow(FMath::Max(0.,FMath::Cos(Angle)),bRidge?.19:.60)));
            if(FMath::Abs(P.X-Bank.X)<=PanelSpan+1.e-5)
            {
                const double D=FVector::DotProduct(P-Bank,Up);
                if(D>-.93) P.Z-= (D+.93)/Up.Z;
                Clearance=FMath::Min(Clearance,-.63-FVector::DotProduct(P-Bank,Up));
            }
            Tunnel.Add(P);
        }
    }
    MinConsoleGap=FMath::Min(MinConsoleGap,Clearance);
    Cabin.Skin(Tunnel,Stops.Num(),ClipCols,Carbon);
    // The AMG island's dark fitted cheeks connect its sloped hardware
    // panel to the raised tunnel instead of leaving a floating edge.
    if(bCoachCrest)
        for(double Side:{-1.,1.})
        {
            TArray<FVector> Island;
            for(double X : {-13.9,-11.6,-4.,4.,10.4,13.7})
            {
                const double T=1.-.15*FMath::Square(X/14.);
                Island.Add(OnPanel(X,Side*(PanelWidth-.46)*T,-.60));
                Island.Add(OnPanel(X,Side*(PanelWidth+.83)*T,-1.8));
                Island.Add(OnPanel(X,Side*(PanelWidth+1.23)*T,-4.8));
            }
            Cabin.Skin(Island,6,3,Carbon,Side<0.);
        }
    // A visible return under each inclined switch bank meets the actual loft.
    // Sample the tunnel at the nearest station/column on each side, leaving
    // the lower bay open for the loom and the driver's knees.
    if(!bCoachCrest)
        for(double Side:{-1.,1.})
        {
            TArray<FVector> Bracket;
            for(double R:{-.83,-.50,0.,.48,.83})
            {
                const FVector Edge=OnPanel(R*PanelLength,Side*(PanelWidth-.8),-.54);
                const double Station=FMath::Clamp(Edge.X+2.1,Stops[0],Stops.Last());
                int32 J=0;
                while(J+2<Stops.Num() && Station>Stops[J+1]) ++J;
                const int32 K=Side<0.?6:ClipCols-7;
                const double A0=(Station-Stops[J])/FMath::Max(.001,Stops[J+1]-Stops[J]);
                const FVector Mount=FMath::Lerp(Tunnel[J*ClipCols+K],Tunnel[(J+1)*ClipCols+K],A0);
                Bracket.Append({Edge,Edge-Up*.85,Mount+FVector(0,0,-.15)});
            }
            Cabin.Skin(Bracket,5,3,Carbon,Side<0.);
        }
    // Bolted frame, perimeter seal and family-specific switch hardware.
    Cabin.Enclosure(Bank,FVector(PanelLength,PanelWidth,.63),bCrest?3.1:1.42,.37,Carbon,Q);
    Cabin.Enclosure(OnPanel(.1,0,.645),FVector(PanelLength-.68,PanelWidth-.62,.12),bCrest?2.6:1.2,.075,DarkMetal,Q);
    Cabin.Enclosure(OnPanel(.1,0,.73),FVector(PanelLength-1.1,PanelWidth-.88,.13),bCrest?2.4:1.03,.09,FColor(32,35,38,248),Q);
    if(!bCoachCrest)
    {
        double Rearward=1000.;
        for(const FVector& Vertex : Apron)
            if(FMath::Abs(Vertex.Y-Bank.Y)<PanelWidth+2.8) Rearward=FMath::Min(Rearward,Vertex.X);
        // In plan view, the key face and the dashboard never overlap. This
        // also protects the lower switches from any apron tessellation.
        const double FaceForward=OnPanel(PanelLength,0,-.63).X;
        MinConsoleDashGap=FMath::Min(MinConsoleDashGap,Rearward-FaceForward);
    }
    for(double X : {-1.,1.})
    for(double Y : {-1.,1.})
    {
        const FVector P=OnPanel(X*(PanelLength-1.6),Y*(PanelWidth-1.40),.90);
        Cabin.Tube(P-Up*.11,P+Up*.12,.28,.25,Steel,10);
        Cabin.Tube(P+Up*.10,P+Up*.16,.13,.12,Black,6);
        if(X<0. || bCrest)
        {
            const FVector Mount=OnPanel(-PanelLength+1.4,Y*(PanelWidth-1.6),-.68);
            const FVector Anchor(Mount.X+3.,Y*4.6,FloorZ+.65);
            Cabin.Tube(Anchor,Mount,.68,.61,DarkMetal,12);
        }
    }
    auto Knob=[&](double X,double Y,double Radius,FColor Ink)
    {
        const auto P=OnPanel(X,Y,.89);
        Cabin.Tube(P-Up*.065,P+Up*.34,Radius,Radius,Metal,20);
        for(int32 J=0;J<=8;++J)
        {
            const double A0=(J-4.)*.59;
            const FVector Arc(FMath::Cos(A0),FMath::Sin(A0),0.);
            const FVector Tick=OnPanel(X,Y,1.25)+Q.RotateVector(Arc)*(Radius*.88);
            Cabin.Box(Tick,FVector(Radius*.086,.047,.043),J==4?Strap:Stitch,Q*FQuat(FVector::UpVector,A0));
        }
        Cabin.Tube(P+Up*.34,P+Up*1.11,Radius*.76,Radius*.70,Ink,20,2);
        Cabin.Box(OnPanel(X-.01,Y,2.033),FVector(Radius*.55,.16,.052),Stitch,Q);
    };
    // Colour 19 in the finish channel is a thin backlit legend.
    int32 Legend=0;
    auto Film=[&](FVector P,double Scale,bool Isolator=false)
    {
        const int32 Id=Isolator ? 3 : Legend++%16;
        const FColor Ink=Isolator ? FColor(255,236,211,19)
            : (Id==2 || Id==4) ? FColor(255,164,59,19)
            : bRidge ? (Id==5 || Id==7 ? FColor(65,227,115,19) : FColor(103,211,254,19))
            : bIon ? FColor(239,225,164,19)
            : bFlare ? FColor(166,203,255,19) : FColor(220,229,236,19);
        SwitchLegend(Cabin,P,Q,Id,Scale,Ink);
    };
    auto Key=[&](double X,double Y,double HX,double HY,FColor Ink,bool bInlay)
    {
        Cabin.Enclosure(OnPanel(X,Y,1.02),FVector(HX,HY,.19),.38,.095,Ink,Q);
        if(bInlay) Cabin.Enclosure(OnPanel(X,Y,1.185),FVector(HX-.18,HY-.18,.10),.24,.068,Black,Q);
        if(!bIon || !bInlay)
            Film(OnPanel(X,Y,bInlay?1.308:1.233),FMath::Min(HX,HY)*.84,!bInlay);
    };
    if(bCoachCrest)
    {
        // Paired adjusters, guarded master and a recessed six-key
        // tail. Positions follow the tapered transmission cover.
        for(double Side:{-1.,1.})
        {
            Knob(10.7,Side*3.32,1.51,Side>0?FColor(42,112,167,148):FColor(199,167,51,160));
            Knob(6.55,Side*3.32,1.24,Black);
            for(int32 J=0;J<3;++J) Key(-2.2-J*3.63,Side*2.18,1.29,1.57,Coating,true);
        }
        Knob(2.12,3.4,1.30,DarkMetal);
        Key(1.84,-2.,1.50,1.35,Strap,false);
        for(double X:{.69,3.02})
            Cabin.Tube(OnPanel(X,-3.5,1.),OnPanel(X,-3.5,3.14),.30,.30,Strap,12);
        Cabin.Tube(OnPanel(.69,-3.5,3.14),OnPanel(3.02,-3.5,3.14),.30,.30,Strap,12);
        Knob(-12.06,0.,1.09,Strap);
    }
    else if(bMesa)
    {
        // The photographed Mustang GT3 has a tall split switch bank
        // and yellow guards on its inboard tunnel. No street-car clock
        // or decorative vent bank across the passenger side.
        const FColor Guard(213,198,62,194);
        Cabin.Enclosure(OnPanel(2.,-3.3,.945),FVector(8.48,3.20,.10),.41,.063,Carbon,Q);
        for(int32 J=0;J<5;++J)
            for(int32 K=0;K<2;++K)
                Key(8.24-3.15*J,-4.8+3.0*K,1.28,1.21,Metal,true);
        for(int32 J=0;J<3;++J)
        {
            const double X=7.8-4.45*J;
            for(double Y:{2.1,5.05})
            {
                const FVector At=OnPanel(X,Y,.96);
                Cabin.Tube(At-Up*.15,At+Up*.34,.95,.87,DarkMetal,16);
                Cabin.Tube(At+Up*.30,At+Up*1.03,.69,.54,(J==1 && Y>3.)?Strap:Black,16,2);
                Cabin.Enclosure(OnPanel(X-1.3,Y,.95),FVector(.27,.92,.10),.10,.065,Guard,Q);
            }
        }
        Knob(-6.95,1.8,1.54,Guard);
        Knob(-6.95,5.35,1.22,Rubber);
        // Power module on the side of the transmission tunnel and
        // separately clamped harnesses. Leave the centre of the pan clear.
        const FVector Unit(H.X+50.,12.0,FloorZ+7.6);
        const FQuat SideFace(FVector::ForwardVector,-PI*.5);
        Cabin.Enclosure(Unit,FVector(9.45,6.70,1.71),1.16,.42,Carbon,SideFace);
        Cabin.Enclosure(Unit+FVector(0,1.60,0),FVector(8.87,6.04,.48),.8,.24,Coating,SideFace);
        for(double X:{-6.86,6.86})
        {
            // Feet span the clearance between the base casting and pan.
            const FVector Tab=Unit+FVector(X,.87,-7.06);
            Cabin.Enclosure(Tab,FVector(1.33,2.21,.62),.54,.23,DarkMetal);
            const FVector Bolt=Tab+FVector(0,1.71,.56);
            Cabin.Tube(Bolt,Bolt+FVector(0,0,.42),.38,.33,Metal,6);
            Cabin.Enclosure(Unit+FVector(X,-3.13,-.4),FVector(1.06,2.22,3.50),.48,.17,Coating);
        }
        for(int32 I=0;I<7;++I)
            Cabin.Enclosure(Unit+FVector(-7.85+2.61*I,2.17,0),FVector(.33,5.67,.19),.16,.11,Black,SideFace);
        for(double X:{-8.5,8.5})
            for(double Z:{-5.4,5.4})
            {
                const FVector Bolt=Unit+FVector(X,1.82,Z);
                Cabin.Tube(Bolt,Bolt+FVector(0,.56,0),.44,.39,Metal,6);
            }
        // Across the sill, offset the lines on the floor instead of
        // running them through the driver's shins or through the stay.
        for(int32 I=0;I<2;++I)
        {
            const double Y=16.+I*2.3;
            const FVector Plug=Unit+FVector(8.,.64,2.18-I*4.);
            const FVector Sock(H.X+75.1,Y+3.,FloorZ+9.8-I*5.);
            Cabin.Tube(Plug,Plug+FVector(3.0,0,0),1.45,1.14,Black,16);
            Cabin.Tube(Plug+FVector(2.3,0,0),Plug+FVector(2.84,0,0),1.23,1.23,
                I?FColor(34,89,162,150):Metal,16);
            RoutedHose(Cabin,{Plug+FVector(2.82,0,0),Plug+FVector(6.,.8,0),
                FVector(H.X+69.,Y+2.,Sock.Z),Sock},.59,Rubber);
            Cabin.Tube(Sock-FVector(.7,0,0),Sock+FVector(1.8,0,0),1.18,1.32,DarkMetal,16);
            const FVector Lead=Unit+FVector(-8.55,.55,1.4-I*3.);
            const FVector Rail(H.X+23.,Y,FloorZ+1.63);
            const FVector Lug(H.X+2.8,Y+5.,FloorZ+1.92);
            Cabin.Tube(Lead,Lead-FVector(2.4,0,0),1.34,1.19,Black,16);
            RoutedHose(Cabin,{Lead-FVector(2.2,0,0),Lead+FVector(-5.,.84,-1.1),
                FVector(H.X+32.,Y,FloorZ+1.8),Rail,Rail-FVector(9.,-.64,0.),Lug},.51,Rubber);
            Cabin.Enclosure(Rail-FVector(0,0,.35),FVector(.57,.92,1.12),.24,.16,DarkMetal);
            Cabin.Enclosure(Lug-FVector(0,0,.56),FVector(2.,1.05,1.2),.56,.28,Black);
            Cabin.Tube(Lug,Lug+FVector(0,0,1.32),.54,.47,Steel,8);
        }
    }
    else if(bIon)
    {
        // The EVO2 has individually bordered round switches; the
        // reference's red rectangular isolator breaks the pattern.
        const FColor Safety(216,207,47,184);
        for(int32 J=0;J<4;++J)
        for(int32 K=-1;K<=1;++K)
        {
            const double X=6.25-J*4.22,Y=K*4.39;
            if(K==1 && J==1) Key(X,Y,1.31,1.4,Strap,false);
            else
            {
                Key(X,Y,1.65,1.79,Safety,true);
                const FVector P=OnPanel(X,Y,1.31);
                Cabin.Tube(P-Up*.055,P+Up*.47,.97,.86,Coating,18);
                Film(P+Up*.493,.82);
            }
        }
        // EVO2: route a short coiled lead between stationary terminals
        // under the pod and behind the shift paddles. Do not connect
        // either end to the rotating face or across the LCD.
        const FVector Start=W+FVector(7.8,4.58,-3.57);
        const FVector End=DisplayAt(-1.65,WH-.7,-HT-1.93);
        Cabin.Tube(Start-FVector(0,1.59,0),Start,.74,.61,DarkMetal,14);
        Cabin.Tube(Start-FVector(0,.54,0),Start+FVector(0,.07,0),.64,.59,Metal,12);
        Cabin.Tube(End+FVector(0,0,1.66),End,.71,.58,Black,14);
        Cabin.Tube(End+FVector(0,0,.64),End-FVector(0,0,.06),.61,.53,Metal,12);
        TArray<FVector> Coil;
        const FVector Right=FVector::CrossProduct(End-Start,FVector::UpVector).GetSafeNormal();
        for(int32 I=0;I<=48;++I)
        {
            const double Faz=double(I)/48.;
            const double Turn=Faz*16.*PI;
            const double EnvelopeR=.64*FMath::Min(1.,Faz*(1.-Faz)*12.);
            Coil.Add(FMath::Lerp(Start,End,Faz)+Right*(EnvelopeR*FMath::Cos(Turn))+
                FVector(0,0,EnvelopeR*FMath::Sin(Turn)-2.73*FMath::Sin(PI*Faz)));
        }
        RoutedHose(Cabin,Coil,.124,Rubber);
        const FVector Vent=W+FVector(18.,18.-W.Y,-7.3);
        // Seat the face ahead of the sloped fairing. The old bore
        // exposed a horizontal strip of the cowl across the outlet.
        Cabin.Duct(Vent+FVector(3.,0,0),Vent-FVector(3.4,0,0),3.51,Carbon,Metal,Black);
        Cabin.Tube(Vent-FVector(1.46,0,0),Vent-FVector(1.63,0,0),2.69,2.69,Black,28);
        for(int32 V=-2;V<=2;++V)
        {
            const double Z=.94*V;
            Cabin.Enclosure(Vent+FVector(-2.47,0,Z),FVector(.48,FMath::Sqrt(2.72*2.72-Z*Z),.085),
                .12,.035,DarkMetal,FQuat(FVector::RightVector,.22));
        }
        Cabin.Enclosure(Vent-FVector(2.87,0,0),FVector(.27,.61,.22),.19,.07,Coating);
    }
    else if(bFlare)
    {
        // Porsche 992: nearly upright carbon panel with dark backlit keys
        // and a separate passenger-side round air duct.
        const FColor Backlit(75,108,166,177);
        for(int32 R=0;R<5;++R)
        for(int32 C=0;C<3;++C)
            Key(-3.8+3.45*R,-5.8+3.85*C,1.21,1.23,Backlit,true);
        Knob(-8.8,-3.,.94,Strap);
        Knob(8.5,6.0,1.28,FColor(189,154,45,156));
        // The real 992 has a fluted tube immediately to the right
        // of the binnacle as well as a low outlet beside the keypad.
        const FVector Inlet=DisplayAt(5.9,WH+5.9,-.65);
        const FVector Outlet=DisplayAt(-4.6,WH+5.9,-.65);
        const FVector Nozzle=(Outlet-Inlet).GetSafeNormal();
        Cabin.Duct(Inlet,Outlet,3.24,Coating,Rubber,Black);
        for(int32 I=0;I<15;++I)
        {
            const double T=.16+.049*I;
            const FVector P=FMath::Lerp(Inlet,Outlet,T);
            const double R=3.24*(.87+.135*T)+.08;
            Cabin.Tube(P-Nozzle*.04,P+Nozzle*.06,R-.12,R,DarkMetal,28,0);
            Cabin.Tube(P+Nozzle*.06,P+Nozzle*.16,R,R-.12,DarkMetal,28,0);
        }
        const FVector Duct=OnPanel(-5.5,8.5,.4)+FVector(0,3.,0);
        const FVector Mouth=Duct+FVector(-5.,3.2,0.);
        Cabin.Duct(Duct,Mouth,3.45,DarkMetal,Rubber,Black);
        const FVector Battery(ToeX-10.,-Site.Sign*(DoorSide-8.3),FloorZ+3.75);
        Cabin.Enclosure(Battery,FVector(7.,5.,3.45),.95,.42,Black);
        Cabin.Box(Battery+FVector(0,0,3.38),FVector(7.35,1.15,.38),Metal);
        for(double Side:{-1.,1.})
        {
            const FVector T=Battery+FVector(4.6,Side*3.05,3.51);
            Cabin.Tube(T,T+FVector(0,0,1.10),.91,.84,Side>0?Strap:Rubber);
            Cabin.Tube(T+FVector(0,0,.85),T+FVector(4.,Side*2.,.85),.31,.31,Rubber);
        }
    }
    else
    {
        // BMW: the flexible demister duct runs along the passenger
        // well below the electronics rail. A ribbed boot meets the vent.
        const FVector Air(W.X+18.,30.,W.Z-15.);
        const FVector Boot(H.X+18.,24.,FloorZ+4.55);
        Cabin.Enclosure(Boot-FVector(0,0,1.22),FVector(4.26,4.4,3.12),.87,.47,Carbon);
        const FVector SeatLip=Boot+FVector(0,0,1.83);
        Cabin.Tube(SeatLip,SeatLip+FVector(0,0,.37),3.95,3.78,DarkMetal,24);
        for(double X:{-3.36,3.36})
            for(double Y:{-3.43,3.43})
            {
                const FVector Stud=SeatLip+FVector(X,Y,0.);
                Cabin.Tube(Stud,Stud+FVector(0,0,.49),.42,.32,Steel,6);
            }
        RoutedHose(Cabin,{SeatLip,SeatLip+FVector(.90,.25,3.20),Boot+FVector(10.,1.9,7.7),
            Air-FVector(18.,.66,1.10),Air-FVector(7.,0,.1),Air},3.02,Rubber,28);
        Cabin.Tube(Air-FVector(3.22,0,0),Air+FVector(2.7,0,0),3.38,3.51,DarkMetal,20);
        for(double X:{1.58,2.54})
            Cabin.Tube(Air-FVector(X,0,0),Air-FVector(X-.38,0,0),3.49,3.49,Metal,20);
        // M4: compact four-column square keypad with a distinct lower switch panel.
        const FColor KeyBorder(103,108,116,188);
        for(int32 R=0;R<4;++R)
        for(int32 C=0;C<4;++C)
            Key(-1.4+3.12*R,-5.4+3.55*C,1.18,1.30,KeyBorder,true);
        Knob(-7.45,-4.5,1.04,Strap);
        Knob(-7.45,0.,1.04,Strap);
        Knob(-7.45,4.5,1.04,DarkMetal);
    }
}

FShape DriverTorso(const FQuat& Pitch)
{
    FShape Driver;
    Driver.Oval(FVector(-1,0,9.9),FVector(8.4,13,15.3),Cloth,Pitch);
    Driver.Oval(FVector(-4.0,0,17.5),FVector(7,14.5,8.0),Cloth,Pitch);
    Driver.Oval(FVector(-3.0,0,23.6),FVector(6.4,9.0,3.0),Rubber);
    Driver.Tube(FVector(-3.1,0,23),FVector(-3.1,0,30.4),4.7,4.4,Black);
    Driver.Oval(FVector(6.3,0,9.4),FVector(2.1,8.2,8.5),Seam,Pitch);
    for(double S : {-1.,1.})
    {
        Driver.Oval(FVector(-4.2,S*12.6,18.4),FVector(5.3,4.0,5.0),Cloth);
        Driver.Box(FVector(5.2,S*7.9,15.7),FVector(0.9,1.9,7.6),Strap,FQuat(FVector::ForwardVector,S*0.16)*Pitch);
        Driver.Box(FVector(6.7,S*5.9,6.2),FVector(0.85,1.7,4.8),Strap,FQuat(FVector::ForwardVector,S*0.35)*Pitch);
        Driver.Box(FVector(6.85,S*7.8,16),FVector(.49,1.6,1.02),Metal,Pitch);
        Driver.Box(FVector(7.1,S*4.4,3.5),FVector(.58,3.8,1.60),Strap,FQuat(FVector::ForwardVector,S*0.12));
    }
    Driver.Box(FVector(8.2,0,4.6),FVector(1.45,2.3,2.0),Metal);
    Driver.Box(FVector(9.8,0,4.6),FVector(.42,1.0,.9),Strap);
    return Driver;
}

/** Shell: the colour of the helmet, used again on the sleeves. */
FShape Helmet(int32 Car,FColor& Shell)
{
    const FColor Livery[]={FColor(222,224,222,109),FColor(233,186,52,103),FColor(195,56,57,110),
        FColor(59,122,189,112),FColor(71,166,146,114),FColor(224,109,50,107)};
    FShape Head;
    // Helmet in the car's own paint (immersion idea 6): shell = livery body, chin bar = accent.
    // The vertex alpha keeps the old helmet table's value. -SimAppNoRoster keeps the old 6 colours.
    const FColor OldShell=Livery[Car%UE_ARRAY_COUNT(Livery)];
    const RaceRoster::FLivery& Paint=RaceRoster::LiveryOf(Car);
    const bool bPaint=RaceRoster::Enabled();
    Shell=bPaint ? FColor(Paint.Body.R,Paint.Body.G,Paint.Body.B,OldShell.A) : OldShell;
    const FColor Chin=bPaint ? FColor(Paint.Accent.R,Paint.Accent.G,Paint.Accent.B,OldShell.A) : OldShell;
    Head.Oval(FVector::ZeroVector,FVector(11.4,9.7,11.6),Shell,FQuat::Identity,24,40);
    // Tucked neck roll, lower skirt and a two-stage brow seal. All
    // helmet fittings stay inside the existing swept head envelope.
    Head.Oval(FVector(0.,0.,-.04),FVector(11.51,9.79,11.66),Rubber,FQuat::Identity,4,36,-PI,PI,2.26,2.43);
    Head.Oval(FVector(.11,0.,.08),FVector(11.54,9.82,11.72),GloveTop,FQuat::Identity,2,36,-PI,PI,.75,.79);
    Head.Oval(FVector(.11,0.,.08),FVector(11.54,9.82,11.72),Carbon,FQuat::Identity,2,36,-PI,PI,.79,.85);
    // Rounded full-face visor and separate tucked chin bar, both follow the head.
    Head.Oval(FVector(0.28,0,0.14),FVector(11.63,9.81,11.74),Visor,FQuat::Identity,6,16,-1.08,1.08,1.05,1.80);
    Head.Oval(FVector(0.25,0,0.12),FVector(11.78,9.90,11.81),Black,FQuat::Identity,2,16,-1.11,1.11,1.00,1.065);
    Head.Oval(FVector(6.6,0,-5.25),FVector(4.10,7.6,3.60),Chin,FQuat::Identity,7,14);
    Head.Enclosure(FVector(10.38,0,-5.1),FVector(.45,3.25,.94),.38,.21,Carbon);
    for(double Z:{-5.48,-4.88})
        Head.Enclosure(FVector(10.81,0.,Z),FVector(.22,2.78,.13),.16,.085,Black);
    for(double S : {-1.,1.})
    {
        Head.Oval(FVector(4.7,S*8.55,1.1),FVector(2.1,1.2,2.1),Black);
        Head.Oval(FVector(4.7,S*9.58,1.1),FVector(1.49,.50,1.49),Coating);
        Head.Tube(FVector(4.7,S*9.95,1.1),FVector(4.7,S*10.19,1.1),.78,.74,Metal,16);
        Head.Tube(FVector(4.7,S*10.12,1.1),FVector(4.7,S*10.24,1.1),.32,.32,Black,6);
        Head.Tube(FVector(-2.,S*9.17,-3.),FVector(-2.,S*9.71,-3.),.97,.77,Steel,16);
        Head.Tube(FVector(-2.,S*9.63,-3.),FVector(-2.,S*9.88,-3.),.52,.52,Coating,12);
    }
    return Head;
}

/** The rim with its switches. The two shift paddles are moving parts of their own. */
void AppendPorscheWheelButtons(FShape& Rim,double S,const FColor* Colors)
{
            const FColor Blue(62,126,215,175), Violet(177,108,204,184), Green(65,164,117,179);
            const FColor ButtonsLeft[]={Blue,Green,Coating,Strap,Colors[2],Violet};
            const FColor ButtonsRight[]={Strap,Blue,Coating,Colors[2],Blue,Violet};
            const FVector2D Keys[]={{9.49,4.86},{7.96,4.41},{6.48,3.85},
                {6.28,1.47},{6.28,-.11},{6.31,-1.69}};
            for(int32 B=0;B<UE_ARRAY_COUNT(Keys);++B)
            {
                const FVector At(-2.26+.075*Keys[B].Y,S*Keys[B].X,Keys[B].Y);
                Rim.Tube(At+FVector(.11,0,0),At-FVector(.42,0,0),.72,.68,Black,16);
                Rim.Tube(At-FVector(.40,0,0),At-FVector(.64,0,0),.54,.48,
                    S<0?ButtonsLeft[B]:ButtonsRight[B],16,2);
            }
            for(int32 Row=0;Row<2;++Row)
            {
                const FVector P(-2.26+.075*(Row?-2.69:1.75),S*(Row?3.35:3.61),Row?-2.69:1.75);
                const FColor Ink=Row?(S>0?Blue:Colors[2]):(S>0?Green:Strap);
                Rim.Tube(P+FVector(.05,0,0),P-FVector(.34,0,0),1.59,1.52,Ink,24);
                Rim.Tube(P-FVector(.31,0,0),P-FVector(.96,0,0),1.25,1.15,Rubber,20,2);
                const FQuat Tilt(FVector::ForwardVector,(Row?-.57:.26)*S);
                Rim.Enclosure(P-FVector(1.07,0,0),FVector(.33,.26,1.14),.20,.09,Coating,Tilt);
                Rim.Box(P-FVector(1.41,0,0)+Tilt.RotateVector(FVector(0,0,.80)),FVector(.044,.08,.22),Stitch,Tilt);
            }
}

FShape SteeringWheel(const FCabinLook& Look,UStaticMeshComponent* Seat,UMaterialInterface* Mat,TWeakObjectPtr<UProceduralMeshComponent>* Paddles,double PairForward=0.,FShape* PaddleFit=nullptr,TArray<FIntPoint>* AddedRimRanges=nullptr)
{
    const bool bPorsche=Look.bPorsche, bMesa=Look.bMesa, bIon=Look.bIon, bCrest=Look.bCrest, bFlare=Look.bFlare, bRidge=Look.bRidge;
    const FColor DarkMetal(73,77,83,131);
    FShape Rim;
    auto YZ=[&](double Y,double Z){return FVector(0.32*Z,Y,Z);};
    // The 992, M4 and EVO2 have open-top wheels. Keep the grip line
    // and the paddle hinge frame, but shape the lower return per family.
    if(bIon || bRidge || bPorsche)
    {
        TArray<FVector> Path;
        constexpr int32 Spans=40, Sides=14;
        for(int32 I=0;I<=Spans;++I)
        {
            const double Start=bPorsche?.88:.945;
            const double Angle=FMath::Lerp(Start,2.*PI-Start,double(I)/Spans);
            const double Y=FMath::Sin(Angle),Z=FMath::Cos(Angle);
            const double Power=bRidge?.56:bPorsche?.48:.74;
            Path.Add(YZ(12.28*FMath::Sign(Y)*FMath::Pow(FMath::Abs(Y),Power),
                (bPorsche?8.52:8.76)*FMath::Sign(Z)*FMath::Pow(FMath::Abs(Z),Power)));
        }
        TArray<FVector> Hoop;
        for(int32 I=0;I<=Spans;++I)
        {
            const FVector Along=(Path[FMath::Min(I+1,Spans)]-Path[FMath::Max(I-1,0)]).GetSafeNormal();
            const FVector Across=FVector::CrossProduct(ColumnAxis,Along).GetSafeNormal();
            const double Wrap=FMath::SmoothStep(7.,11.5,FMath::Abs(Path[I].Y));
            for(int32 J=0;J<=Sides;++J)
            {
                const double T0=2.*PI*J/Sides;
                Hoop.Add(Path[I]+Across*FMath::Sin(T0)*(1.12+.27*Wrap)
                    +ColumnAxis*FMath::Cos(T0)*(1.26+.30*Wrap));
            }
        }
        Rim.Skin(Hoop,Spans+1,Sides+1,bIon?Glove:Rubber);
        for(double S:{-1.,1.})
        {
            const FVector Tip=Path[S<0.?Spans:0];
            Rim.Oval(Tip,FVector(1.36,1.22,1.10),bIon?Glove:Rubber);
            Rim.Tube(Tip,YZ(S*8.45,bPorsche?5.48:4.47),1.30,1.16,Carbon,12);
            if(bPorsche) Rim.Tube(YZ(S*10.47,-6.78),FVector(-1.89,S*6.22,-4.25),1.21,1.16,Carbon,14);
            if(bRidge) Rim.Tube(YZ(S*11.48,-4.75),FVector(-1.90,S*7.9,-3.12),1.07,1.16,Carbon,14);
        }
    }
    if(bCrest)
    {
        for(double Side:{-1.,1.})
        {
            // Open sculpted rim, straight through both finger zones.
            // The cross sections run from thumb recess to palm stop.
            TArray<FVector> Grip;
            for(double Z:{-6.1,-5.6,-4.8,-3.6,-2.,0.,1.7,3.4,4.65,5.22,5.57})
            {
                const double End=FMath::Pow(FMath::Abs(Z+.25)/5.87,4.);
                const double Radius=(bMesa?1.50:1.35)+.31*FMath::Square(Z/5.9)-.57*End;
                for(int32 K=0;K<=16;++K)
                {
                    const double Theta=K*PI/8.;
                    Grip.Add(YZ(Side*(12.18-1.55*End),Z)
                        +FVector(Radius*1.17*FMath::Cos(Theta),Radius*FMath::Sin(Theta),0.));
                }
            }
            Rim.Skin(Grip,11,17,Rubber);
            const FVector Thumb=YZ(Side*10.9,5.22);
            Rim.Tube(Thumb,Thumb+FVector(-.63,0,.82),.99,.79,
                Side>0?FColor(42,96,177,151):FColor(193,158,59,148),18);
            Rim.Oval(YZ(Side*10.9,-5.78),FVector(1.28,1.17,.79),Rubber);
        }
    }
    // A formed face with family-specific shoulders and centre waist.
    const double FaceY[]={-10.5,-8.55,-6.35,-3.6,0.,3.6,6.35,8.55,10.5};
    const double CrestTop[]={5.0,4.6,3.7,2.6,2.55,2.6,3.7,4.6,5.0};
    const double CrestLow[]={-4.5,-4.85,-3.3,-2.6,-2.5,-2.6,-3.3,-4.85,-4.5};
    const double FlareTop[]={5.95,6.1,4.55,3.8,3.65,3.8,4.55,6.1,5.95};
    const double FlareLow[]={-.5,-1.8,-5.2,-6.6,-6.9,-6.6,-5.2,-1.8,-.5};
    const double RidgeTop[]={5.2,5.95,3.7,2.5,2.4,2.5,3.7,5.95,5.2};
    const double RidgeLow[]={-2.15,-2.9,-4.0,-5.6,-6.5,-5.6,-4.0,-2.9,-2.15};
    const double IonTop[]={4.45,5.36,3.65,1.87,1.88,1.87,3.65,5.36,4.45};
    const double IonLow[]={-.89,-1.26,-1.72,-3.45,-6.83,-3.45,-1.72,-1.26,-.89};
    const double PonyTop[]={4.86,4.59,3.21,2.67,2.47,2.67,3.21,4.59,4.86};
    const double PonyLow[]={-2.43,-3.23,-2.95,-3.28,-4.16,-3.28,-2.95,-3.23,-2.43};
    const double* T=bMesa?PonyTop:bIon?IonTop:bFlare?FlareTop:bRidge?RidgeTop:CrestTop;
    const double* Bottom=bMesa?PonyLow:bIon?IonLow:bFlare?FlareLow:bRidge?RidgeLow:CrestLow;
    TArray<FVector> FrontFace,BackFace;
    for(int32 J=0;J<9;++J)
    for(double Z:{Bottom[J],T[J]})
    {
        const double X=-2.26+.075*Z;
        FrontFace.Add(FVector(X,FaceY[J],Z));
        BackFace.Add(FVector(X+.60,FaceY[J],Z));
    }
    Rim.Skin(FrontFace,9,2,bRidge?Coating:Carbon,true);
    Rim.Skin(BackFace,9,2,DarkMetal);
    for(int32 J=0;J<9;++J)
    for(int32 Edge:{0,1})
    {
        const int32 I=J*2+Edge, Next=J<8?I+2:(Edge==0?I+1:I-1);
        const FVector EdgeStart=FrontFace[I]+FVector(.22,0,0), EdgeEnd=FrontFace[Next]+FVector(.22,0,0);
        Rim.Tube(EdgeStart,EdgeEnd,.31,.31,bIon?FColor(208,195,39,202):Carbon,8);
    }
    // The closed rims meet the hub through two separate spokes.
    if(bCrest)
    {
        for(double S:{-1.,1.})
        {
            Rim.Tube(FVector(-.15,S*8.0,-2.8),YZ(S*10.9,-5.2),1.4,1.32,Carbon,12);
            Rim.Tube(FVector(-.15,S*8.4,1.7),YZ(S*10.9,4.8),1.4,1.54,Carbon,12);
            Rim.Tube(YZ(S*10.9,4.8),YZ(S*10.85,5.7),1.31,1.24,Rubber,12);
        }
    }
    Rim.Tube(-ColumnAxis*1.47,ColumnAxis*2.,bIon?2.25:3.11,bIon?2.25:3.11,Coating,20);
    if(!bIon)
    {
        Rim.Tube(FVector(-2.22,0,0),FVector(-2.77,0,0),bCrest?2.12:1.48,bCrest?2.03:1.38,DarkMetal,22);
        Rim.Tube(FVector(-2.77,0,0),FVector(-2.93,0,0),bCrest?1.83:1.12,bCrest?1.83:1.12,Coating,20,2);
    }
    for(double S : {-1.,1.})
    {
        // Hinge belongs to the wheel; blade and its markings are a separate moving part.
        const int32 Side=S>0 ? 1 : 0;
        const FVector Pivot=PaddleHinge(Side);
        Rim.Tube(Pivot-FVector(0,0,1.30),Pivot+FVector(0,0,1.30),.62,.62,Metal,12);
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        if(PairForward>0.)
        {
            const int32 AddedBegin=Rim.I.Num();
            const FVector Adjusted=Pivot+FVector(PairForward,-S,0);
            Rim.Tube(Adjusted-FVector(0,0,1.30),Adjusted+FVector(0,0,1.30),.62,.62,Metal,12);
            for(double Z:{-1.30,1.30})Rim.Tube(Pivot+FVector(0,0,Z),Adjusted+FVector(0,0,Z),.30,.30,Metal,12);
            if(AddedRimRanges)AddedRimRanges->Add(FIntPoint(AddedBegin,Rim.I.Num()));
        }
#endif
        FShape Blade;
        Blade.Enclosure(FVector(3.24,S*8.80,2.21)-Pivot,FVector(.49,2.45,3.25),.56,.23,DarkMetal,
            FQuat(FVector::ForwardVector,-S*.23));
        Blade.Tube(FVector(0,0,0),FVector(0,S*2.4,-.35),.55,.62,Metal,12);
        Blade.Box(FVector(2.68,S*8.77,3.92)-Pivot,FVector(.085,.90,.22),Steel);
        if(S>0) Blade.Box(FVector(2.68,S*8.77,3.92)-Pivot,FVector(.088,.22,.85),Steel);
        if(PaddleFit)PaddleFit[Side]=Blade;
        Paddles[Side]=Blade.Create(Seat,Mat);
        const FColor Colors[]={Strap,FColor(62,142,192,176),FColor(222,182,65,174),FColor(98,182,118,175)};
        if(bRidge || bIon)
        {
            // The BMW wheel has six switches per shoulder and three
            // large rotary controls. The Italian wheel has two wings of
            // four, yellow surrounds, twin lower switches and three dials.
            const FColor Yellow(227,202,42,202),Blue(48,142,216,182),Green(117,188,47,201);
            auto Dial=[&](double Y,double Z,double R,FColor Line)
            {
                const FVector At(-2.26+.075*Z,Y,Z);
                Rim.Tube(At+FVector(.1,0,0),At-FVector(.23,0,0),R,R,Line,22);
                for(int32 I=-4;I<=4;++I)
                {
                    const FQuat Orientation(FVector::ForwardVector,I*.58);
                    const FVector Marker=At+Orientation.RotateVector(FVector(-.254,0,R*.907));
                    Rim.Box(Marker,FVector(.035,.043,.081),I==0?Stitch:Black,Orientation);
                }
                Rim.Tube(At-FVector(.21,0,0),At-FVector(.87,0,0),R*.83,R*.78,Rubber,20,2);
                const FQuat Rot(FVector::ForwardVector,.46*FMath::Sign(Y));
                Rim.Enclosure(At-FVector(1.,0,0),FVector(.25,.32,R*.66),.18,.11,Coating,Rot);
                Rim.Box(At-FVector(1.24,0,0)+Rot.RotateVector(FVector(0,0,R*.41)),
                    FVector(.041,.10,R*.24),Line,Rot);
            };
            auto Button=[&](double Y,double Z,FColor Dye)
            {
                const FVector At(-2.26+.075*Z,S*Y,Z);
                Rim.Tube(At+FVector(.12,0,0),At-FVector(.31,0,0),.70,.67,bIon?Yellow:Dye,12);
                Rim.Tube(At-FVector(.28,0,0),At-FVector(.54,0,0),.53,.47,Black,12,2);
                Rim.Box(At-FVector(.55,0,0),FVector(.044,.22,.072),Dye);
            };
            if(bRidge)
            {
                Button(9.44,4.39,Blue); Button(7.94,3.72,Blue);
                Button(6.43,3.05,Yellow); Button(6.59,1.44,Yellow);
                Button(6.77,-.17,Strap); Button(6.98,-1.75,Strap);
                Dial(S*3.22,.71,1.55,S<0.?Strap:Blue);
                if(S>0.) Dial(0.,-3.90,1.51,Green);
            }
            else
            {
                Button(7.18,3.26,Yellow); Button(7.55,1.78,S<0.?Green:Strap);
                Button(7.85,.24,Yellow); Button(9.48,.09,S<0.?Yellow:Blue);
                Button(1.01,-4.43,FColor(222,125,35,190));
                Dial(S*3.88,-1.39,1.23,S<0.?Green:FColor(231,145,29,194));
                if(S>0.) Dial(0.,-.20,1.34,Yellow);
            }
            continue;
        }
        if(bPorsche)
        {
            AppendPorscheWheelButtons(Rim,S,Colors);
            continue;
        }
        // The front-engine GT3s use individual, collared push switches.
        for(int32 B=0;B<3;++B)
        {
            const FVector At(-2.22,S*(4.84+B*1.48),1.48-B*1.42);
            Rim.Tube(At+FVector(.34,0,0),At,.60,.60,bMesa?Colors[2]:Black,16);
            Rim.Tube(At,At-FVector(.34,0,0),.47,.44,bMesa?Black:Colors[B],16,2);
        }
        const FVector KnobAt(-2.38,S*4.45,-1.67);
        Rim.Tube(KnobAt+FVector(.18,0,0),KnobAt-FVector(.24,0,0),1.18,1.18,bMesa?Colors[2]:Metal,20);
        Rim.Tube(KnobAt-FVector(.21,0,0),KnobAt-FVector(.96,0,0),.82,.74,Rubber,16,2);
        Rim.Box(KnobAt-FVector(1.,0,0),FVector(.07,.53,.11),Steel);
    }
    return Rim;
}
