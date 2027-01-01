// Mesh pieces of a GT3 cabin: shapes, hoses, dashboard rails, switch legends, sleeves and the rear of the cabin.
// Included inside the unnamed namespace of GT3Cockpit.cpp.

// CPU copy is enabled only for the single greenhouse mesh per vehicle.
// All coordinates are in the same pre-wheelbase-scale mesh space.
struct FCabinEnvelope
{
    struct FTriangle { FVector A,B,C; double X0,X1,Y0,Y1; };
    TArray<FTriangle> Surface;
    explicit FCabinEnvelope(const UStaticMesh* Shell)
    {
        if(!Shell || !Shell->bAllowCPUAccess || !Shell->GetRenderData() ||
            Shell->GetRenderData()->LODResources.IsEmpty()) return;
        const auto& L=Shell->GetRenderData()->LODResources[0];
        const auto& V=L.VertexBuffers.PositionVertexBuffer;
        const FIndexArrayView I=L.IndexBuffer.GetArrayView();
        if(!I.Num() || !V.GetNumVertices()) return;
        for(int32 K=0;K+2<I.Num();K+=3)
        {
            const FVector A(V.VertexPosition(I[K])), B(V.VertexPosition(I[K+1])), C(V.VertexPosition(I[K+2]));
            const double Det=(B.X-A.X)*(C.Y-A.Y)-(B.Y-A.Y)*(C.X-A.X);
            if(FMath::Abs(Det)<.0001) continue;
            Surface.Add({A,B,C,FMath::Min3(A.X,B.X,C.X),FMath::Max3(A.X,B.X,C.X),
                FMath::Min3(A.Y,B.Y,C.Y),FMath::Max3(A.Y,B.Y,C.Y)});
        }
    }
    double Height(double X,double Y) const
    {
        double Z=-1000.;
        for(const auto& T:Surface)
        {
            if(X<T.X0-.001 || X>T.X1+.001 || Y<T.Y0-.001 || Y>T.Y1+.001) continue;
            const FVector U=T.B-T.A, V=T.C-T.A;
            const double D=U.X*V.Y-U.Y*V.X;
            const double M=((X-T.A.X)*V.Y-(Y-T.A.Y)*V.X)/D;
            const double N=(U.X*(Y-T.A.Y)-U.Y*(X-T.A.X))/D;
            if(M>=-.0001 && N>=-.0001 && M+N<=1.0001) Z=FMath::Max(Z,T.A.Z+M*U.Z+N*V.Z);
        }
        return Z;
    }
    void Fit(FVector& P,double Margin=2.2) const
    {
        const double Z=Height(P.X,P.Y);
        if(Z>-500.) P.Z=FMath::Min(P.Z,Z-Margin);
    }
};
// A full-size helmet and its entire permitted replay movement fit
// below the actual shell. All distances are in mesh centimetres.
constexpr double HeadStand=34., HeadRadius=12.65, RoofAir=3.25;
constexpr double HeadForeMin=-2.60, HeadForeMax=3.20, HeadSideMax=3.40, HeadHeave=.58;
struct FShape
{
    TArray<FVector> P, N;
    TArray<int32> I;
    TArray<FVector2D> UV;
    TArray<FLinearColor> C;
    void Point(FVector V,FVector Normal,FColor Color)
    {
        auto L=FLinearColor::FromSRGBColor(Color);
        L.A=Color.A/255.f;
        P.Add(V); N.Add(Normal);
        // Orthogonal centimetre UVs on formed parts. The dashboard and door skins
        // are smooth continuous surfaces; the display's UVs are set separately.
        if(FMath::Abs(Normal.Z)>.68) UV.Add(FVector2D(V.X,V.Y));
        else if(FMath::Abs(Normal.Y)>.68) UV.Add(FVector2D(V.X,V.Z));
        else UV.Add(FVector2D(V.Y,V.Z));
        C.Add(L);
    }
    void Face(int32 A,int32 B,int32 D)
    {
        // PMC uses the same front-face winding as the built-in UE box.
        if (FVector::DotProduct(FVector::CrossProduct(P[B]-P[A],P[D]-P[A]),N[A]+N[B]+N[D])>0)
            Swap(B,D);
        I.Append({A,B,D});
    }
    void Box(FVector Mid,FVector Half,FColor Color,FQuat Q=FQuat::Identity)
    {
        const FVector Dir[]={FVector::ForwardVector,FVector::RightVector,FVector::UpVector};
        for(int32 A=0;A<3;++A)
        for(double S : {-1.,1.})
        {
            const int32 U=(A+1)%3,V=(A+2)%3;
            const FVector B=Dir[A]*S*Half[A], D=Dir[U]*Half[U], E=Dir[V]*Half[V];
            const int32 J=P.Num();
            for (FVector F : {B-D-E,B+D-E,B+D+E,B-D+E})
                Point(Mid+Q.RotateVector(F),Q.RotateVector(Dir[A]*S),Color);
            Face(J,J+1,J+2); Face(J,J+2,J+3);
        }
    }
    // Bevelled enclosure made from three octagonal rings; edges catch light without boxy masses.
    void Enclosure(FVector Mid,FVector Half,double Corner,double Bevel,FColor Color,FQuat Q=FQuat::Identity)
    {
        auto Ring=[&](double Inset,double Z)
        {
            const double X=Half.X-Inset,Y=Half.Y-Inset;
            const double K=FMath::Min(Corner, FMath::Min(X,Y)*.75);
            return TArray<FVector>{{-X+K,-Y,Z},{X-K,-Y,Z},{X,-Y+K,Z},{X,Y-K,Z},
                {X-K,Y,Z},{-X+K,Y,Z},{-X,Y-K,Z},{-X,-Y+K,Z}};
        };
        const TArray<FVector> Bottom=Ring(Bevel*.72,-Half.Z), Lower=Ring(0,-Half.Z+Bevel),
            Upper=Ring(0,Half.Z-Bevel), Top=Ring(Bevel*.72,Half.Z);
        auto Wall=[&](const TArray<FVector>& A,const TArray<FVector>& B)
        {
            for(int32 I0=0;I0<8;++I0)
            {
                const int32 I1=(I0+1)%8;
                const FVector Normal=Q.RotateVector(FVector::CrossProduct(A[I1]-A[I0],B[I0]-A[I0]).GetSafeNormal());
                const int32 X=P.Num();
                for(FVector V : {A[I0],A[I1],B[I1],B[I0]}) Point(Mid+Q.RotateVector(V),Normal,Color);
                Face(X,X+1,X+2); Face(X,X+2,X+3);
            }
        };
        Wall(Bottom,Lower); Wall(Lower,Upper); Wall(Upper,Top);
        for(int32 Side : {-1,1})
        {
            const int32 J=P.Num();
            const auto& R=Side>0 ? Top : Bottom;
            for(FVector V:R) Point(Mid+Q.RotateVector(V),Q.RotateVector(FVector(0,0,Side)),Color);
            for(int32 K=1;K<7;++K) Face(J,J+K,J+K+1);
        }
    }
    // A single curved skin, sampled across its section, with shared normals.
    void Skin(const TArray<FVector>& Grid,int32 Rows,int32 Cols,FColor Color,bool Flip=false)
    {
        check(Grid.Num()==Rows*Cols);
        const int32 Start=P.Num();
        for(int32 R=0;R<Rows;++R)
        for(int32 C0=0;C0<Cols;++C0)
        {
            const FVector A=Grid[FMath::Min(R+1,Rows-1)*Cols+C0]-
                Grid[FMath::Max(R-1,0)*Cols+C0];
            const FVector B=Grid[R*Cols+FMath::Min(C0+1,Cols-1)]-
                Grid[R*Cols+FMath::Max(C0-1,0)];
            Point(Grid[R*Cols+C0],FVector::CrossProduct(A,B).GetSafeNormal()*(Flip?-1.:1.),Color);
            if(R && C0)
            {
                const int32 J=Start+R*Cols+C0;
                Face(J,J-1,J-Cols-1); Face(J,J-Cols-1,J-Cols);
            }
        }
    }
    void Glass(FVector Center,FQuat Q,double HalfWidth,double HalfHeight)
    {
        const FVector Normal=Q.RotateVector(-FVector::ForwardVector);
        const int32 J=P.Num();
        for(int32 Y=0;Y<2;++Y)
        for(int32 X=0;X<2;++X)
        {
            Point(Center+Q.RotateVector(FVector(-3.64,HalfWidth*(X==0 ? -1 : 1),
                HalfHeight*(Y==0 ? 1 : -1))),Normal,FColor::White);
            UV.Last()=FVector2D(X,Y);
        }
        Face(J,J+1,J+3); Face(J,J+3,J+2);
    }
    void Oval(FVector Mid,FVector Radii,FColor Color,FQuat Q=FQuat::Identity,
              int32 Ny=8,int32 Nx=14,double A0=0.,double A1=2.*PI,double B0=0.,double B1=PI)
    {
        const int32 J=P.Num();
        for(int32 Y=0;Y<=Ny;++Y)
        for(int32 X=0;X<=Nx;++X)
        {
            const double A=FMath::Lerp(A0,A1,double(X)/Nx);
            const double B=FMath::Lerp(B0,B1,double(Y)/Ny);
            const FVector V(FMath::Cos(A)*FMath::Sin(B),FMath::Sin(A)*FMath::Sin(B),FMath::Cos(B));
            const FVector G(V.X/Radii.X,V.Y/Radii.Y,V.Z/Radii.Z);
            Point(Mid+Q.RotateVector(V*Radii),Q.RotateVector(G.GetSafeNormal()),Color);
            if(X && Y)
            {
                const int32 K=J+Y*(Nx+1)+X;
                Face(K,K-1,K-Nx-2); Face(K,K-Nx-2,K-Nx-1);
            }
        }
    }
    void Tube(FVector A,FVector B,double R0,double R1,FColor Color,int32 Sides=10,int32 CapMask=3)
    {
        const FQuat Q=FRotationMatrix::MakeFromX(B-A).ToQuat();
        const int32 J=P.Num();
        for(int32 V=0;V<2;++V)
        for(int32 U=0;U<Sides;++U)
        {
            const double Angle=U*2.*PI/Sides;
            const FVector Nrm=Q.RotateVector(FVector(0,FMath::Cos(Angle),FMath::Sin(Angle)));
            Point((V ? B : A)+Nrm*(V ? R1 : R0),Nrm,Color);
        }
        for(int32 U=0;U<Sides;++U)
        {
            const int32 V=(U+1)%Sides;
            Face(J+U,J+V,J+U+Sides); Face(J+V,J+V+Sides,J+U+Sides);
        }
        // Flat caps have axial normals and are emitted only on exposed ends.
        // Two fitted parts sharing the same end plane must not both cap it.
        for(int32 End=0;End<2;++End)
        {
            if(!(CapMask&(1<<End))) continue;
            const FVector Normal=Q.RotateVector(FVector(End?1.:-1.,0.,0.));
            const int32 Hub=P.Num();
            Point(End?B:A,Normal,Color);
            for(int32 U=0;U<Sides;++U)
            {
                const FVector RimPoint=P[J+Sides*End+U];
                Point(RimPoint,Normal,Color);
            }
            for(int32 U=0;U<Sides;++U)
                Face(Hub,Hub+U+1,Hub+(U+1)%Sides+1);
        }
    }
    // Open duct wall, recessed bore and a radiused rim without coplanar disk faces.
    void Duct(FVector Base,FVector End,double Radius,FColor Housing,FColor Lip,FColor Bore)
    {
        const FVector Axis=(End-Base).GetSafeNormal();
        const FQuat Frame=FRotationMatrix::MakeFromX(Axis).ToQuat();
        constexpr int32 Sectors=28;
        const auto Wall=[&](FVector From,FVector To,double R0,double R1,FColor Ink,bool Inside)
        {
            const int32 J=P.Num();
            for(int32 Ring=0;Ring<2;++Ring)
                for(int32 K=0;K<Sectors;++K)
                {
                    const double Angle=K*2.*PI/Sectors;
                    const FVector Radial=Frame.RotateVector(FVector(0,FMath::Cos(Angle),FMath::Sin(Angle)));
                    Point((Ring?To:From)+Radial*(Ring?R1:R0),Inside?-Radial:Radial,Ink);
                }
            for(int32 K=0;K<Sectors;++K)
            {
                const int32 M=(K+1)%Sectors;
                Face(J+K,J+M,J+M+Sectors);
                Face(J+K,J+M+Sectors,J+K+Sectors);
            }
        };
        Wall(Base,End-Axis*.34,Radius*.87,Radius,Housing,false);
        Wall(End-Axis*.34,End,Radius,Radius*.95,Lip,false);
        Wall(End,End-Axis*.18,Radius*.95,Radius*.80,Lip,true);
        Wall(End-Axis*.18,Base,Radius*.80,Radius*.57,Bore,true);
        Tube(Base-Axis*.2,Base,Radius*.59,Radius*.59,Bore,20);
    }
    UProceduralMeshComponent* Create(UStaticMeshComponent* Parent,UMaterialInterface* Material)
    {
        auto* Owner=Parent->GetOwner();
        auto* Comp=NewObject<UProceduralMeshComponent>(Owner);
        Owner->AddInstanceComponent(Comp);
        Comp->SetupAttachment(Parent);
        Comp->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        Comp->SetGenerateOverlapEvents(false);
        Comp->SetCastShadow(false);
        Comp->SetMaterial(0,Material);
        Comp->RegisterComponent();
        Comp->CreateMeshSection_LinearColor(0,P,I,N,UV,C,{},false,false);
        return Comp;
    }
};

