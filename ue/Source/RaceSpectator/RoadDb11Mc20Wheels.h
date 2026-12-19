#pragma once
struct FEuroRoadAxle
{
    bool Mc,Front;
    double Side;
    double R,W;
    FEuroRoadAxle(bool IsMc,bool IsFront,double S):Mc(IsMc),Front(IsFront),Side(S),
        R(Mc?(Front?33.975:34.55):(Front?35.60:35.725)),
        W(Mc?(Front?12.25:15.25):(Front?12.75:14.75)){}
    FVector Rad(double T) const { return {FMath::Sin(T),0.,FMath::Cos(T)}; }
#include "RoadMc20WindowAlloy.inl"
    FMesh RollingMesh() const
    {
        FMesh M;
        constexpr double L=25.26;
        const FVector2D Tyre[]={{-W+.66,L},{-W,R-3.58},{-W+.44,R-1.53},{-W+1.9,R-.17},
            {-W+3.31,R},{-7.63,R},{-7.44,R-.57},{-6.73,R-.57},{-6.54,R},{-.61,R},
            {-.40,R-.59},{.40,R-.59},{.61,R},{6.54,R},{6.73,R-.57},{7.44,R-.57},
            {7.63,R},{W-2.9,R},{W-1.34,R-.71},{W,R-2.66},{W+.05,L+1.41},{W-.33,L}};
        M.Skin(UE_ARRAY_COUNT(Tyre),68,[&](int J,double K){
            return Rad(K)*Tyre[J].Y+Y*Tyre[J].X;
        },Rubber,false,true);
        const auto Circle=[&](std::initializer_list<FVector2D> Profile,FColor Colour){
            M.Skin(int32(Profile.size()),64,[&](int J,double K){
                const auto V=Profile.begin()[J];
                return Rad(K)*V.Y+Y*Side*V.X;
            },Colour,false);
        };
        const auto Spoke=Mc?FColor(65,70,76,127):FColor(52,54,58,126);
        Circle({{-W+.68,L-.23},{-W+.92,L-1.59},{W-4.9,L-2.41},{W-1.0,L-1.2},
            {W-.70,L-.46},{W-.92,L+.28},{W-2.1,L+.19}},Spoke);
        Circle({{W-5.51,7.5},{W-5.51,19.4},{W-5.09,19.4},{W-5.09,7.5}},Mc?FColor(70,74,78,157):EuroRoad::Satin);
        if(Mc) McBirdcageAlloy(M,L);
        else for(int J=0;J<10;++J)
        {
            const double A=2.*PI*(J+.08)/10.;
            for(double S:{-1.,1.})
            {
                M.Patch(16,10,[&](int K,int Q){
                    const double T=K/15., V=(Side>0.?9-Q:Q)/9.;
                    const double Join=Ease((T-.18)/.82);
                    const double Angle=A+S*(.071)*Join+.021*FMath::Sin(PI*T);
                    const double Width=1.65+.42*Bell((T-.16)/.18)-.83*Join;
                    const double H=FMath::Lerp(6.1,L-1.12,T);
                    return Rad(Angle+(V-.5)*Width/H)*H+
                        Y*Side*(W-1.41-2.63*Bell((T-.16)/.27)-.83*Sq(2.*V-1.));
                },Spoke);
            }
        }
        M.Rod(Y*(Side*(W-6.1)),Y*(Side*(W-2.9)),7.27,Spoke,36);
        M.Rod(Y*(Side*(W-3.2)),Y*(Side*(W-2.13)),Mc?2.79:3.61,Mc?FColor(57,61,65,148):Steel,32);
        for(int K=0;K<5;++K)
        {
            const auto C=Rad(2.*PI*K/5.)*5.03+Y*(Side*(W-2.76));
            M.Rod(C,C+Y*Side*.88,.73,EuroRoad::Under,12);
        }
        for(int K=0;K<30;++K)
        {
            const auto C=Rad(2.*PI*K/30.)*(K&1?16.4:18.1)+Y*(Side*(W-5.035));
            M.Oval(C,{.20,.09,.20},EuroRoad::Matrix,8);
        }
        return M;
    }
    FMesh BrakeCaliper() const
    {
        FMesh M;
        const auto C=Mc?EuroRoad::Blue:EuroRoad::Lime;
        const double Rot=Front?19.3:17.85, A=Front?2.08:1.73;
        M.Skin(16,18,[&](int J,double P){
            const double T=J/15., L=FMath::Lerp(-.236,.236,T), Top=.62+.38*FMath::Sin(PI*T);
            return Rad(A+L)*(Rot-.46+Top*2.51*FMesh::Round(FMath::Cos(P),.55))+
                Y*Side*(W-7.74+Top*3.38*FMesh::Round(FMath::Sin(P),.63));
        },C);
        return M;
    }
};
