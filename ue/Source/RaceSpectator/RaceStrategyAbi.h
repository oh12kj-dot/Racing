#pragma once
#include "sim_ffi.h"

namespace RaceStrategy
{
struct Api
{
    decltype(&sim_race_create_from_setup_with_strategy) Create=nullptr;
    decltype(&sim_race_strategy_status) Status=nullptr;
    decltype(&sim_race_strategy_events) Events=nullptr;
    enum class Mode { Legacy, Ready, Incompatible };
    template<class Resolve> Mode Load(uint32_t Abi, Resolve Get)
    {
        *this={};
        if(Abi>=7&&Abi<=9)return Mode::Legacy;
        if(Abi!=10&&Abi!=11)return Mode::Incompatible;
        Create=reinterpret_cast<decltype(Create)>(Get("sim_race_create_from_setup_with_strategy"));
        Status=reinterpret_cast<decltype(Status)>(Get("sim_race_strategy_status"));
        Events=reinterpret_cast<decltype(Events)>(Get("sim_race_strategy_events"));
        return Complete()?Mode::Ready:Mode::Incompatible;
    }
    bool Complete() const {return Create&&Status&&Events;}
};
enum class LaunchDecision { Legacy, Enabled, Unsupported, Incompatible };
inline LaunchDecision DecideLaunch(Api::Mode Mode,bool Requested,bool SetupSpectator)
{
    if(Mode==Api::Mode::Incompatible)return LaunchDecision::Incompatible;
    if(!Requested)return LaunchDecision::Legacy;
    return Mode==Api::Mode::Ready&&SetupSpectator?LaunchDecision::Enabled:LaunchDecision::Unsupported;
}
}
