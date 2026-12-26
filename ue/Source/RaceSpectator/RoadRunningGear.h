// Included inside RoadArt. Both coachbuilders use the same physical hub;
// front/rear sizes follow assets/vehicles/road_*.spec.json. Disc diameters,
// offsets and forging sections are visual estimates, not simulation inputs.
#pragma once

struct FRoadAxle
{
    int32 Id;
    bool Front;
    double Side, Radius, Half, Bead, Disc;
    FVector Axis;

    FRoadAxle(int32 Family,bool bFront,double Sign)
        :Id(Family),Front(bFront),Side(Sign),Axis(Y*Sign)
    {
        const FShape& D=Id<3?Carspec[Id]:NewDimensions[Id-3];
        Radius=Front?D.FrontR:D.RearR;
        Half=Id==4?(Front?11.75:13.25):Id==3?(Front?13.75:14.25):(Front?12.75:13.75);
        Bead=Id==4||(Id==3&&!Front)?25.4:24.13;
        constexpr double Rotor[][2]={{17.4,17.25},{17.8,17.5},{19.5,17.75},{19.,18.5},{17.5,16.5}};
        Disc=Rotor[Id][Front?0:1];
    }

    static FVector Radial(double T){return X*FMath::Cos(T)+Z*FMath::Sin(T);}

    // One continuous open annulus; Ring() seals both end faces and would
    // turn a wheel barrel into a solid saucer in front of the brake rotor.
    void Revolve(FMesh& M,std::initializer_list<FVector2D> Steps,FColor Colour,int Sides=56) const
    {
        M.Patch(int32(Steps.size()),Sides,[&](int J,int K){
            const auto& P=Steps.begin()[J];
            return Axis*P.X+P.Y*Radial(Side*2.*UE_DOUBLE_PI*K/Sides);
        },Colour,true);
    }
    void RubberShell(FMesh& M) const
    {
        const double W=Half,R=Radius,B=Bead;
        const FVector2D Profile[]={{-W+1.,B-.35},{-W,B+1.4},{-W,R-3.},{-W+1.,R-1.},{-W+2.5,R},
            {-6.,R},{-5.8,R-.55},{-5.1,R-.55},{-4.9,R},{-.45,R},{-.35,R-.55},{.35,R-.55},
            {.45,R},{4.9,R},{5.1,R-.55},{5.8,R-.55},{6.,R},{W-2.5,R},{W-1.,R-1.},
            {W-.26,R-2.18},{W,R-3.},{W-.17,B+2.46},{W-.08,B+1.48},{W-.4,B+.72},{W-1.,B-.37}};
        M.Skin(UE_ARRAY_COUNT(Profile),64,[&](int J,double T){
            return Radial(T)*Profile[J].Y+Y*Profile[J].X;
        },Rubber,false,true);
        // Raised rim protector and the fine parting line on the sidewall.
        // Both are within the tyre envelope, not an overprinted side disc.
        Revolve(M,{{W-.31,B+.94},{W-.015,B+1.18},{W-.081,B+1.64}},FColor(41,42,44,221));
        Revolve(M,{{W-.08,R-3.6},{W-.012,R-3.42},{W-.042,R-3.29}},FColor(48,48,50,214));
    }

    void Rotor(FMesh& M) const
    {
        const double D=Half-8.26;
        M.Ring(Axis*(D-.36),10.97,.53,Hide,32);
        Revolve(M,{{D-.97,10.12},{D-.97,Disc-.2},{D-.73,Disc},
                   {D+.41,Disc},{D+.52,Disc-.26},{D+.52,10.56}},FColor(127,129,128,129),48);
        Revolve(M,{{D+.54,10.86},{D+1.16,9.1},{Half-3.95,6.4}},FColor(63,68,73,119),32);
        Revolve(M,{{D+.524,Disc-.88},{D+.526,Disc-.58}},FColor(94,96,97,125),48);
        if(Id>=3)
            for(int I=0;I<18;++I) for(int K=0;K<3;++K)
            {
                const double A=I*UE_DOUBLE_PI/9.+K*.063;
                const FVector P=Axis*(D+.537)+Radial(A)*(Disc-1.56-K*1.54);
                M.Line(P-X*.19,P+X*.19,Axis,.38,Inlet);
            }
    }