const FColor Carbon(34,37,41,215), Coating(51,55,59,200), Metal(92,99,108,120), Steel(126,136,146,115);
const FColor Rubber(30,28,31,231), Black(21,23,26,155), SeatShell(37,39,44,240);
const FColor Cloth(53,60,70,240), Seam(82,91,102,240), Glove(47,50,55,240), GloveTop(201,203,202,219);
const FColor Strap(170,36,28,207), Stitch(224,192,165,228), Visor(38,61,75,57);
const FVector ColumnAxis=FVector(1.,0.,-0.32).GetSafeNormal();

// Continuous loom or flexible hose between real sockets. Transport
// the previous section around each bend to avoid flips on verticals.
void RoutedHose(FShape& Shape,const TArray<FVector>& Points,double Radius,FColor Jacket,int32 Ribs=0)
{
    const int32 Sides=Ribs?18:8;
    const int32 Segments=Points.Num()-1;
    const int32 Rows=Ribs?Ribs*4:Segments*4;
    const int32 Base=Shape.P.Num();
    auto Path=[&](double Fraction)
    {
        const double Param=FMath::Clamp(Fraction,0.,1.)*Segments;
        const int32 I=FMath::Min(Segments-1,FMath::FloorToInt(Param));
        const FVector A=Points[I], B=Points[I+1];
        const FVector DA=(B-Points[FMath::Max(I-1,0)])*.5;
        const FVector DB=(Points[FMath::Min(I+2,Segments)]-A)*.5;
        return FMath::CubicInterp(A,DA,B,DB,Param-I);
    };
    FVector Axis=FVector::RightVector;
    for(int32 I=0;I<=Rows;++I)
    {
        const double T=double(I)/Rows;
        const FVector Middle=Path(T);
        const FVector Along=(Path(T+.001)-Path(T-.001)).GetSafeNormal();
        Axis=FVector::VectorPlaneProject(Axis,Along).GetSafeNormal();
        if(Axis.IsNearlyZero()) Axis=FRotationMatrix::MakeFromX(Along).GetUnitAxis(EAxis::Y);
        const FVector Cross=FVector::CrossProduct(Axis,Along);
        const double Fold=Ribs?FMath::Sin(I*PI*.5):0.;
        const double R=Radius*(1.+.07*Fold);
        for(int32 J=0;J<=Sides;++J)
        {
            const double Angle=2.*PI*J/Sides;
            const FVector Normal=Axis*FMath::Cos(Angle)+Cross*FMath::Sin(Angle);
            Shape.Point(Middle+Normal*R,Normal,Fold>.90?Coating:Jacket);
            if(!I || !J) continue;
            const int32 K=Base+I*(Sides+1)+J;
            Shape.Face(K,K-1,K-Sides-2); Shape.Face(K,K-Sides-2,K-Sides-1);
        }
    }
}

