// Original, opaque trackside fittings. All vertices are resolved once
// from track coordinates and share the existing facility mesh.
void PaintGround(FBatch& Ink,const FTrackGeometry& Track,double S0,double S1,double T0,double T1)
{
    const FVector P=Track.ToUe(S0,T0,.013), Q=Track.ToUe(S1,T0,.013);
    const FVector R=Track.ToUe(S1,T1,.013), W=Track.ToUe(S0,T1,.013);
    // The survey runs +S forward, +T left. Do not light paint from below.
    if(FVector::CrossProduct(Q-P,W-P).Z>0.) Ink.Quad(P,Q,R,W);
    else Ink.Quad(P,W,R,Q);
}

void PaintStartingGrid(FBatch* Batch,const FTrackGeometry& Track,const FSimFrame& Initial)
{
    // The grid follows the recorded trajectory in GT/road and is centred
    // in Formula. Never bake a second guess at the simulator's slots.
    for(uint32 Slot=0;Slot<Initial.CarCount && Slot<SimMaxCars;++Slot)
    {
        const double Centre=Initial.Status[Slot].s;
        const double T=Initial.Status[Slot].t;
        if(!FMath::IsFinite(Centre) || !FMath::IsFinite(T)) continue;
        PaintGround(Batch[Stripe],Track,Centre+2.78,Centre+2.905,T-1.37,T+1.37);
        for(double Side:{-1.,1.})
        {
            const double Edge=T+Side*1.31;
            PaintGround(Batch[Stripe],Track,Centre+1.72,Centre+2.78,Edge-.06,Edge+.06);
            PaintGround(Batch[Stripe],Track,Centre-2.71,Centre-2.13,Edge-.06,Edge+.06);
        }
        PaintGround(Batch[Cream],Track,Centre+1.12,Centre+1.22,T-.54,T+.54);
    }
}

void TimingTruss(const FFixture& G,FBatch* B,double Right,double Left)
{
    G.Box(B[Steel],-.52,.52,Right-.28,Left+.28,6.39,6.67);
    G.Box(B[Steel],-.51,.51,Right-.29,Left+.29,5.72,5.85);
    for(double X:{-.46,.46})
    {
        constexpr int32 Cells=16;
        for(int32 I=0;I<Cells;++I)
        {
            const double Y0=FMath::Lerp(Right,Left,double(I)/Cells);
            const double Y1=FMath::Lerp(Right,Left,double(I+1)/Cells);
            Beam(B[ServiceAlloy],G.Point(X,Y0,I%2?6.4:5.82),G.Point(X,Y1,I%2?5.82:6.4),3.7);
        }
        G.Box(B[FrameLight],X-.047,X+.047,Right-.20,Left+.20,5.77,5.90);
    }
    // The five signal clusters remain independently controlled.
    for(int32 I=0;I<5;++I)
    {
        const double Y=(I-2)*.92;
        G.Box(B[Steel],-.73,.73,Y-.40,Y+.40,5.78,5.84);
        for(double Side:{-1.,1.})
        {
            const double Edge=Y+Side*.36;
            G.Box(B[Steel],-.65,.65,Edge-.032,Edge+.032,5.32,5.80);
        }
    }
    for(double Y:{Right,Left})
    {
        for(double H:{.40,2.80,5.40}) G.Box(B[ServiceAlloy],-.355,.355,Y-.30,Y+.30,H,H+.085);
        G.Box(B[FrameLight],-.312,-.261,Y-.33,Y-.26,.23,5.82);
        G.Box(B[FrameLight], .261, .312,Y-.33,Y-.26,.23,5.82);
        G.Box(B[Steel],-.44,.44,Y-.44,Y+.44,.215,.30);
    }
}

