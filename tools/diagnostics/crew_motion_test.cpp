#include "../../ue/Source/RaceSpectator/RaceCrewMotion.h"
#include <algorithm>
#include <cassert>
#include <cstdio>

int main()
{
    using namespace RaceCrewMotion;
    double previous = -3.4;
    for(int i=-2000;i<=2000;++i)
    {
        const double lateral=Restraint(-.21*(-i*.02),-3.40,3.40);
        const double longitudinal=Restraint(.23*i*.02,-2.60,3.20);
        assert(std::isfinite(lateral) && lateral>=previous && lateral<=3.4);
        assert(longitudinal>=-2.6 && longitudinal<=3.2);
        previous=lateral;
    }
    assert(Restraint(0.,-.58,.58)==0.);
    assert(Restraint(.21*12.,-3.4,3.4)<Restraint(.21*17.,-3.4,3.4));
    assert(Gaze([](int){return 16.;})==16.);
    // Sudden loss of a mirror target ahead of a turn.
    previous=32.;
    for(int frame=0;frame<=6;++frame)
    {
        const double yaw=Gaze([&](int age){return frame<age?32.:-16.;});
        assert(yaw<=previous && previous-yaw<=12.);
        previous=yaw;
    }
    assert(previous==-16.);
    for(int role=0;role<3;++role)
    {
        previous=0.;
        for(int cm=3200;cm>=0;--cm)
        {
            const auto brace=ReadyWeight(cm*.01,role);
            assert(brace>=previous && brace<=1.);
            previous=brace;
        }
        assert(previous==1.);
    }
    int count=0;
    previous=0.;
    for(int t=0;t<=24000;++t)
    {
        const double age=t*.001;
        const double pulse=GunPulse(age);
        assert(pulse>=0. && pulse<=1.);
        if(pulse>0. && previous==0.) ++count;
        if((age>=5.85 && age<=8.05) || (age>=11.53 && age<=13.73) || age>=14.35)
            assert(pulse<1.e-8);
        previous=pulse;
    }
    assert(count==4);
    std::puts("PASS: restraint curves, gaze step, three approach weights, four finite tool pulses");
}