// Crest / 2020 GT3 reference. Build the driver's cell in local cm.
// The compact display lives under a single uninterrupted flocked
// eyelid. All attachments use the live hub and measured screen, not
// the world-space actor origin or the centre of the windscreen.
FVector CrestScuttle(const FVector& Hub,const FVector& Screen,double T,double Y)
{
    const double D=FMath::Abs(Y-Screen.Y);
    const double Arch=FMath::Sqrt(FMath::Max(0.,1.-FMath::Square(D/17.5)));
    const double Corner=FMath::Square(Y/58.);
    const double X=Hub.X+18.7+1.6*Corner+T*(22.-4.6*Corner)+Arch*3.35;
    const double Z=Hub.Z+2.5+1.3*FMath::Sin(T*PI)-8.25*T*T-3.5*Corner
        +Arch*(Screen.Z-Hub.Z+5.8)*(1.-T*T);
    return FVector(X,Y,Z);
}

void CrestElectrics(FShape& Cell,const FVector& W)
{
    // Inset breaker, single ribbed air nozzle, then a separate
    // horizontal row of tip switches above the sloping switch island.
    const FQuat Face(FVector::RightVector,-PI*.5);
    const FVector Plate=W+FVector(18.65,2.0-W.Y,-1.7);
    Cell.Enclosure(Plate,FVector(3.88,12.5,.74),2.8,.35,Coating,Face);
    Cell.Enclosure(Plate-FVector(.76,0,0),FVector(3.46,12.02,.18),2.58,.12,Carbon,Face);
    const FVector Cutoff=Plate+FVector(-1.17,-3.1,.11);
    Cell.Enclosure(Cutoff,FVector(1.63,1.22,.33),.22,.15,Black,Face);
    Cell.Enclosure(Cutoff-FVector(.38,0,0),FVector(1.12,.56,.33),.18,.12,Strap,Face);
    const FVector Vent=Plate+FVector(-.52,7.21,-.36);
    const FVector Axis=FVector(-1.,-.19,-.15).GetSafeNormal();
    const FVector Out=Vent+Axis*6.3;
    Cell.Duct(Vent,Out,3.49,Metal,Steel,Black);
    for(int32 Ring=0;Ring<12;++Ring)
    {
        const double T=.075+.065*Ring;
        const FVector P=FMath::Lerp(Vent,Out,T);
        const double R=3.49*(.87+.14*T)+.07;
        Cell.Tube(P-Axis*.05,P+Axis*.04,R-.11,R,Steel,28,0);
        Cell.Tube(P+Axis*.04,P+Axis*.15,R,R-.11,Steel,28,0);
    }
    Cell.Tube(Out-Axis*1.75,Out-Axis*.25,.60,.51,Steel,12);
    for(int32 J=0;J<6;++J)
    {
        const double Angle=J*PI/3.;
        const FVector Ray=FVector(0,FMath::Cos(Angle),FMath::Sin(Angle));
        Cell.Tube(Out-Axis*.45,Out-Axis*.65+Ray*2.93,.115,.17,Rubber,7);
    }
    const FVector Rail=Plate+FVector(-.56,0,-6.24);
    Cell.Enclosure(Rail,FVector(2.38,11.56,.68),1.28,.29,Carbon,Face);
    for(int32 I=-3;I<=3;++I)
    {
        const FVector Sw=Rail+FVector(-.80,I*2.96,0);
        Cell.Enclosure(Sw,FVector(1.29,.97,.27),.25,.12,Black,Face);
        Cell.Enclosure(Sw-FVector(.32,0,0),FVector(1.06,.78,.23),.24,.10,I?Metal:Strap,
            Face*FQuat(FVector::RightVector,I%2?.18:-.18));
        Cell.Box(Sw+FVector(-.61,0,.48),FVector(.025,.26,.083),Stitch);
    }
    for(double S:{-1.,1.})
        for(const FVector& P:{Plate,Rail})
        {
            const FVector Bolt=P+FVector(-.69,S*10.14,0);
            Cell.Tube(Bolt,Bolt-FVector(.33,0,0),.25,.22,Steel,8);
        }
}