template<class FMap> void AoyamaGraphic(FBatch* B,FMap Point)
{
    // Sloped monoline wordmark, plus Aoyama's two-colour timing chevrons.
    // Each face is readable from its own side rather than mirrored.
    auto Stroke=[&](int32 Ink,double X,double U,double V,double U1,double V1,double Radius=.078)
    {
        const double A=U+.145*V, C=U1+.145*V1;
        const double Length=FMath::Sqrt(FMath::Square(C-A)+FMath::Square(V1-V));
        const double L=Radius*(V1-V)/Length, H=Radius*(A-C)/Length;
        auto P=[&](double Y,double Z){return Point(X+Y,Z);};
        B[Ink].Quad(P(A-L,V-H),P(C-L,V1-H),P(C+L,V1+H),P(A+L,V+H));
    };
    for(int32 I=0;I<10;++I)
    {
        const double X=-4.82+I*.99+(I>=6?.47:0.)-(I==7?.225:I>=8?.366:0.);
        auto Line=[&](double A,double Y,double C,double Z){ Stroke(Stripe,X,A,Y,C,Z); };
        auto Loop=[&]()
        {
            Line(.00,.15,.00,.78); Line(-.02,.73,.14,.89);
            Line(.09,.875,.62,.875); Line(.57,.89,.73,.73);
            Line(.73,.18,.73,.78); Line(.73,.22,.58,.054);
            Line(.63,.069,.08,.069); Line(.13,.053,-.018,.20);
        };
        switch(I)
        {
            case 0: case 3: case 5:
                Line(0,.020,.339,.91); Line(.433,.91,.76,.020);
                Line(.27,.86,.50,.86); Line(.16,.319,.61,.319); break;
            case 1: Loop(); break;
            case 2: Line(.0,.91,.394,.40); Line(.368,.40,.761,.91); Line(.38,.46,.38,.018); break;
            case 4: Line(0,.018,0,.91); Line(.75,.018,.75,.91);
                Line(.01,.89,.412,.33); Line(.35,.33,.75,.89); break;
            case 6: Line(.0,.018,.0,.941); Line(0,.873,.58,.873);
                Line(.539,.89,.716,.735); Line(.692,.769,.692,.565); Line(.719,.602,.54,.44);
                Line(.58,.452,.0,.452); Line(.368,.483,.732,.018); break;
            case 7: Line(.34,.01,.34,.946); break;
            case 8: Line(-.12,.01,-.12,.93); Line(-.118,.91,.61,.036);
                Line(.607,.015,.607,.94); break;
            case 9:
                Line(-.08,.15,-.08,.78); Line(-.10,.73,.06,.89); Line(.01,.875,.60,.875);
                Line(.60,.18,.60,.49); Line(.60,.22,.45,.054);
                Line(.50,.069,.0,.069); Line(.05,.053,-.098,.20); Line(.29,.469,.675,.469); break;
        }
    }
    for(double X:{-6.74,-6.28,-5.82})
        Stroke(X<-6.6?Orange:Trim,X,.0,.05,.38,.888,.145);
    for(int32 I=0;I<3;++I)
        for(int32 J=0;J<4;++J)
            if((I+J)%2==0) Stroke(Stripe,5.68+.25*J,.0,.133+I*.224,.20,.133+I*.224,.102);
}

void GantryBrand(const FFixture& G,FBatch* B)
{
    G.Box(B[Steel],-.63,.63,-7.4,7.4,6.60,8.22);
    for(double D:{-1.,1.})
    {
        const double Face=D*.70;
        G.Box(B[CanopyInk],Face-.08,Face+.08,-7.36,7.36,6.65,8.19);
        G.Box(B[ServiceAlloy],Face-.09,Face+.09,-7.38,7.38,8.16,8.23);
        G.Box(B[Trim],Face-.09,Face+.09,-7.38,7.38,6.65,6.73);
        AoyamaGraphic(B,[&](double Y,double Z){return G.Point(D*.805,D*Y,6.974+Z);});
    }
}

