// Stand-alone sweep of the actual IK, stride, paddle and selector curves.
// Compile with assertions enabled; no engine headers, staged package or GPU.
#include "../../ue/Source/RaceSpectator/AthleteKinematics.h"
#include <algorithm>
#include <cassert>
#include <cstdio>

namespace
{
    struct V
    {
        double X,Y,Z;
        V(double x,double y,double z):X(x),Y(y),Z(z) {}
        V operator+(V B) const {return V(X+B.X,Y+B.Y,Z+B.Z);}
        V operator-(V B) const {return V(X-B.X,Y-B.Y,Z-B.Z);}
        V operator*(double F) const {return V(X*F,Y*F,Z*F);}
        V operator/(double F) const {return V(X/F,Y/F,Z/F);}
        double Dot(V B) const {return X*B.X+Y*B.Y+Z*B.Z;}
        double Size() const {return std::sqrt(Dot(*this));}
    };
    constexpr double Rad=.017453292519943295;
    V Wheel(V P,double Roll,double Pitch)
    {
        const double R=Roll*Rad, A=Pitch*Rad;
        const double H=P.Z*std::cos(R)-P.Y*std::sin(R);
        return V(P.X*std::cos(A)-H*std::sin(A),P.Y*std::cos(R)+P.Z*std::sin(R),
                 P.X*std::sin(A)+H*std::cos(A));
    }
    struct Fixture
    {
        const char* Family;
        V Mount,Grip,Socket,Pole;
        int Limit;
        double Pitch,Upper,Lower;
    };
}