// Surveyed scuttle sections, Y running out towards the passenger
// door. Each X/Z is relative to the movable column centre (cm). Fixed
// geometry is authored here because the runtime hides GLB fit guides.
struct FDashRail
{
    double Y, FrontX, LipZ, CrownZ, ToeZ;
};
FVector FormedScuttle(int32 Style,const FVector& W,double T,double Y)
{
    static constexpr FDashRail RearEngine[]={
        {-58.,19.,-12.,-7.,-14.},{-46.,18.,-9.,-2.,-12.},{-35.,18.,-8.,2.,-9.},
        {-20.,19.,-8.,3.,-8.},{-9.,20.,-8.,-2.,-9.},{3.,18.,-8.,-4.,-10.},
        {21.,16.,-9.,-4.,-10.},{45.,16.,-9.,-4.,-11.},{58.,18.,-12.,-6.,-14.}};
    static constexpr FDashRail Touring[]={
        {-58.,19.,-11.,-6.,-13.},{-44.,18.,-9.,-4.,-10.},{-34.,20.,-9.,-4.,-10.},
        {-23.,20.,-9.,-4.,-10.},{-13.,17.,-9.,-3.,-10.},{2.,18.,-7.,-1.,-10.},
        {17.,17.,-7.,-2.,-10.},{44.,16.,-8.,-3.,-11.},{58.,18.,-11.,-6.,-14.}};
    static constexpr FDashRail Pony[]={
        {-58.,18.,-11.,-7.,-12.},{-48.,17.,-9.,-3.,-9.},{-40.,20.,-7.,1.,-9.},
        {-25.,21.,-6.,2.,-8.},{-12.,20.,-7.,1.,-9.},{0.,19.,-6.,-1.,-11.},
        {25.,19.,-6.,-1.,-11.},{45.,19.,-6.,-2.,-11.},{58.,19.,-11.,-7.,-13.}};
    static constexpr FDashRail MidEngine[]={
        {-58.,20.,-14.,-8.,-14.},{-43.,18.,-10.,-7.,-12.},{-34.,20.,-9.,-6.,-11.},
        {-21.,21.,-9.,-4.,-12.},{-13.,17.,-10.,-6.,-13.},{0.,18.,-8.,-5.,-12.},
        {19.,18.,-8.,-4.,-11.},{38.,20.,-11.,-7.,-12.},{58.,21.,-14.,-9.,-15.}};
    const FDashRail* Profile=Style==1?RearEngine:Style==2?Touring:Style==3?Pony:MidEngine;
    int32 J=0;
    while(J<7 && Y>Profile[J+1].Y) ++J;
    const FDashRail& L=Profile[J];
    const FDashRail& R=Profile[J+1];
    const double S=FMath::SmoothStep(L.Y,R.Y,Y);
    const double X0=FMath::Lerp(L.FrontX,R.FrontX,S);
    const double Z0=FMath::Lerp(L.LipZ,R.LipZ,S);
    const double Z1=FMath::Lerp(L.CrownZ,R.CrownZ,S);
    const double Z2=FMath::Lerp(L.ToeZ,R.ToeZ,S);
    const double Z=T<.30 ? FMath::Lerp(Z0,Z1,FMath::SmoothStep(0.,.30,T)) :
        FMath::Lerp(Z1,Z2,FMath::SmoothStep(.30,1.,T));
    return FVector(W.X+FMath::Lerp(X0,39.-3.*FMath::Square(Y/58.),T),Y,W.Z+Z);
}