    FMesh BrakeCaliper() const
    {
        // Never attach these to the rolling wheel. Two jaws straddle
        // the rotor faces, with a cast bridge just outside the swept ring.
        FMesh M;
        const double D=Half-8.26,Angle=Front?2.92:.235;
        const FColor Finish=Id==2?FColor(56,59,61,108):
            Id==3?FColor(141,26,27,90):FColor(154,29,29,97);
        const auto Jaw=[&](double T,double V,double Offset){
            const double Elbow=1.68*Sq(Sq(T));
            const double R=FMath::Lerp(Disc-5.39+Elbow,Disc+1.26-.37*Elbow,V);
            return Radial(Angle+T*(Front?.525:.447))*R + Axis*(D+Offset);
        };
        for(const double S:{-1.,1.})
        {
            M.Skin(17,12,[&](int J,double A){
                const double T=J/8.-1., Width=(1.-.35*Sq(Sq(T)));
                const double Depth=1.35+(S>0.?.75:.34)+.89*Width*FMesh::Round(FMath::Cos(A),.43);
                return Jaw(T,.5+.5*FMesh::Round(FMath::Sin(A),.48),S*Depth);
            },Finish);
        }
        M.Patch(6,17,[&](int J,int K){
            const double T=K/8.-1.;
            return Jaw(.91*T,1.,-1.77+.761*J);
        },Finish);
        for(double T:{-.64,.64})
        {
            const FVector P=Jaw(T,.41,2.86);
            M.Rod(P-.4*Axis,P+.19*Axis,.56,Black,8);
            M.Rod(P+.17*Axis,P+.23*Axis,.31,Steel,6);
        }
        return M;
    }