int main()
{
    using namespace RaceAnatomy;
    const Fixture Cases[]={
        {"Road LHD",{6.,0.,74.},{0.,16.45,0.},{-36.,15.,79.},{-.27,.67,-1.},71,-14.,28.1,24.5},
        {"Road RHD",{6.,0.,74.},{0.,17.30,0.},{-36.,15.,79.},{-.27,.67,-1.},71,-14.,28.1,24.5},
        {"R8",{28.,0.,74.3},{-.75,16.25,0.},{-30.8,13.4,77.2},{-.27,.67,-1.},71,-14.,32.,27.6},
        {"GT-R",{33.,0.,83.3},{-.75,16.25,0.},{-31.7,13.4,87.7},{-.27,.67,-1.},71,-14.,34.5,29.75},
        {"AX-26",{34.,0.,56.8},{0.,14.,-.65},{-10.,13.1,49.6},{-.22,.17,-1.},66,9.,26.,22.65}
    };
    for(const auto& F:Cases)
    {
        double RootTravel=0.,WorstJump=0.;
        int Poses=0;
        for(double Side:{-1.,1.})
        {
            V Last(0.,0.,0.);
            for(int I=-F.Limit*10;I<=F.Limit*10;++I)
            {
                const V Mirror(1.,Side,1.);
                const auto Flip=[&](V P){return V(P.X*Mirror.X,P.Y*Mirror.Y,P.Z*Mirror.Z);};
                const V Root=Flip(F.Socket);
                const V Wrist=F.Mount+Wheel(Flip(F.Grip+V(-5.83,-.14,-.20)),.1*I,F.Pitch);
                const auto Bone=Arm(Root,Wrist,Flip(F.Pole),F.Upper,F.Lower);
                assert((Bone.Tip-Wrist).Size()<1.e-10);
                assert(std::abs((Bone.Joint-Bone.Root).Size()-F.Upper)<1.e-10);
                assert(std::abs((Bone.Tip-Bone.Joint).Size()-F.Lower)<1.e-10);
                RootTravel=std::max(RootTravel,(Bone.Root-Root).Size());
                if(I>-F.Limit*10) WorstJump=std::max(WorstJump,(Bone.Joint-Last).Size());
                Last=Bone.Joint;
                ++Poses;
            }
        }
        std::printf("%s %d poses; peak shoulder cm %.3f elbow step cm per 0.1 deg %.4f\n",
                    F.Family,Poses,RootTravel,WorstJump);
        assert(RootTravel<3. && WorstJump<.50);
    }
    // The five distinct simulated wheel-to-hip locations emitted by the
    // native GT3 cockpit report. Use Rodrigues about the inclined column,
    // not an X roll; exercise both ends of the harness travel too.
    const V Axle=V(1.,0.,-.32)/std::sqrt(1.+.32*.32);
    double RootTravel=0., ElbowJump=0.;
    int Count=0;
    for(const auto Mount:{V(37.,0.,14.343),V(37.,0.,16.166),V(26.,0.,12.986),
                          V(46.714,0.,10.679),V(45.845,0.,19.525)})
    for(double Side:{-1.,1.}) for(double Fore:{-2.60,0.,3.20})
    for(double Lean:{-3.4,0.,3.4}) for(double Heave:{-.58,0.,.58})
    {
        const V Root=V(.30*Fore,.32*Lean,.35*Heave)+Wheel(V(-3.,Side*12.7,18.),-Lean*1.85,-Fore*1.5);
        const V Palm(-1.90,Side*12.05,.2);
        const V Cross(-Axle.Z*Palm.Y,Axle.Z*Palm.X-Axle.X*Palm.Z,Axle.X*Palm.Y);
        V Last(0.,0.,0.);
        for(int I=-530;I<=530;++I)
        {
            const double R=-Rad*.1*I;
            const V Wrist=Mount+Palm*std::cos(R)+Cross*std::sin(R)+Axle*(Axle.Dot(Palm)*(1.-std::cos(R)));
            const auto Bone=Arm(Root,Wrist,V(-.45,Side*.66,-1.),28.,25.5);
            assert((Bone.Tip-Wrist).Size()<1.e-10);
            assert(std::abs((Bone.Joint-Bone.Root).Size()-28.)<1.e-10);
            assert(std::abs((Bone.Tip-Bone.Joint).Size()-25.5)<1.e-10);
            RootTravel=std::max(RootTravel,(Bone.Root-Root).Size());
            if(I>-530) ElbowJump=std::max(ElbowJump,(Bone.Joint-Last).Size());
            Last=Bone.Joint;
            ++Count;
        }
    }
    std::printf("GT3 %d poses; peak shoulder cm %.3f elbow step cm per 0.1 deg %.4f\n",
                Count,RootTravel,ElbowJump);
    assert(RootTravel<3. && ElbowJump<.50);
    for(const auto Target:{V(0.,0.,0.),V(0.,0.,-72.),V(1.,1.,1.)})
    {
        const auto B=Arm(V(0.,0.,0.),Target,V(0.,0.,-1.),28.,25.5);
        assert(std::abs((B.Joint-B.Root).Size()-28.)<1.e-8);
        assert(std::abs((B.Joint-B.Tip).Size()-25.5)<1.e-8);
    }
    for(double Effort:{.0,.70,.85,1.})
    {
        double Last[2]={},Lift[2]={};
        for(int I=-2480;I<=2480;++I)
        {
            for(int Foot=0;Foot<2;++Foot)
            {
                const double D=I*.1;
                const auto P=Footstep(D,Foot,Effort);
                const double Ground=D*Effort+P.Reach;
                if(I>-2480 && Lift[Foot]==0. && P.Lift==0.)
                    assert(std::abs(Ground-Last[Foot])<1.e-8);
                assert(P.Lift>=0. && P.Lift<=13.5);
                assert(P.Lift+std::sin(Rad*P.Toe)*(P.Toe<0.?21.3:-6.4)>-1.e-7);
                Last[Foot]=Ground; Lift[Foot]=P.Lift;
            }
            assert(Lift[0]==0. || Lift[1]==0.);
        }
    }
    assert(Paddle(0,1,1.).Side==-1 && Paddle(1,1,1.).Side==-1);
    assert(Paddle(1,2,2.).Side==1 && Paddle(6,5,2.).Side==0);
    assert(Paddle(2,3,10.).Pull==0. && Paddle(3,2,10.).Curl==0.);
    assert(Selector(0.)==0. && Selector(27.)==0. && Selector(13.)==1.);
    for(int I=-20;I<360;++I)
    {
        const double S=Selector(.1*I),T=Selector(.1*(I+1));
        assert(S>=0. && S<=1. && std::abs(S-T)<.016);
    }
    std::puts("PASS: fixed lengths, grip closure, gait contact, toe clearance, shift envelope");
}