FVector IgnitionBox(FVector W) { return W+FVector(24,0,-11); }
constexpr double FootwellFloorOffset=18.;
FVector KneeFor(FVector Hip,double Side) { return Hip+FVector(30.,Side*8.,2.); }
FVector FootFor(FVector Hip,double Side) { return Hip+FVector(57.,Side*7.,-8.); }

FVector PaddleHinge(int32 Side) {return FVector(3.25,Side==0 ? -5.20 : 5.20,2.25);}

double RoadSteer(const FSimFrame& F,int32 C)
{
    const auto Body=SimCoords::ToUeRotation(F.Body[C].orientation);
    double Sum=0.;
    for(int32 Side=0;Side<2;++Side)
    {
        const auto Tire=SimCoords::ToUeRotation(F.Wheel[C*4+Side].orientation);
        const FVector Axle=Body.UnrotateVector(Tire.GetRightVector());
        Sum+=FMath::Atan2(-Axle.X,Axle.Y);
    }
    return Sum*0.5;
}
void Put(UProceduralMeshComponent* C,FVector At,FQuat Q=FQuat::Identity,FVector Scale=FVector::OneVector)
{
    if(C) { C->SetRelativeTransform(FTransform(Q,At,Scale)); }
}
// Local +X is up the tilted control panel. A thin film on each
// switch cap, in real centimetres. No text atlas or new draw calls.
void SwitchLegend(FShape& Mesh,FVector At,FQuat Q,int32 Symbol,double Size,FColor Dye)
{
    const FVector Normal=Q.RotateVector(FVector::UpVector);
    auto Stroke=[&](double X0,double Y0,double X1,double Y1)
    {
        const FVector A=At+Q.RotateVector(FVector(Y0,X0,0))*Size;
        const FVector B=At+Q.RotateVector(FVector(Y1,X1,0))*Size;
        const FVector T=(B-A).GetSafeNormal()*(Size*.096);
        const FVector D=FVector::CrossProduct(Normal,T);
        const int32 J=Mesh.P.Num();
        Mesh.Point(A-T+D,Normal,Dye); Mesh.Point(B+T+D,Normal,Dye);
        Mesh.Point(B+T-D,Normal,Dye); Mesh.Point(A-T-D,Normal,Dye);
        Mesh.Face(J,J+1,J+2); Mesh.Face(J,J+2,J+3);
    };
    auto Arc=[&](double X,double Y,double R,double A,double B)
    {
        for(int32 J=0;J<9;++J)
        {
            const double T=A+(B-A)*J/9., U=A+(B-A)*(J+1)/9.;
            Stroke(X+R*FMath::Cos(T),Y+R*FMath::Sin(T),X+R*FMath::Cos(U),Y+R*FMath::Sin(U));
        }
    };
    switch(Symbol%16)
    {
        case 0: // passing light
            Arc(.06,0,.62,-PI*.5,PI*.5); Stroke(.06,-.62,.06,.62);
            for(double R:{-.43,0.,.43}) Stroke(-.26,R,-.76,R-.12);
            break;
        case 1: // wiper
            Arc(0,-.55,1.,.72,PI-.72); Stroke(-.76,.11,-.43,-.55);
            Stroke(.76,.11,.43,-.55); Stroke(0,-.55,.33,.19); break;
        case 2: // warning
            Stroke(0,.73,.75,-.57); Stroke(.75,-.57,-.75,-.57);
            Stroke(-.75,-.57,0,.73); Stroke(0,.10,0,-.17); break;
        case 3: Arc(0,0,.67,2.14,7.28); Stroke(0,.72,0,.02); break;
        case 4: Stroke(.22,.7,-.43,-.07); Stroke(-.43,-.07,.38,.07); Stroke(.38,.07,-.22,-.7); break;
        case 5: // vent
            for(int32 J=0;J<3;++J)
                Arc(.35*FMath::Cos(J*2.*PI/3.),.35*FMath::Sin(J*2.*PI/3.),.31,0.,2.*PI);
            break;
        case 6: Stroke(0,.69,.49,-.02); Stroke(0,.69,-.49,-.02); Arc(0,-.02,.49,PI,2.*PI); break;
        case 7: Stroke(-.53,-.66,-.53,.65); Stroke(-.53,.65,.18,.65); Stroke(-.53,-.07,.18,-.07);
            Arc(.18,.29,.36,-PI*.5,PI*.5); break;
        case 8: // defog
            for(double X:{-.46,0.,.46})
            {
                Stroke(X-.07,-.51,X+.08,-.05); Stroke(X+.08,-.05,X-.07,.5);
            }
            Stroke(-.66,-.69,.66,-.69); break;
        case 9: Stroke(-.6,0,.6,0); Stroke(0,-.6,0,.6); break;
        case 10: Stroke(-.6,0,.6,0); break;
        case 11: Arc(0,0,.65,0,PI*2.); Stroke(-.48,-.48,.48,.48); break;
        case 12: // radio
            for(double R:{.34,.73}) {Arc(0.,0.,R,-.93,.93); Arc(0.,0.,R,PI-.93,PI+.93);}
            Stroke(0,-.31,0,.31); break;
        case 13: Stroke(-.61,0,.53,0); Stroke(.53,0,.04,.5); Stroke(.53,0,.04,-.5); break;
        case 14: Stroke(-.61,0,.55,0); Stroke(-.61,0,-.13,.5); Stroke(-.61,0,-.13,-.5); break;
        default: Arc(0,0,.67,0,2.*PI); Stroke(0,.13,0,.42); Stroke(0,.13,.34,-.16); break;
    }
}
// The arm meshes are now authored at their actual bone length. A one-unit
// longitudinal mesh scaled 25x made even shallow folds shade like saw teeth.
// The shared joint solver rotates two constant-length sleeves.
constexpr double ArmSpan=25.5;
void SuitSleeve(FShape& Shape,bool Upper,double Side,FColor Trim)
{
    // Longitudinal distance and radius (cm). Fold the upper sleeve all
    // the way around the elbow instead of showing flat caps at the pivot.
    static const FVector2D Bicep[]={{-2.,3.87},{1.3,4.52},{5.4,4.76},{9.8,4.70},
        {15.,4.34},{18.9,4.08},{20.8,4.17},{22.3,3.94},{24.,3.86},{25.5,3.82},
        {26.94,3.57},{28.17,2.71},{29.0,1.54},{29.32,.04}};
    static const FVector2D Forearm[]={{0.,3.22},{1.9,3.48},{3.5,3.62},{5.4,3.65},
        {8.25,3.66},{12.,3.34},{16.,2.98},{18.,2.80},{19.4,2.88},{20.9,2.46},{23.,2.31}};
    const FVector2D* Profile=Upper?Bicep:Forearm;
    const int32 Count=Upper?UE_ARRAY_COUNT(Bicep):UE_ARRAY_COUNT(Forearm);
    // Compress the weave near the inside of the elbow and above the cuff.
    // Subdivide longitudinally before shaping the folds; their *normals*
    // must follow the gathered cloth, not the undeformed arm profile.
    constexpr int32 Sides=24;
    const int32 Start=Shape.P.Num();
    TArray<FVector2D,TInlineAllocator<48>> Rings;
    for(int32 I=0;I<Count-1;++I)
    {
        const int32 Steps=FMath::CeilToInt((Profile[I+1].X-Profile[I].X)/.79);
        for(int32 J=0;J<Steps;++J)
            Rings.Add(FMath::Lerp(Profile[I],Profile[I+1],double(J)/Steps));
    }
    Rings.Add(Profile[Count-1]);
    for(const FVector2D& Ring:Rings)
    {
        const double X=Ring.X;
        const double Fold=FMath::Exp(-FMath::Square((X-(Upper?20.9:5.0))/4.1));
        const double Hem=FMath::Exp(-FMath::Square((X-(Upper?8.1:17.7))/2.9));
        for(int32 J=0;J<=Sides;++J)
        {
            const double Angle=2.*PI*J/Sides;
            const double C=FMath::Cos(Angle), S=FMath::Sin(Angle);
            const double Diagonal=Side*C*2.3+.78*S;
            const double Tuck=.048*Fold*FMath::Sin(X*1.94+Diagonal)
                +.029*Hem*FMath::Sin(X*2.09-Diagonal)+.009*FMath::Sin(X*.37+3.*Angle);
            // Allow for a padded fire suit, not just the bare arm.
            // A bias seam curving around the elbow catches side light
            // even when the narrow team colours move behind the hand.
            const double Loft=Upper ? 1.22+.06*FMath::Exp(-FMath::Square((X-4.)/5.))
                                    : 1.22-.13*FMath::Clamp((X-11.)/10.,0.,1.);
            const double R=Ring.Y*Loft*(1.+1.48*Tuck);
            // Stitched inset along the outer sleeve, following the same
            // contour as the cloth. No detached badge mesh on the elbow.
            const int32 D=FMath::Abs(J-(Side>0.?3:9));
            const bool Inset=Upper ? (X>1. && X<18.) : (X>6. && X<19.6);
            const bool Band=Upper ? X>=6.2 && X<=9.8 : X>=15.6 && X<=17.35;
            const bool Welt=Upper ? X>5.4 && X<6.2 : X>17.35 && X<18.3;
            const FColor Dye=Band || (Inset && D<=1) ? Trim : (Welt || D==2 ? Seam : Cloth);
            Shape.Point(FVector(X+.56*C*S,R*C,R*S*.97),FVector(0,C,S),Dye);
            Shape.UV.Last()=FVector2D(X,23.*J/Sides);
        }
    }
    for(int32 I=0;I<Rings.Num();++I)
    {
        const int32 Base=Start+I*(Sides+1);
        for(int32 J=0;J<=Sides;++J)
        {
            const int32 A=Base+J;
            const FVector Around=Shape.P[Base+(J+1)%Sides]-Shape.P[Base+(J+Sides-1)%Sides];
            const FVector Along=Shape.P[I+1<Rings.Num()?A+Sides+1:A]-Shape.P[I?A-Sides-1:A];
            Shape.N[A]=FVector::CrossProduct(Around,Along).GetSafeNormal();
            if(!J || !I) continue;
            Shape.Face(A,A-1,A-Sides-2); Shape.Face(A,A-Sides-2,A-Sides-1);
        }
    }
    if(!Upper)
    {
        // Glove gauntlet with a turned fabric border; the forearm ends
        // underneath it and the wrist endpoint remains inside the glove.
        Shape.Tube(FVector(19.92,0,0),FVector(27.3,0,0),3.34,2.77,Glove,20,0);
        Shape.Tube(FVector(19.8,0,0),FVector(20.28,0,0),3.39,3.39,Seam,20,0);
        Shape.Tube(FVector(20.28,0,0),FVector(20.57,0,0),3.39,3.37,Trim,20,0);
        Shape.Tube(FVector(21.1,0,0),FVector(21.33,0,0),3.31,3.29,GloveTop,20,0);
    }
}

