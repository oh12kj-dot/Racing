// Members of FGmRoadCoach: local optical carrier coordinates, outward/up.
// MY24 ZL1 1LE, standard lamps (not the deleted bumper-mounted DRLs).
// Source: same unmodified manual example, VIN ending 118333; axial/low quarter.
    struct FCamLampXY { double X,Y; };
    inline static constexpr FCamLampXY CamaroEyeRim[] = {
        {+0.97879,+1.17560}, {+0.83472,+1.17560}, {+0.54185,+1.17560}, {+0.18376,+0.92473},
        {-0.17762,+0.74607}, {-0.53680,+0.62720}, {-0.90415,+0.56589}, {-1.03106,+0.33102},
        {-1.11541,-0.07383}, {-1.10093,-0.46020}, {-0.90661,-0.62315}, {-0.71019,-0.74671},
        {-0.31225,-1.06620}, {-0.09596,-1.10208}, {+0.17887,-1.00273}, {+0.49473,-0.83094},
        {+0.65310,-0.63531}, {+0.76190,-0.33223}, {+0.84279,+0.23616},
    };
    inline static constexpr FCamLampXY CamaroEyeGuide[] = {
        {+0.86896,+0.91963}, {+0.79524,+0.49741}, {+0.73117,+0.10811}, {+0.66694,-0.26278},
        {+0.60744,-0.48514}, {+0.46599,-0.65512}, {+0.25127,-0.79520}, {+0.00582,-0.90111},
        {-0.13874,-0.93265}, {-0.26840,-0.91220}, {-0.45438,-0.77122}, {-0.61084,-0.62408},
        {-0.72411,-0.53148},
    };
    static FVector2D CamaroEyeBoundary(double U,double V)
    {
        const double Len=FMath::Sqrt(U*U+V*V);
        if(Len<1.e-10) return {0.,0.};
        const double X0=U/Len,Y0=V/Len;
        double First=1.e10;
        constexpr int Count=sizeof(CamaroEyeRim)/sizeof(*CamaroEyeRim);
        for(int K=0;K<Count;++K)
        {
            const auto& A=CamaroEyeRim[K]; const auto& B=CamaroEyeRim[(K+1)%Count];
            const double Dx=B.X-A.X,Dy=B.Y-A.Y,Den=X0*Dy-Y0*Dx;
            if(FMath::Abs(Den)<1.e-12) continue;
            const double T=(A.X*Dy-A.Y*Dx)/Den, E=(A.X*Y0-A.Y*X0)/Den;
            if(T>0. && E>=-1.e-9 && E<=1.+1.e-9) First=FMath::Min(First,T);
        }
        const double Scale=First<1.e9?First:1.;
        return {U*Scale,V*Scale};
    }
