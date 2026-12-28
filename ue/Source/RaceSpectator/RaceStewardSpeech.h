#pragma once
#include "RacePenaltyTimeline.h"

namespace RaceStewardSpeech
{
enum Kind:uint32_t{Review=1, Warn=2, Five=3, Ten=4};
struct Candidate {
    uint64_t Id=0, Known=0, Fact=0;
    uint32_t Car=0, Other=0, Cue=0, Rule=0;
};
inline constexpr uint64_t ContactRest=30*60, IncidentRest=12*60, DecisionWindow=45*60;
struct FinalOffer {
    double Quiet=0.,VisibleQuiet=0.;
    bool Said=false;
    bool PresentationReady(bool sealed,bool live,bool visible,bool silent)const{
        return sealed && live && visible && silent && !Said && Quiet>=1.2 && VisibleQuiet>=.4;
    }
    bool Ready(bool sealed,bool live,bool visible,bool silent,double dt){
        if(!sealed || !live || !silent){Quiet=VisibleQuiet=0.;return false;}
        Quiet=std::min(1.2,Quiet+std::clamp(dt,0.,.2));
        VisibleQuiet=visible?std::min(.4,VisibleQuiet+std::clamp(dt,0.,.2)):0.;
        return PresentationReady(sealed,live,visible,silent);
    }
};
// A distinct public event/phase gets one bounded camera opportunity; never a
// repeated cut request just because the same candidate is still eligible.
struct CameraIntent {
    std::array<Candidate,8> Tried{};
    size_t Count=0;
    Candidate Active{};
    uint64_t Until=0;
    static bool Same(const Candidate& a,const Candidate& b){return a.Id==b.Id && (a.Cue==Review)==(b.Cue==Review);}
    void Cancel(){Active={};Until=0;}
    bool Keep(const Candidate& still,uint64_t tick){
        if(!Active.Id || !still.Id || !Same(Active,still) || tick>=Until){Cancel();return false;}
        return true;
    }
    bool Start(const Candidate& c,uint64_t tick){
        if(!c.Id || c.Known>tick || Count>=Tried.size())return false;
        for(size_t i=0;i<Count;++i)if(Same(c,Tried[i]))return false;
        const uint64_t deadline=std::min(tick+12*60,c.Known+DecisionWindow);
        if(deadline<=tick)return false;
        Tried[Count++]=c;Active=c;Until=deadline;return true;
    }
};
class Ledger {
    std::array<Candidate,6> Spoken{};
    std::array<uint64_t,6> SaidAt{};
    std::array<uint64_t,RacePenalty::MaxCars*RacePenalty::MaxCars> Contacts{};
    uint64_t Last=RacePenalty::Missing, Floor=0, Seen=0;
    size_t Count=0;uint32_t Reviews=0,Decisions=0;
    static size_t Pair(uint32_t a,uint32_t b){if(a>b)std::swap(a,b);return a*RacePenalty::MaxCars+b;}
    static bool Recent(uint64_t at,uint64_t now,uint64_t span){return at!=RacePenalty::Missing && (now<at || now-at<span);}
    bool Said(uint64_t id,bool review)const{
        for(size_t i=0;i<Count;++i)if(Spoken[i].Id==id && (Spoken[i].Cue==Review)==review)return true;
        return false;
    }
    bool Eligible(const Candidate& c,uint64_t tick)const{
        if(!c.Id||c.Cue<Review||c.Cue>Ten||c.Known<=Floor||c.Known>tick||c.Fact>tick||c.Car>=RacePenalty::MaxCars||c.Other>=RacePenalty::MaxCars
            ||c.Car==c.Other||Count>=Spoken.size()||Recent(Last,tick,IncidentRest)
            ||(c.Cue==Review?Reviews>=2:Decisions>=4)||Said(c.Id,c.Cue==Review)
            ||Recent(Contacts[Pair(c.Car,c.Other)],tick,ContactRest))return false;
        return true;
    }
public:
    Ledger(){Contacts.fill(RacePenalty::Missing);}
    void Observe(uint64_t t){Seen=std::max(Seen,t);}
    // Real seek/mode switch: never backfill candidates crossed silently, including
    // a rewind across already heard facts. Replay does not reset the race budget.
    void SkipThrough(uint64_t t){Floor=std::max({Floor,Seen,t});Observe(t);}
    bool ContactAllowed(uint32_t a,uint32_t b,uint64_t tick)const{
        if(a>=RacePenalty::MaxCars||b>=RacePenalty::MaxCars||a==b)return false;
        for(size_t i=0;i<Count;++i)
            if(Pair(a,b)==Pair(Spoken[i].Car,Spoken[i].Other)&&Recent(SaidAt[i],tick,ContactRest))return false;
        return true;
    }
    void NoteContact(uint32_t a,uint32_t b,uint64_t tick){
        if(a<RacePenalty::MaxCars&&b<RacePenalty::MaxCars&&a!=b)Contacts[Pair(a,b)]=tick;
    }
    bool Accept(const Candidate& c,uint64_t tick){
        if(!Eligible(c,tick))return false;
        Spoken[Count]=c;SaidAt[Count++]=Last=tick;
        if(c.Cue==Review)++Reviews;else ++Decisions;
        return true;
    }
    // Use only a cursor belonging to the displayed frame. Decisions are recent
    // published facts; a review ceases immediately on its Complete view.
    Candidate Pick(const RacePenalty::Timeline& timeline,const RacePenalty::Cursor& cursor,
                   uint64_t tick,uint32_t visible,uint32_t available,uint64_t onlyId=0,uint32_t onlyCue=0)const{
        if(cursor.FrameTick!=tick||!cursor.Enabled||tick<Seen||Recent(Last,tick,IncidentRest))return {};
        if(Decisions<4)
        {
            for(uint64_t i=cursor.Penalties;i>0;--i){
                const auto* row=timeline.ReadPenalty(cursor,size_t(i-1),tick);if(!row)continue;
                if(tick-row->AvailableFrameTick>DecisionWindow)break;
                const auto& p=row->Value;
                const uint32_t cue=p.seconds==10?Ten:p.seconds==5?Five:p.kind==RacePenalty::Warning?Warn:0;
                if(!cue||!(available&(1u<<cue))||p.car>=RacePenalty::MaxCars||!(visible&(1u<<p.car)))continue;
                // A warning that immediately triggered 5s is one decision, not two.
                if(p.kind==RacePenalty::Warning && i<cursor.Penalties){
                    const auto* following=timeline.ReadPenalty(cursor,size_t(i),tick);
                    if(following&&following->Value.incident_id==p.incident_id&&following->Value.kind==RacePenalty::ThreeWarnings)continue;
                }
                Candidate c{p.incident_id,row->AvailableFrameTick,p.decision_tick,p.car,p.opponent,cue,p.rule};
                if((!onlyId||c.Id==onlyId)&&(!onlyCue||c.Cue==onlyCue)&&Eligible(c,tick))return c;
            }
        }
        if(Reviews<2 && (available&(1u<<Review)))
        {
            for(uint64_t i=cursor.Views;i>0;--i){
                const auto* row=timeline.ReadView(cursor,size_t(i-1),tick);if(!row)continue;
                if(tick-row->AvailableFrameTick>DecisionWindow)break;
                const auto& e=row->Value.event;
                if(row->Value.phase!=RacePenalty::Threshold||e.kind!=RacePenalty::Contact||e.car<0||e.opponent<0
                    ||e.car>=int32_t(RacePenalty::MaxCars)||e.opponent>=int32_t(RacePenalty::MaxCars))continue;
                uint32_t car=uint32_t(e.car),other=uint32_t(e.opponent);
                if(!(visible&(1u<<car)))std::swap(car,other);
                if(!(visible&(1u<<car))||!timeline.InvestigationAt(cursor,e.incident_id,tick))continue;
                Candidate c{e.incident_id,row->AvailableFrameTick,row->Value.observed_tick,car,other,Review,0};
                if((!onlyId||c.Id==onlyId)&&(!onlyCue||c.Cue==onlyCue)&&Eligible(c,tick))return c;
            }
        }
        return {};
    }
};
}