void Limb(UProceduralMeshComponent* C,FVector A,FVector B,double AuthoredLength=1.)
{
    if(C) { Put(C,A,FRotationMatrix::MakeFromX(B-A).ToQuat(),FVector(FVector::Distance(A,B)/AuthoredLength,1,1)); }
}
// Geometry coordinates are car-local cm. Rear-glass rake and stay lengths come from
// the three shipped bodies; no common upright wall and no pretend fuel-cell placement.
void BuildRearCabin(FShape& Shape,const FVector& Hip,const FBox& Cage,const FBox& Liner,int32 Layout,const FVector* AdultPelvis=nullptr)
{
    const FColor Deck(41,45,49,247), Recess(28,31,35,247), Edge(54,58,64,215);
    const FColor Plate(63,68,74,130), Hardware(132,141,149,116);
    // Layout also includes the Mustang and Huracan families. The old 3-entry
    // swatch overran for both, even though all 5 cages were being built.
    const FColor CagePaint[]={FColor(58,61,67,133),FColor(99,94,82,133),FColor(74,89,84,133),
        FColor(57,61,65,133),FColor(87,88,89,133)};
    if(Layout<0 || Layout>=UE_ARRAY_COUNT(CagePaint)) return;
    const FColor Belt(154,34,25,247), BeltEdge(94,22,17,247);
    const double Rail=Cage.Max.Y-1.8;
    const double StayX=Cage.Min.X+1.5, HoopX=(StayX+26.)*.72;
    const double EndX=Liner.Min.X-3.0;
    const double Floor=Liner.Max.Z;
    const double BreakX=FMath::Lerp(HoopX,EndX,Layout==4 ? .19 : Layout==3 ? .54 : Layout==1 ? .26 : Layout==2 ? .41 : .37);
    const double Half=FMath::Clamp(Rail+10.,47.,56.);
    // Under the rear window, the crown fades out and the last station tucks under the sill.
    // A sloped closeout gives the compartment depth without blocking the window.
    const double X[]={Hip.X-23., BreakX+10., BreakX+2.8, BreakX-4.4, EndX+12., EndX};
    const double Z[]={Hip.Z-FootwellFloorOffset+2.8, Floor+.75, Floor+2., Floor+(Layout==1?11.:8.), Floor+4., Floor+.6};
    const double HalfWidth[]={Half,Half,Half-.7,Half-1.,Half-4.,Half-7.};
    constexpr double Across[]={-1.,-.87,-.65,-.35,0.,.35,.65,.87,1.};
    TArray<FVector> Surface;
    auto At=[&](int32 J,double T)
    {
        const double EdgeRoll=FMath::Square(T);
        const double Y=HalfWidth[J]*T;
        // Adult driver's seat opening only: retract the forward shelf edge
        // behind the measured rear garment envelope. Other stations and the
        // passenger half of the shelf retain the original construction.
        const double Retreat=AdultPelvis && J==0?11.5*FMath::Clamp((28.-FMath::Abs(Y-AdultPelvis->Y))/10.,0.,1.):0.;
        return FVector(X[J]+EdgeRoll*(J==5 ? 5. : 2.)-Retreat,Y,Z[J]+EdgeRoll*2.4);
    };
    for(int32 J=0;J<UE_ARRAY_COUNT(X);++J)
        for(double T:Across) Surface.Add(At(J,T));
    Shape.Skin(Surface,UE_ARRAY_COUNT(X),UE_ARRAY_COUNT(Across),Deck,true);
    for(double Side:{-1.,1.})
    {
        TArray<FVector> Cheek;
        for(int32 J=0;J<UE_ARRAY_COUNT(X);++J)
        {
            const auto V=At(J,Side);
            Cheek.Append({V+FVector(0,0,-2.),V+FVector(0,Side*1.7,2.2),V+FVector(0,Side*3.,5.4)});
        }
        Shape.Skin(Cheek,UE_ARRAY_COUNT(X),3,Edge,Side>0);
        for(int32 J=1;J<UE_ARRAY_COUNT(X)-1;++J)
        {
            const FVector Head=At(J,.91*Side)+FVector(0,0,.15);
            Shape.Tube(Head,Head+FVector(0,0,.39),.55,.44,Hardware,6);
        }
        // The existing rear stays terminate near these feet, adjacent to the panel flanges.
        const double FootY=Side*FMath::Min(Rail,Half-4.);
        const auto ZAt=[&](double AtX,double AtY)
        {
            for(int J=0;J<UE_ARRAY_COUNT(X)-1;++J)
            {
                const auto A=At(J,AtY/HalfWidth[J]), B=At(J+1,AtY/HalfWidth[J+1]);
                if(AtX>=B.X)
                    return FMath::Lerp(A.Z,B.Z,FMath::Clamp((A.X-AtX)/(A.X-B.X),0.,1.));
            }
            return At(UE_ARRAY_COUNT(X)-1,AtY/HalfWidth[UE_ARRAY_COUNT(X)-1]).Z;
        };
        const double FootZ=ZAt(StayX,FootY);
        Shape.Enclosure(FVector(StayX,FootY,FootZ-.15),FVector(5.1,4.7,1.2),1.1,.36,Plate);
        for(double DX:{-3.25,3.25})
            Shape.Tube(FVector(StayX+DX,FootY+Side*2.8,FootZ+.65),
                FVector(StayX+DX,FootY+Side*2.8,FootZ+1.45),.57,.45,Hardware,6);
    }
    // Raised flanges and pressed ribs break up the shelf, leaving its edges serviceable.
    for(double T:{-.57,-.29,0.,.29,.57})
    {
        const auto P=At(3,T)+FVector(-2.,0,.38), Q=At(4,T)+FVector(3.,0,.34);
        Shape.Enclosure((P+Q)*.5,FVector(FVector::Dist(P,Q)*.43,1.25,.58),.83,.33,Edge,
            FRotationMatrix::MakeFromXY(Q-P,FVector::RightVector).ToQuat());
    }
    for(double S:{-.88,.88})
    {
        const auto P=At(2,S), Q=At(3,S);
        Shape.Tube(P+FVector(0,0,.4),Q+FVector(0,0,.4),.46,.39,Plate,8);
    }
    // This is the generated harness crossbar, not the retained static cage.
    // Match adult shoulder height; both measured cage upright endpoints remain
    // within the original bar radius.
    const double BarZ=AdultPelvis?AdultPelvis->Z+44.:Hip.Z+16.6;
    Shape.Tube(FVector(HoopX,-Rail,BarZ),FVector(HoopX,Rail,BarZ),1.54,1.54,CagePaint[Layout],16);
    for(double S:{-1.,1.})
    {
        Shape.Tube(FVector(HoopX,S*(Rail-3.25),BarZ),FVector(HoopX,S*Rail,BarZ),1.83,1.83,Plate,12);
        const double SeatY=Hip.Y+S*7.15, LoopY=Hip.Y+S*8.05;
        const FQuat AdultPitch(FVector::RightVector,-FMath::DegreesToRadians(20.));
        const auto BehindSeat=[&](double Y,double Height,double Depth)
        {
            return *AdultPelvis+AdultPitch.RotateVector(FVector(HumanSeatFit::Surface(Y,Height)-Depth,Y,Height));
        };
        const FVector Slot=AdultPelvis?BehindSeat(S*7.15,52.,3.2):Hip+FVector(-23.0,S*7.15,23.2);
        const FVector Loop(HoopX+.30,LoopY,BarZ+1.78);
        // Dark guide sits in the visible seat-back shell; web runs to the real crossbar.
        Shape.Enclosure(Slot+FVector(-.15,0,0),FVector(.72,2.68,1.3),.48,.24,Recess);
        const FVector Run=Loop-Slot;
        const FQuat WebRot=FRotationMatrix::MakeFromXY(Run,FVector::RightVector).ToQuat();
        Shape.Box((Slot+Loop)*.5,FVector(Run.Size()*.5,2.06,.16),Belt,WebRot);
        Shape.Box(FMath::Lerp(Slot,Loop,.47),FVector(1.72,2.16,.34),Hardware,WebRot);
        Shape.Box(FMath::Lerp(Slot,Loop,.47)+WebRot.RotateVector(FVector(0,0,.32)),
            FVector(1.0,1.58,.16),BeltEdge,WebRot);
        Shape.Tube(FVector(HoopX,LoopY-2.06,BarZ),FVector(HoopX,LoopY+2.06,BarZ),
            1.81,1.81,Belt,16);
        const FQuat ShellLean(FVector::RightVector,-.17);
        if(AdultPelvis){Shape.Enclosure(BehindSeat(S*10.8,32.,4.0),FVector(.8,1.7,3.0),.50,.32,Edge,AdultPitch);
            const FVector Mount=BehindSeat(S*7.15,14.,3.0);Shape.Tube(Mount,Mount-FVector(.3,0,0),.45,.45,Hardware,6);}
        else {        Shape.Enclosure(Hip+FVector(-19.4,S*10.8,12.0),FVector(1.4,1.95,7.4),.68,.48,Edge,ShellLean);
        Shape.Tube(FVector(Hip.X-20.8,SeatY, Hip.Z+8.5),FVector(Hip.X-21.1,SeatY,Hip.Z+8.5),
            .45,.45,Hardware,6);}
    }
}
