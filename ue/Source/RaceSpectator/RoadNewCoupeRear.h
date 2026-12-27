// Tail of the two cars of RoadNewCoupeArt.h.
// Included inside RoadArt, right after RoadNewCoupeArt.h.
#pragma once

void FNewCoach::RearFascia()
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