    // Vary rake, section and bevel along the forging. In the old wheel
    // every spoke was a constant-radius rod with a visible joint halfway.
    void Spokes(FMesh& M,FColor Finish) const
    {
        const int N=Id==1?9:Id==3?10:5;
        const FColor Face=Id==0?FColor(137,146,154,121):Id==3?FColor(171,176,180,126):Finish;
        for(int K=0;K<N;++K)
        {
            const double T=2.*UE_DOUBLE_PI*K/N;
            const FVector Out=Radial(T),Cross=Radial(T+.5*UE_DOUBLE_PI);
            const auto Forge=[&](double Start,double End,double Offset0,double Offset1,
                                 double W0,double W1,double Bow){
                const auto Point=[&](double U,double V,double Z0){
                    const double R=FMath::Lerp(Start,End,U);
                    const double Taper=FMath::Lerp(W0,W1,U)*(1.-.16*FMath::Sin(U*UE_DOUBLE_PI));
                    const double Lean=FMath::Lerp(Offset0,Offset1,U)+Bow*4.*U*(1.-U);
                    const double Curl=Ease((R-5.)/(Bead-7.));
                    const double H=Half-2.06+1.31*Curl-.54*Bell((R-11.)/4.6);
                    return Out*R+Cross*(Lean+V*Taper)+Axis*(H+Z0);
                };
                M.Skin(7,8,[&](int J,double A){
                    return Point(J/6.,FMesh::Round(FMath::Cos(A),.37),
                        -.79+.81*FMesh::Round(FMath::Sin(A),.41));
                },Finish);
                if(Id==0||Id==3) M.Patch(3,7,[&](int J,int I){
                    return Point(I/6.,(J-1)*.59,.035-.057*Sq(J-1));
                },Face);
            };
            if(Id==1) Forge(4.91,Bead-1.12,-.72,2.29,1.85,1.26,-.88);
            else if(Id==0||Id==2)
                for(double S:{-1.,1.})
                    Forge(4.98,Bead-1.49,S*(Id==0?1.41:1.69),S*(Id==0?3.77:4.71),
                          Id==0?1.46:1.57,Id==0?.99:1.34,S*(Id==0?.13:-.49));
            else
            {
                const double Fork=Id==4?8.61:12.42;
                Forge(4.97,Fork+.63,0.,.0,Id==4?2.3:1.39,Id==4?1.99:1.14,0.);
                for(double S:{-1.,1.})
                    Forge(Fork-.52,Bead-1.34,S*(Id==4?.91:.43),S*(Id==4?4.56:1.96),
                          Id==4?1.36:.89,Id==4?1.09:.76,Id==4?-.54*S:-.19*S);
            }
        }
    }
    FMesh RollingMesh() const
    {
        const FColor Rim=Id==0?FColor(63,69,76,124):Id==1?FColor(91,94,98,120):
            Id==2?FColor(60,63,68,125):Id==3?FColor(112,117,121,117):FColor(53,55,59,114);
        FMesh M;
        RubberShell(M);
        const double W=Half,B=Bead;
        Revolve(M,{{-W+1.1,B+.02},{-W+.62,B-1.26},{-W+1.28,B-1.61},
                   {W-5.86,B-1.94},{W-3.91,B-2.08}},FColor(37,40,45,127));
        Revolve(M,{{W-3.91,B-2.08},{W-1.9,B-2.06},{W-.76,B-1.69},
                   {W-.36,B-.57},{W-.51,B+.18},{W-.83,B+.37},{W-1.19,B+.39}},Rim);
        Rotor(M);
        Spokes(M,Rim);
        const FVector Hub=Axis*(W-2.98);
        M.Ring(Hub,6.78,1.43,Rim,28);
        M.Ring(Hub+Axis*1.42,3.24,.19,Steel,24);
        M.Ring(Hub+Axis*1.6,2.93,.19,Black,24);
        if(Id==0)
        {
            // Approximate Toyota centre mark, seated on the existing black cap.
            const FVector Mark=Hub+Axis*1.80;
            constexpr int Segments=32;
            const int32 First=M.P.Num();
            M.Vertex(Mark,Axis,Black);
            for(int J=0;J<Segments;++J) {
                const double A=2.*UE_DOUBLE_PI*J/Segments;
                M.Vertex(Mark+X*(2.93*FMath::Cos(A))+Z*(2.93*FMath::Sin(A)),Axis,Black);
            }
            for(int J=0;J<Segments;++J) {
                const int32 A=First+1+J, Next=First+1+(J+1)%Segments;
                if(Side>0.) M.Tri(First,Next,A); else M.Tri(First,A,Next);
            }
            const auto Oval=[&](double CX,double RX,double RZ) {
                for(int J=0;J<Segments;++J) {
                    const double A=2.*UE_DOUBLE_PI*J/Segments, B=2.*UE_DOUBLE_PI*(J+1)/Segments;
                    M.Line(Mark+Axis*.025+X*(CX+RX*FMath::Cos(A))+Z*(RZ*FMath::Sin(A)),
                           Mark+Axis*.025+X*(CX+RX*FMath::Cos(B))+Z*(RZ*FMath::Sin(B)),Axis,.21,Steel);
                }
            };
            Oval(0.,2.15,1.55);
            Oval(0.,.72,1.50);
            Oval(0.,1.48,.72);
        }
        for(int K=0;K<5;++K)
        {
            const FVector Stud=Hub+Radial((K+.5)*2.*UE_DOUBLE_PI/5.)*4.93;
            M.Ring(Stud+Axis*1.41,1.21,.09,Inlet,10);
            M.Ring(Stud+Axis*1.58,.8,.34,Id==4?Hide:Steel,6);
        }
        return M;
    }
};
