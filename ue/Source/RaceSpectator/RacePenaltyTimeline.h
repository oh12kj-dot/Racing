#pragma once

// Engine-independent, append-only recording primitives for the ABI-8 steward
// stream. A single writer reserves all capacity BEFORE stepping simulation;
// readers access only immutable published slots through a recorded frame cursor.
#include "../../../crates/sim-ffi/include/sim_ffi.h"
#include <array>
#include <atomic>
#include <cstdint>
#include <cstddef>
#include <cstdlib>
#include <cstring>
#include <limits>
#include <new>
#include <type_traits>
#include <algorithm>

namespace RacePenalty
{
constexpr uint32_t MaxCars=24;
constexpr uint64_t Missing=std::numeric_limits<uint64_t>::max();
constexpr uint32_t Contact=0, Open=1, Threshold=2, Closed=3, Complete=4;
constexpr uint32_t Warning=1, Five=2, Ten=3, ThreeWarnings=4;
constexpr uint32_t Disabled=0, Pending=1, Final=2;
constexpr uint64_t WarningTicks=180, BannerTicks=300;

// CRT calloc/free (not UE's fatal allocation path). Injection enables a real
// failure/retry test. Blocks are never moved, even when the directory grows.
struct Allocator
{
    void* (*Allocate)(size_t,size_t)=std::calloc;
    void (*Free)(void*)=std::free;
};

template<class T, size_t Slots=256> class ChunkStore
{
    static_assert(std::is_trivially_destructible<T>::value,"recording values must not own allocations");
    static_assert(alignof(T)<=alignof(std::max_align_t),"allocator alignment");
    static constexpr size_t DirectorySize=256, PageSize=256;
    using Page=T*[PageSize];
    std::array<Page*,DirectorySize> Pages{};
    Allocator Memory;
    size_t Allocated=0, Written=0;
    std::atomic<size_t> Published{0};
    T* Slot(size_t i) const {const size_t c=i/Slots;return &(*Pages[c/PageSize])[c%PageSize][i%Slots];}
public:
    static constexpr size_t MaxItems=DirectorySize*PageSize*Slots;
    explicit ChunkStore(Allocator a={}):Memory(a){}
    ~ChunkStore(){for(auto* page:Pages)if(page){for(auto* block:*page)if(block)Memory.Free(block);Memory.Free(page);}}
    ChunkStore(const ChunkStore&)=delete;ChunkStore& operator=(const ChunkStore&)=delete;
    // The caller owns the write cursor. A failed reserve never changes it or any
    // published count; any newly allocated blocks remain ready for a retry.
    bool Reserve(size_t extra){
        if(extra>MaxItems-Written)return false;
        const size_t need=(Written+extra+Slots-1)/Slots;
        while(Allocated<need){const size_t page=Allocated/PageSize,index=Allocated%PageSize;
            if(!Pages[page]){Pages[page]=static_cast<Page*>(Memory.Allocate(1,sizeof(Page)));if(!Pages[page])return false;}
            auto& block=(*Pages[page])[index];
            if(!block){block=static_cast<T*>(Memory.Allocate(Slots,sizeof(T)));if(!block)return false;}
            ++Allocated;
        }return true;
    }
    size_t SizeWritten()const{return Written;}
    size_t Capacity()const{return Allocated*Slots;}
    size_t SizePublished()const{return Published.load(std::memory_order_acquire);}
    T* BeginReserved(){return Written<Capacity()?new(Slot(Written)) T{}:nullptr;}
    bool CommitReserved(){if(Written>=Capacity())return false;++Written;return true;}
    bool PushReserved(const T& value){if(Written>=Capacity())return false;new(Slot(Written)) T(value);++Written;return true;}
    void Publish(){Published.store(Written,std::memory_order_release);}
    const T* Read(size_t i)const{return i<SizePublished()?Slot(i):nullptr;}
    // Writer-only; never use for reader-visible mutable data.
    T* WriterAt(size_t i){return i<Written?Slot(i):nullptr;}
};

struct Cursor
{
    uint64_t FrameTick=Missing;
    uint64_t Epoch=Missing;
    uint64_t Views=0, Penalties=0;
    bool Enabled=false;
};
struct TimedView { uint64_t AvailableFrameTick=0; SimIncidentView Value{}; };
struct TimedPenalty { uint64_t AvailableFrameTick=0; SimPenaltyEvent Value{}; };
struct CarMarks { uint32_t Investigations=0, Seconds=0, RemainingWarnings=0; uint64_t WarningTick=Missing; };
struct FrameState
{
    uint64_t AvailableFrameTick=0;
    uint32_t CarCount=0, OfficialStatus=Pending;
    uint64_t PendingContacts=0, Investigations=0, BannerIndex=Missing;
    std::array<CarMarks,MaxCars> Cars{};
    std::array<SimOfficialRow,MaxCars> OfficialRows{};
};
// The writer seals only when its last frame was published successfully and
// the normal field-finish tail and current adjudications are complete. A
// historical (temporarily Final) cursor must never commit irreversible points.
inline bool CanSealOfficial(const FrameState* state,bool workerComplete,int64_t frame,int64_t published){
    return state&&state->OfficialStatus==Final&&workerComplete&&published>0&&frame==published-1;
}
struct MarkDisplay { bool Investigation=false, WarningVisible=false; uint32_t Seconds=0; };
inline MarkDisplay MarksAt(const FrameState& s,uint32_t car,uint64_t shown){
    if(car>=s.CarCount||shown<s.AvailableFrameTick)return {};
    const auto& m=s.Cars[car];return {m.Investigations!=0,m.WarningTick!=Missing&&shown>=m.WarningTick&&shown-m.WarningTick<WarningTicks,m.Seconds};
}
struct Reservation { size_t Views=0,Penalties=0,NewIds=0; };
// All currently pending contacts may complete this tick. Every possible new
// pair may open and enter investigation; old pairs may close, and each vehicle
// has four non-contact interval kinds. Overreserve rather than lose an update.
inline bool ReserveBound(uint32_t n,uint64_t pending,Reservation& out){
    if(!n||n>MaxCars)return false;
    const uint64_t pairs=uint64_t(n)*(n-1)/2,cars=4ull*n;
    if(pending>std::numeric_limits<size_t>::max()/4-4*pairs-2*cars)return false;
    out={size_t(3*pairs+pending+2*cars),size_t(2*pending),size_t(pairs+cars)};return true;
}

class Timeline
{
    struct IncidentState
    {
        uint64_t Start=0,LastObserved=0,DecisionTick=Missing,ThresholdTick=Missing;
        uint32_t Kind=0; int32_t Car=-1,Opp=-1; uint8_t Phase=0; uint8_t Sanctions=0;
        uint32_t LastSanctionKind=0,SanctionCar=MaxCars,SanctionRule=0;
    };
    ChunkStore<TimedView> ViewStore;
    ChunkStore<TimedPenalty> PenaltyStore;
    ChunkStore<FrameState,32> Epochs;
    ChunkStore<IncidentState> Ids;
    FrameState Current{};
    uint64_t LastFrame=Missing, LastViewTick=0, LastPenaltyTick=0, ContactCount=0, CompletedContacts=0;
    bool bFailed=false, bReserved=false;
    Reservation Reserved{};
    bool Fail(){bFailed=true;bReserved=false;return false;}
    bool CarValid(int32_t c)const{return c>=0&&uint32_t(c)<Current.CarCount;}
    static bool Later(uint64_t seen,uint64_t frame){return seen>frame;}
    bool ApplyView(uint64_t available,const SimIncidentView& v){
        const auto& e=v.event;
        if(!e.incident_id||e.incident_id>std::numeric_limits<size_t>::max()||Later(v.observed_tick,available)||v.observed_tick<LastViewTick||e.start_tick>v.observed_tick||!CarValid(e.car)||e.kind>4)return false;
        if(e.kind==Contact&&(!CarValid(e.opponent)||e.car>=e.opponent))return false;
        if(e.kind!=Contact&&e.opponent!=-1)return false;
        LastViewTick=v.observed_tick;
        auto* item=Ids.WriterAt(size_t(e.incident_id-1));
        if(v.phase==Open){
            if(item||e.incident_id!=Ids.SizeWritten()+1||v.observed_tick!=e.start_tick)return false;
            IncidentState init{};init.Start=e.start_tick;init.LastObserved=v.observed_tick;init.Kind=e.kind;init.Car=e.car;init.Opp=e.opponent;init.Phase=Open;
            if(!Ids.PushReserved(init))return false;if(e.kind==Contact)++ContactCount;
        }else{
            if(!item||item->Start!=e.start_tick||item->Kind!=e.kind||item->Car!=e.car||item->Opp!=e.opponent||item->LastObserved>v.observed_tick||item->Phase==Complete)return false;
            if(v.phase==Threshold){
                if(item->Kind!=Contact||item->Phase!=Open||e.threshold_tick!=v.observed_tick)return false;
                item->ThresholdTick=v.observed_tick;++Current.Cars[e.car].Investigations;++Current.Cars[e.opponent].Investigations;
            }else if(v.phase==Closed){
                if(item->Kind!=Contact||(item->Phase!=Threshold&&item->Phase!=Open)||e.end_tick==Missing||e.end_tick>v.observed_tick||v.observed_tick-e.end_tick!=61)return false;
            }else if(v.phase==Complete){
                if(item->Kind==Contact){
                    if(item->Phase!=Closed||e.end_tick==Missing||e.end_tick>v.observed_tick||v.observed_tick-e.end_tick<61||v.observed_tick-e.start_tick<600||e.threshold_tick!=item->ThresholdTick)return false;
                    if(item->ThresholdTick!=Missing){auto& a=Current.Cars[e.car].Investigations;auto& b=Current.Cars[e.opponent].Investigations;if(!a||!b)return false;--a;--b;}
                    item->DecisionTick=v.observed_tick;if(!ContactCount)return false;--ContactCount;++CompletedContacts;
                }else if(item->Phase!=Open)return false;
            }else{return false;}
            item->LastObserved=v.observed_tick;item->Phase=uint8_t(v.phase);
        }
        return ViewStore.PushReserved({available,v});
    }
    bool ApplyPenalty(uint64_t available,const SimPenaltyEvent& p){
        if(!p.incident_id||p.incident_id>std::numeric_limits<size_t>::max()||p.car>=Current.CarCount||p.opponent>=Current.CarCount||p.car==p.opponent||Later(p.decision_tick,available)||p.decision_tick<LastPenaltyTick)return false;
        auto* item=Ids.WriterAt(size_t(p.incident_id-1));
        if(!item||item->Kind!=Contact||item->Phase!=Complete||item->DecisionTick!=p.decision_tick||item->ThresholdTick==Missing)return false;
        if(!((int32_t(p.car)==item->Car&&int32_t(p.opponent)==item->Opp)||(int32_t(p.opponent)==item->Car&&int32_t(p.car)==item->Opp)))return false;
        if((p.rule!=1&&p.rule!=3&&p.rule!=4&&p.rule!=5)||p.reason!=(p.kind==ThreeWarnings?Warning:p.kind))return false;
        auto& car=Current.Cars[p.car];
        if(p.kind==Warning){if(p.seconds||item->Sanctions||car.RemainingWarnings>=3)return false;++car.RemainingWarnings;car.WarningTick=p.decision_tick;}
        else if(p.kind==ThreeWarnings){if(p.seconds!=5||item->Sanctions!=1||item->LastSanctionKind!=Warning||item->SanctionCar!=p.car||item->SanctionRule!=p.rule||car.RemainingWarnings!=3)return false;car.RemainingWarnings=0;}
        else if(p.kind==Five||p.kind==Ten){if(item->Sanctions||p.seconds!=(p.kind==Five?5u:10u))return false;}
        else return false;
        if(p.seconds>std::numeric_limits<uint32_t>::max()-car.Seconds)return false;
        car.Seconds+=p.seconds;
        ++item->Sanctions;item->LastSanctionKind=p.kind;item->SanctionCar=p.car;item->SanctionRule=p.rule;LastPenaltyTick=p.decision_tick;
        if(p.seconds)Current.BannerIndex=PenaltyStore.SizeWritten();
        return PenaltyStore.PushReserved({available,p});
    }
    bool ValidateOfficial(const SimOfficialRow* rows,size_t count,uint64_t frame){
        if(!rows||count!=Current.CarCount)return false;
        uint32_t cars=0,original=0;
        for(size_t i=0;i<count;++i){const auto& r=rows[i];
            if(r.car>=Current.CarCount||r.position!=i+1||!r.original_position||r.original_position>count||r.penalty_seconds!=Current.Cars[r.car].Seconds||r.remaining_warnings!=Current.Cars[r.car].RemainingWarnings)return false;
            if((cars&(1u<<r.car))||(original&(1u<<(r.original_position-1))))return false;
            if(r.checker_tick!=Missing&&(r.checker_tick>frame||!(r.within_tick>=0.&&r.within_tick<=1.)))return false;
            cars|=1u<<r.car;original|=1u<<(r.original_position-1);
        }return true;
    }
public:
    explicit Timeline(uint32_t cars,Allocator a={}):ViewStore(a),PenaltyStore(a),Epochs(a),Ids(a){Current.CarCount=cars;bFailed=!cars||cars>MaxCars;}
    bool Failed()const{return bFailed;}
    uint64_t ViewsWritten()const{return ViewStore.SizeWritten();}
    uint64_t PenaltiesWritten()const{return PenaltyStore.SizeWritten();}
    bool ReserveTick(Reservation r){
        if(bFailed||bReserved)return false;
        if(!ViewStore.Reserve(r.Views)||!PenaltyStore.Reserve(r.Penalties)||!Epochs.Reserve(1)||!Ids.Reserve(r.NewIds))return false;
        Reserved=r;bReserved=true;return true;
    }
    void CancelReservation(){bReserved=false;}
    // After successful simulation step, all inputs are complete for this frame.
    // Invalid post-step evidence permanently stops publication; no false final.
    bool Record(uint64_t frame,const SimIncidentView* views,size_t nv,const SimPenaltyEvent* penalties,size_t np,const SimPenaltyStatus& status,const SimOfficialRow* official,size_t no,Cursor& out){
        if(bFailed||!bReserved||nv>Reserved.Views||np>Reserved.Penalties||(nv&&!views)||(np&&!penalties)||frame==Missing||(LastFrame!=Missing&&frame!=LastFrame+1))return Fail();
        if(status.status!=Pending&&status.status!=Final)return Fail();
        if(status.penalties!=PenaltyStore.SizeWritten()+np)return Fail();
        const auto old=Current.OfficialStatus;
        for(size_t i=0;i<nv;++i)if(!ApplyView(frame,views[i]))return Fail();
        for(size_t i=0;i<np;++i)if(!ApplyPenalty(frame,penalties[i]))return Fail();
        uint64_t total=0;for(size_t c=0;c<Current.CarCount;++c){total+=Current.Cars[c].Investigations;if(Current.Cars[c].RemainingWarnings>=3)return Fail();}
        if(total%2||total/2!=status.investigations||ContactCount!=status.pending_contacts||CompletedContacts!=status.rulings)return Fail();
        if(status.status==Final&&(status.pending_contacts||status.investigations))return Fail();
        const bool statusChanged=old!=status.status||Current.PendingContacts!=status.pending_contacts||Current.Investigations!=status.investigations;
        if(status.status==Final){
            if(old!=Final||no){if(!ValidateOfficial(official,no,frame))return Fail();
                if(old==Final){for(size_t i=0;i<no;++i){const auto& a=Current.OfficialRows[i];const auto& b=official[i];
                    if(a.car!=b.car||a.original_position!=b.original_position||a.position!=b.position||a.laps!=b.laps||a.checker_tick!=b.checker_tick||
                        (a.checker_tick!=Missing&&a.within_tick!=b.within_tick)||a.penalty_seconds!=b.penalty_seconds||a.remaining_warnings!=b.remaining_warnings)return Fail();}}
                std::copy(official,official+no,Current.OfficialRows.begin());}
            else if(np)return Fail(); // a final result cannot change unobserved
        }else {if(no)return Fail();Current.OfficialRows={};}
        Current.OfficialStatus=status.status;Current.PendingContacts=status.pending_contacts;Current.Investigations=status.investigations;
        if(nv||np||statusChanged||LastFrame==Missing){Current.AvailableFrameTick=frame;if(!Epochs.PushReserved(Current))return Fail();}
        LastFrame=frame;bReserved=false;
        out={frame,Epochs.SizeWritten()-1,ViewStore.SizeWritten(),PenaltyStore.SizeWritten(),true};return true;
    }
    // Call before publishing the matching FSimFrame. A reader uses only the
    // cursor in an acquire-loaded frame, never standalone latest-store counts.
    void Publish(){if(!bFailed){ViewStore.Publish();PenaltyStore.Publish();Epochs.Publish();}}
    const FrameState* Read(const Cursor& c,uint64_t shown)const{
        if(!c.Enabled||c.FrameTick!=shown||c.Epoch==Missing)return nullptr;
        const auto* s=Epochs.Read(size_t(c.Epoch));return s&&s->AvailableFrameTick<=shown?s:nullptr;
    }
    const TimedView* ReadView(const Cursor& c,size_t index,uint64_t shown)const{
        if(!c.Enabled||c.FrameTick!=shown||index>=c.Views)return nullptr;
        const auto* v=ViewStore.Read(index);return v&&v->AvailableFrameTick<=shown&&v->Value.observed_tick<=shown?v:nullptr;
    }
    bool InvestigationAt(const Cursor& c,uint64_t id,uint64_t shown)const{
        if(!c.Enabled||c.FrameTick!=shown||id==0)return false;
        for(uint64_t i=c.Views;i>0;--i){
            const auto* v=ReadView(c,size_t(i-1),shown);
            if(!v||v->Value.event.incident_id!=id)continue;
            if(v->Value.phase==Complete)return false;
            if(v->Value.phase==Threshold)return true;
            if(v->Value.phase==Open)return false;
        }
        return false;
    }
    const TimedPenalty* ReadPenalty(const Cursor& c,size_t index,uint64_t shown)const{
        if(!c.Enabled||c.FrameTick!=shown||index>=c.Penalties)return nullptr;
        const auto* p=PenaltyStore.Read(index);return p&&p->AvailableFrameTick<=shown&&p->Value.decision_tick<=shown?p:nullptr;
    }
    const TimedPenalty* BannerAt(const Cursor& c,uint64_t shown)const{
        const auto* s=Read(c,shown);if(!s||s->BannerIndex==Missing)return nullptr;
        const auto* p=ReadPenalty(c,size_t(s->BannerIndex),shown);return p&&shown-p->Value.decision_tick<BannerTicks?p:nullptr;
    }
};
}
