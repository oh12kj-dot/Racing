#pragma once
#include "RacePenaltyTimeline.h"

namespace RacePenalty
{
// All ABI-9 functions are optional dynamic exports in the UE loader. No direct
// import of these symbols: ABI7 and deployed persona-only ABI8 keep the old path. An incomplete
// ABI-9 DLL is an error, not a silent loss of incident recording.
struct Api
{
    decltype(&sim_race_create_from_setup_with_options) Create=nullptr;
    decltype(&sim_race_incidents) Incidents=nullptr;
    decltype(&sim_race_incident_views_from) Views=nullptr;
    decltype(&sim_race_incident_status) IncidentStatus=nullptr;
    decltype(&sim_race_penalties_from) Penalties=nullptr;
    decltype(&sim_race_official_classification) Official=nullptr;
    decltype(&sim_race_penalty_status) PenaltyStatus=nullptr;
    enum class Mode{Legacy,Ready,Incompatible};
    template<class Resolve> Mode Load(uint32_t abi,Resolve get){
        *this={};
        if(abi==7||abi==8)return Mode::Legacy;
        if((abi!=9&&abi!=10)||abi>SIM_FFI_ABI_VERSION)return Mode::Incompatible;
#define RACE_PENALTY_SYMBOL(field,fn) field=reinterpret_cast<decltype(field)>(get(#fn));
        RACE_PENALTY_SYMBOL(Create,sim_race_create_from_setup_with_options)
        RACE_PENALTY_SYMBOL(Incidents,sim_race_incidents)
        RACE_PENALTY_SYMBOL(Views,sim_race_incident_views_from)
        RACE_PENALTY_SYMBOL(IncidentStatus,sim_race_incident_status)
        RACE_PENALTY_SYMBOL(Penalties,sim_race_penalties_from)
        RACE_PENALTY_SYMBOL(Official,sim_race_official_classification)
        RACE_PENALTY_SYMBOL(PenaltyStatus,sim_race_penalty_status)
#undef RACE_PENALTY_SYMBOL
        return Complete()?Mode::Ready:Mode::Incompatible;
    }
    bool Complete()const{return Create&&Incidents&&Views&&IncidentStatus&&Penalties&&Official&&PenaltyStatus;}
};

// Selecting the new path is explicit; missing symbols must never silently
// turn a requested steward race into an unpenalized race.
enum class LaunchDecision{Legacy,Enabled,Unsupported,Incompatible};
// The desktop can request features globally; garage and player-drive sessions
// are not spectator races. Derive the effective request per fresh session.
inline bool RequestedForRace(bool requested,bool garage,bool playerDrive){
    return requested&&!garage&&!playerDrive;
}
inline LaunchDecision DecideLaunch(Api::Mode mode,bool requested,bool setupSpectator){
    if(mode==Api::Mode::Incompatible)return LaunchDecision::Incompatible;
    if(!requested)return LaunchDecision::Legacy;
    return mode==Api::Mode::Ready&&setupSpectator?LaunchDecision::Enabled:LaunchDecision::Unsupported;
}

template<class T> class PrefixBuffer
{
    T* Data=nullptr; size_t Allocated=0;
public:
    ~PrefixBuffer(){std::free(Data);}
    PrefixBuffer()=default;PrefixBuffer(const PrefixBuffer&)=delete;PrefixBuffer& operator=(const PrefixBuffer&)=delete;
    bool Reserve(uint64_t n){
        if(n>std::numeric_limits<uint32_t>::max()||n>std::numeric_limits<size_t>::max()/sizeof(T))return false;
        if(n<=Allocated)return true;
        // Geometric growth avoids copying a growing prefix every tick.
        const size_t target=size_t(std::min<uint64_t>(std::numeric_limits<uint32_t>::max(),std::max<uint64_t>(n,Allocated+Allocated/2+16)));
        if(target>std::numeric_limits<size_t>::max()/sizeof(T))return false;
        void* p=std::realloc(Data,target*sizeof(T));if(!p)return false;Data=static_cast<T*>(p);Allocated=target;return true;
    }
    T* Get(){return Data;}
    size_t Capacity()const{return Allocated;}
};

// Adapter owns only transient copied FFI buffers. Recording owns the immutable
// deltas and per-frame cursor. ABI9 reads only the newly appended suffix, never the old prefix.
class Readback
{
    const Api& Functions;
    uint32_t Cars;
    PrefixBuffer<SimIncidentView> ViewBuffer;
    PrefixBuffer<SimPenaltyEvent> PenaltyBuffer;
    uint64_t OldViews=0,OldPenalties=0;
    Reservation Limits{};
    bool Prepared=false,HaveAfter=false,bFailed=false,HasCommitted=false;
    SimIncidentStatus Before{},After{};
    SimPenaltyStatus BeforePenalty{},AfterPenalty{};
    std::array<SimOfficialRow,MaxCars> Rows{};
    uint32_t RowCount=0;
    bool ReadStatus(const SimRace* race,SimIncidentStatus& i,SimPenaltyStatus& p){
        return Functions.IncidentStatus(race,&i)==SIM_OK&&Functions.PenaltyStatus(race,&p)==SIM_OK&&i.capture==1&&
            (p.status==Pending||p.status==Final)&&i.pending_contacts==p.pending_contacts;
    }
public:
    enum class Result{Ready,Capacity,Invalid};
    struct Batch{const SimIncidentView* Views=nullptr;size_t NumViews=0;const SimPenaltyEvent* Penalties=nullptr;size_t NumPenalties=0;
        SimPenaltyStatus Status{};const SimOfficialRow* Official=nullptr;size_t NumOfficial=0;};
    explicit Readback(const Api& a,uint32_t cars):Functions(a),Cars(cars){}
    bool Failed()const{return bFailed;}
    Result Prepare(const SimRace* race,Reservation& bound){
        if(bFailed||Prepared||!Functions.Complete()||!race||!ReadStatus(race,Before,BeforePenalty)||Before.views!=OldViews||BeforePenalty.penalties!=OldPenalties){bFailed=true;return Result::Invalid;}
        if(!ReserveBound(Cars,Before.pending_contacts,bound))return Result::Capacity;
        if(OldViews>std::numeric_limits<uint64_t>::max()-bound.Views||OldPenalties>std::numeric_limits<uint64_t>::max()-bound.Penalties)return Result::Capacity;
        if(!ViewBuffer.Reserve(bound.Views)||!PenaltyBuffer.Reserve(bound.Penalties))return Result::Capacity;
        Limits=bound;Prepared=true;HaveAfter=false;return Result::Ready;
    }
    void Cancel(){Prepared=false;HaveAfter=false;}
    // Only call after step (or frame 0), with all buffer and recording capacity
    // already reserved. No allocations or recovery by dropping event rows.
    bool ReadAfter(const SimRace* race,Batch& batch){
        if(bFailed||!Prepared||HaveAfter||!ReadStatus(race,After,AfterPenalty)||After.views<OldViews||AfterPenalty.penalties<OldPenalties||After.views-OldViews>ViewBuffer.Capacity()||AfterPenalty.penalties-OldPenalties>PenaltyBuffer.Capacity()||After.views-OldViews>Limits.Views||AfterPenalty.penalties-OldPenalties>Limits.Penalties){bFailed=true;return false;}
        uint32_t written=0;
        if(After.views!=OldViews&&(Functions.Views(race,OldViews,ViewBuffer.Get(),uint32_t(After.views-OldViews),&written)!=SIM_OK||written!=After.views-OldViews)){bFailed=true;return false;}
        written=0;
        if(AfterPenalty.penalties!=OldPenalties&&(Functions.Penalties(race,OldPenalties,PenaltyBuffer.Get(),uint32_t(AfterPenalty.penalties-OldPenalties),&written)!=SIM_OK||written!=AfterPenalty.penalties-OldPenalties)){bFailed=true;return false;}
        RowCount=0;
        if(AfterPenalty.status==Final&&(!HasCommitted||BeforePenalty.status!=Final)){uint32_t status=Disabled;if(Functions.Official(race,Rows.data(),Cars,&RowCount,&status)!=SIM_OK||status!=Final||RowCount!=Cars){bFailed=true;return false;}}
        batch={After.views==OldViews?nullptr:ViewBuffer.Get(),size_t(After.views-OldViews),
            AfterPenalty.penalties==OldPenalties?nullptr:PenaltyBuffer.Get(),size_t(AfterPenalty.penalties-OldPenalties),
            AfterPenalty,RowCount?Rows.data():nullptr,RowCount};HaveAfter=true;return true;
    }
    // Commit only after the recording successfully reduces the batch.
    bool Commit(){if(bFailed||!Prepared||!HaveAfter)return false;OldViews=After.views;OldPenalties=AfterPenalty.penalties;Prepared=false;HaveAfter=false;HasCommitted=true;return true;}
};
}