void BayWorkstation(const FFixture& F,FBatch* B,double Jamb,int32 Team,int32 Bay)
{
    // Crew and jacks need the central passage, not the old stacks at
    // x=+/-3 m. Put lockers on the far wall, service drops on the columns.
    for(double Side:{-1.,1.})
    {
        const double End=Side*(Jamb+.64);
        F.Box(B[Steel],End-.33,End+.33,-.13,.04,.025,2.17);
        F.Box(B[Side<0?ServiceRed:Shutter],End-.293,End+.293,-.17,-.125,.17,2.03);
        F.Box(B[ServiceAlloy],End-.20,End+.20,-.184,-.168,.96,1.02);
        F.Box(B[Stripe],End-.151,End+.151,-.185,-.17,1.64,1.77);
        F.Box(B[RoofMetal],End-.345,End+.345,-.15,.02,.02,.174);
        const double X=Side*3.52;
        F.Box(B[Steel],X-.86,X+.86,8.85,9.49,.042,1.21);
        F.Box(B[Team],X-.79,X+.79,8.80,8.88,.20,1.13);
        for(int32 Row=0;Row<4;++Row)
            F.Box(B[ServiceAlloy],X-.68,X+.68,8.77,8.82,.33+.21*Row,.37+.21*Row);
        F.Box(B[ServiceAlloy],X-.89,X+.89,8.79,9.48,1.20,1.255);
        F.Box(B[Team],X-.88,X+.88,9.41,9.47,1.36,1.64);
        F.Box(B[FrameLight],X-.052,X+.052,.55,9.56,2.992,3.14);
        F.Box(B[Stripe],X-.060,X+.060,.37,8.69,.035,.039);
    }
    for(double Y:{1.21,4.33,7.49})
    {
        F.Box(B[Steel],-Jamb,Jamb,Y-.11,Y+.11,3.,3.14);
        for(double X:{-2.04,2.04}) F.Box(B[TubeLight],X-1.58,X+1.58,Y-.087,Y+.087,2.953,3.01);
    }
    // Recessed counter, media feeds and tool racks. No floor obstacles.
    F.Box(B[Steel],-2.33,2.33,9.02,9.57,.035,1.02);
    F.Box(B[ServiceAlloy],-2.41,2.41,8.941,9.55,1.02,1.14);
    for(int32 Monitor=0;Monitor<3;++Monitor)
    {
        const double X=(Monitor-1)*1.31;
        F.Box(B[Steel],X-.54,X+.54,9.28,9.49,1.35,1.97);
        F.Box(B[DeepGlass],X-.48,X+.48,9.25,9.29,1.41,1.91);
        for(int32 Row=0; Row<3; ++Row)
            F.Box(B[Row==0?Team:ServiceAlloy],X-.39,X-.02+.09*((Bay+Row+Monitor)%5),
                  9.231,9.251,1.497+Row*.130,1.552+Row*.13);
    }
    for(double X:{-3.2,3.2})
    {
        F.Box(B[Steel],X-1.08,X+1.08,-.66,-.50,3.77,3.86);
        F.Box(B[TubeLight],X-1.01,X+1.01,-.635,-.516,3.735,3.78);
    }
}

bool AddRecessFinish(UProceduralMeshComponent* Mesh,const FBatch& B,int32 Slot,UMaterialInterface* Material)
{
    // Existing opaque, two-sided vertex finish has a calibrated sky-return
    // term. Reuse that response only for roof/indoor surfaces: no global
    // exposure change, extra point lights or realtime reflection captures.
    if(Slot==Pad || Slot==Concrete || Slot==Steel || Slot==SeatLight || Slot==SeatBlue ||
       Slot==CrowdDark || Slot==CrowdLight || Slot==Skin || Slot>=Lit0) return false;
    FColor Paint=Colors[Slot].ToFColor(false);
    Paint.A=Slot==TubeLight ? 19 : (Slot==Glass || Slot==DeepGlass ? 86 : 206);
    TArray<FColor> Tint; Tint.Init(Paint,B.Vertices.Num());
    // Use the finish's own two-sided shading, not coincident back faces.
    TArray<int32> Faces;
    Faces.Reserve(B.Indices.Num()/2);
    for(int32 K=0;K<B.Vertices.Num();K+=4) Faces.Append({K,K+2,K+1,K,K+3,K+2});
    Mesh->CreateMeshSection(Slot,B.Vertices,Faces,B.Normals,{},Tint,{},false);
    Mesh->SetMaterial(Slot,Material);
    return true;
}
