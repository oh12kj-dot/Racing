#pragma once
namespace EuroRoad
{
    // Body-local centimetres, from the same-VIN DB11 AMR side image. T=0 is
    // the door sill, T=1 the tangent where the side wraps over the shoulder.
    struct FDbDoorMark { double X,Q; };
    inline constexpr FDbDoorMark DbDoorRear[]={{0,-49.84},{.04,-52.64},{.1125,-56.57},{.3086,-63.71},{.5644,-70.52},{.7223,-74.03},{.8665,-74.66},{1,-74.3}};
    inline constexpr FDbDoorMark DbDoorFront[]={{0,58.25},{.07,61.80},{.2056,63.37},{.3937,64.62},{.5619,64.90},{.7566,65.49},{.9302,65.68},{1,65.}};
    inline constexpr FDbDoorMark DbDoorFloor[]={{-49.84,.2837},{-25.43,.2775},{.66,.2605},{30.27,.2394},{58.25,.2244}};
    constexpr double DbDoorBack=-87., DbDoorNose=70.5;
    template<int32 N> inline double DbDoorRead(const FDbDoorMark (&Marks)[N],double X0)
    {
        const BodyBuck::TStation<FDbDoorMark> Row(Marks,N,X0);
        return Row.Read(&FDbDoorMark::Q);
    }
    inline void DbDoorPanel(FMesh& M,const FSkin& S,double Side,FColor Paint)
    {
        // Nonuniform chart: rotate each longitudinal row with the door cut,
        // and concentrate vertices around the small pressings, not all over
        // the car. The recess and shut lines are *in* the original sheet.
        TArray<double> Ss,Ts;
        auto Band=[](auto& A,double L,double H,int N){for(int I=0;I<N;++I) A.Add(FMath::Lerp(L,H,I/double(N)));};
        Band(Ss,-.12,-.004,5);Band(Ss,-.004,.004,8);Band(Ss,.004,.077,4);
        Band(Ss,.077,.217,31);Band(Ss,.217,.992,17);Band(Ss,.992,.998,3);
        Band(Ss,.998,1.005,7);Band(Ss,1.005,1.06,5);Ss.Add(1.06);
        Band(Ts,-1.,-.012,5);Band(Ts,-.012,.012,10);Band(Ts,.012,.72,13);
        Band(Ts,.72,.92,24);Band(Ts,.92,1.,4);Ts.Add(1.);
        const int32 Base=M.P.Num(),N=Ts.Num();
        for(double A:Ss) for(double T:Ts)
        {
            const double R=DbDoorRead(DbDoorRear,T),F=DbDoorRead(DbDoorFront,T);
            const double Q=A<0.?FMath::Lerp(DbDoorBack,R,(A+.12)/.12):
                A>1.?FMath::Lerp(F,DbDoorNose,(A-1.)/.06):FMath::Lerp(R,F,A);
            const double H=DbDoorRead(DbDoorFloor,Q),V=T<0.?H*(1.+T):FMath::Lerp(H,1.,T);
            const double DX=FMath::Min(Q-R,F-Q),DZ=(V-H)*65.;
            const double Sd=FMath::Min(DX,DZ)>=0.?FMath::Min(DX,DZ):
                -FMath::Sqrt(Sq(FMath::Min(0.,DX))+Sq(FMath::Min(0.,DZ)));
            const double Groove=1.-Ease(FMath::Abs(Sd)/.34);
            const double HX=(A-.147)/.062,HY=(T-.817-.27*(A-.147))/.040;
            double Well=0., Lever=0.;
            if(FMath::Abs(HX)<1.06 && FMath::Abs(HY)<1.06)
            {
                const double Rad=FMath::Pow(FMath::Pow(FMath::Abs(HX),5.)+FMath::Pow(FMath::Abs(HY),5.),.2);
                Well=1.-Ease((Rad-.83)/.17);
                Lever=1.-Ease((Rad-.63)/.18);
            }
            FVector Pos=S.Point(Q,Side,V);
            Pos.Y-=Side*(.18*Groove+.55*Well-.46*Lever);
            const double Shade=1.-.69*Groove-.78*Well+.28*Lever;
            M.Vertex(Pos,Y*Side,FColor(uint8(Paint.R*Shade),uint8(Paint.G*Shade),uint8(Paint.B*Shade),Paint.A));
        }
        for(int I=0;I<Ss.Num();++I) for(int J=0;J<N;++J)
        {
            const int K=Base+I*N+J;
            const FVector U=M.P[Base+FMath::Min(I+1,Ss.Num()-1)*N+J]-M.P[Base+FMath::Max(I-1,0)*N+J];
            const FVector V=M.P[Base+I*N+FMath::Min(J+1,N-1)]-M.P[Base+I*N+FMath::Max(J-1,0)];
            M.N[K]=(FVector::CrossProduct(V,U)*Side).GetSafeNormal();
        }
        for(int I=1;I<Ss.Num();++I) for(int J=1;J<N;++J)
        {
            const int K=Base+I*N+J;M.Tri(K-N-1,K-N,K);M.Tri(K-N-1,K,K-1);
        }
    }
    template<class At> inline void DbDoorShoulder(FMesh& M,double Side,At Surface,FColor Paint)
    {
        // U=0 at the roof bond, 1 at the wall tangent. Both patches reference
        // the same corner, depth and painted crease colour at their shared edge.
        TArray<double> Ss;
        const auto Band=[&](double A,double B,int N){for(int I=0;I<N;++I) Ss.Add(FMath::Lerp(A,B,I/double(N)));};
        Band(-.12,-.005,5);Band(-.005,.005,10);Band(.005,.995,42);
        Band(.995,1.005,10);Band(1.005,1.06,4);Ss.Add(1.06);
        const int Base=M.P.Num(),N=17;
        for(double A:Ss) for(int J=0;J<N;++J)
        {
            const double U=J/double(N-1),R=FMath::Lerp(-68.5,-74.3,U),F=FMath::Lerp(66.8,65.,U);
            const double Q=A<0.?FMath::Lerp(DbDoorBack,R,(A+.12)/.12):
                A>1.?FMath::Lerp(F,DbDoorNose,(A-1.)/.06):FMath::Lerp(R,F,A);
            // Fade at the actual roof sheet joint, not at the previous broad shoulder.
            const double Groove=(1.-Ease(FMath::Min(FMath::Abs(Q-R),FMath::Abs(Q-F))/.34))*Ease(U/.18);
            FVector P=Surface(Q,U);
            P-=FVector(0.,Side*U,1.-U).GetSafeNormal()*(.18*Groove);
            const double Shade=1.-.69*Groove;
            M.Vertex(P,Z,FColor(uint8(Paint.R*Shade),uint8(Paint.G*Shade),uint8(Paint.B*Shade),Paint.A));
        }
        for(int I=0;I<Ss.Num();++I) for(int J=0;J<N;++J)
        {
            const int K=Base+I*N+J;
            const FVector Du=M.P[Base+FMath::Min(I+1,Ss.Num()-1)*N+J]-M.P[Base+FMath::Max(I-1,0)*N+J];
            const FVector Dv=M.P[Base+I*N+FMath::Min(J+1,N-1)]-M.P[Base+I*N+FMath::Max(J-1,0)];
            M.N[K]=(FVector::CrossProduct(Du,Dv)*Side).GetSafeNormal();
        }
        for(int I=1;I<Ss.Num();++I) for(int J=1;J<N;++J)
        {const int K=Base+I*N+J;M.Tri(K-N-1,K-N,K);M.Tri(K-N-1,K,K-1);}
    }

}
