// No engine, no race or assets. Tests the actual header-only recording adapter.
#include "RacePenaltyAbi.h"
#include "RaceStrategyAbi.h"
#include "RacePersonaPolicy.h"
#include "RaceStewardSpeech.h"
#include <cassert>
#include <cstdio>
#include <thread>
#include <vector>
#include <fstream>
#include <string>
#include <map>
#include <sstream>
using namespace RacePenalty;

static SimIncidentEvent Event(uint64_t id,uint64_t t){
    SimIncidentEvent e{};e.incident_id=id;e.kind=Contact;e.car=0;e.opponent=1;e.start_tick=t;e.earliest_start_tick=t;
    e.end_tick=e.latest_end_tick=e.threshold_tick=e.peak_tick=e.fastest_tick=Missing;e.initial_substep=e.peak_substep=e.fastest_substep=-1;return e;
}
static SimPenaltyEvent Sanction(uint64_t id,uint64_t tick,uint32_t kind,uint32_t seconds){
    SimPenaltyEvent p{};p.incident_id=id;p.decision_tick=tick;p.car=0;p.opponent=1;p.kind=kind;p.seconds=seconds;p.rule=3;p.reason=kind==ThreeWarnings?Warning:kind;return p;
}
static SimPenaltyStatus Status(uint32_t state,uint64_t sanctions,uint64_t complete,uint64_t investigation,uint64_t pending){
    SimPenaltyStatus s{};s.status=state;s.penalties=sanctions;s.rulings=complete;s.investigations=investigation;s.pending_contacts=pending;return s;
}
static std::array<SimOfficialRow,2> Official(){
    SimOfficialRow a{},b{};a.car=1;a.position=1;a.original_position=2;a.laps=5;a.checker_tick=2400;a.within_tick=0.2;
    b.car=0;b.position=2;b.original_position=1;b.laps=5;b.checker_tick=2390;b.within_tick=0.1;b.penalty_seconds=5;return {a,b};
}
static void TimelineTest(){
    Timeline timeline(2);std::vector<Cursor> frames;
    uint64_t sanctions=0,complete=0,active=0,pending=0;bool final=false;
    auto official=Official();
    for(uint64_t frame=0;frame<=3002;++frame){
        Reservation bound{};assert(ReserveBound(2,pending,bound));assert(timeline.ReserveTick(bound));
        std::array<SimIncidentView,2> views{};std::array<SimPenaltyEvent,2> ps{};size_t nv=0,np=0;
        uint64_t t=frame?frame-1:Missing;
        for(uint64_t id=1;id<=3;++id){const uint64_t start=(id-1)*1000;
            auto e=Event(id,start);
            if(t==start){views[nv++]={t,Open,e};e.threshold_tick=t;views[nv++]={t,Threshold,e};++pending;++active;}
            else if(t==start+61){e.end_tick=start;e.threshold_tick=start;views[nv++]={t,Closed,e};}
            else if(t==start+600){e.end_tick=start;e.threshold_tick=start;views[nv++]={t,Complete,e};--pending;--active;++complete;
                ps[np++]=Sanction(id,t,Warning,0);++sanctions;
                if(id==3){ps[np++]=Sanction(id,t,ThreeWarnings,5);++sanctions;final=true;}
            }
        }
        if(t==3000){auto e=Event(4,t);views[nv++]={t,Open,e};++pending;final=false;}
        Cursor cursor{};auto s=Status(final?Final:Pending,sanctions,complete,active,pending);
        assert(timeline.Record(frame,nv?views.data():nullptr,nv,np?ps.data():nullptr,np,s,final?official.data():nullptr,final?2:0,cursor));
        // Before release-publish, a new epoch/event cannot be read; an existing
        // old epoch may be read through the old cursor only, not through a later frame.
        if(frame==1)assert(timeline.ReadView(cursor,0,frame)==nullptr);
        timeline.Publish();frames.push_back(cursor);
        const auto* state=timeline.Read(cursor,frame);assert(state);
        if(frame==0)assert(state->Cars[0].Investigations==0&&cursor.Views==0);
        if(frame==1){assert(state->Cars[0].Investigations==1);assert(timeline.ReadView(cursor,0,frame)->Value.observed_tick==0);assert(timeline.ReadView(cursor,0,0)==nullptr);}
        if(frame==601){assert(!MarksAt(*state,0,frame).Investigation);assert(MarksAt(*state,0,frame).WarningVisible);}
        if(frame==780)assert(!MarksAt(*state,0,frame).WarningVisible);
        if(frame==2601){assert(state->OfficialStatus==Final);assert(state->Cars[0].Seconds==5);assert(state->Cars[0].RemainingWarnings==0);assert(timeline.BannerAt(cursor,frame)->Value.kind==ThreeWarnings);}
        if(frame==2900)assert(!timeline.BannerAt(cursor,frame));
        if(frame==3001){assert(state->OfficialStatus==Pending&&state->OfficialRows[0].checker_tick==0);}
    }
    // Seeking back after every future update has been published cannot leak them.
    assert(timeline.Read(frames[0],0)->Cars[0].Seconds==0);
    assert(!timeline.InvestigationAt(frames[0],1,0));assert(timeline.InvestigationAt(frames[1],1,1));
    assert(timeline.InvestigationAt(frames[600],1,600));assert(!timeline.InvestigationAt(frames[601],1,601));
    assert(!timeline.InvestigationAt(frames[1001],1,1001));assert(timeline.InvestigationAt(frames[1001],2,1001));
    assert(!timeline.InvestigationAt(frames[1001],2,1000));
    assert(timeline.ReadPenalty(frames[1601],2,1601)==nullptr);
    assert(timeline.Read(frames[601],601)->Cars[0].Seconds==0);
    assert(timeline.Read(frames[2601],2601)->OfficialStatus==Final);
    assert(timeline.Read(frames[2601],2600)==nullptr);
    assert(timeline.Read(frames[3001],3001)->OfficialStatus==Pending);
}
static void StewardSpeechPolicy(){
    using RaceStewardSpeech::Ledger;using RaceStewardSpeech::Candidate;
    RaceStewardSpeech::FinalOffer final;
    assert(!final.Ready(false,true,true,true,10.)); // no future official result
    assert(!final.Ready(true,true,true,false,10.)); // still playing
    for(int i=0;i<7;++i)assert(!final.Ready(true,true,false,true,.2)); // camera off
    assert(!final.Ready(true,true,true,true,.2)); // actual shot needs settling
    assert(final.Ready(true,true,true,true,.2)); // same final tick, visible now
    assert(final.PresentationReady(true,true,true,true));
    assert(!final.PresentationReady(false,true,true,true));
    assert(!final.PresentationReady(true,false,true,true));
    assert(!final.PresentationReady(true,true,false,true));
    assert(!final.PresentationReady(true,true,true,false));
    final.Said=true;assert(!final.Ready(true,true,true,true,.2)); // not repeated
    RaceStewardSpeech::CameraIntent camera;
    Candidate future{1,100,99,0,1,RaceStewardSpeech::Review,0};
    assert(!camera.Start(future,99));assert(camera.Start(future,100));
    assert(camera.Keep(future,101));assert(!camera.Keep(future,100+12*60));
    assert(!camera.Start(future,100+12*60)); // no repeated cut request
    Candidate decision{1,800,799,0,1,RaceStewardSpeech::Warn,3};
    assert(camera.Start(decision,800));camera.Cancel();assert(!camera.Start(decision,801));
    Ledger speech;
    Candidate review{1,1,0,0,1,RaceStewardSpeech::Review,0};
    assert(speech.Accept(review,1));
    assert(!speech.Accept(review,1000)); // same phase never repeated
    assert(!speech.ContactAllowed(1,0,1800));assert(speech.ContactAllowed(1,0,1801));
    Candidate warning{1,601,600,0,1,RaceStewardSpeech::Warn,3};
    assert(!speech.Accept(warning,601));assert(speech.Accept(warning,721)); // incident rest
    speech.NoteContact(2,3,1000);
    Candidate five{2,1100,1099,2,3,RaceStewardSpeech::Five,4};
    assert(!speech.Accept(five,2799));assert(speech.Accept(five,2800));
    speech.SkipThrough(3000);
    Candidate ten{3,2900,2899,1,2,RaceStewardSpeech::Ten,1};
    assert(!speech.Accept(ten,3100)); // skipped/rewind never backfilled
    ten.Known=3101;ten.Fact=3100;assert(speech.Accept(ten,3520));
    Candidate another{4,4000,3999,1,2,RaceStewardSpeech::Warn,4};
    assert(speech.Accept(another,4240));
    Candidate over{5,5000,4999,1,2,RaceStewardSpeech::Warn,4};
    assert(!speech.Accept(over,5000)); // 4 decision limit
    Candidate rev2{6,5100,5099,4,5,RaceStewardSpeech::Review,0};
    assert(speech.Accept(rev2,5100));Candidate rev3{7,5800,5799,4,5,RaceStewardSpeech::Review,0};
    assert(!speech.Accept(rev3,5820)); // 2 review cap
}
static void SealOfficialAfterNormalEnd(){
    FrameState final{},pending{};final.OfficialStatus=Final;pending.OfficialStatus=Pending;
    assert(!CanSealOfficial(&final,false,100,101)); // provisional Final, worker still tailing or interrupted
    assert(!CanSealOfficial(&final,true,100,102)); // past Final must not save future result
    assert(!CanSealOfficial(&pending,true,101,102)); // later contact invalidated prior Final
    assert(!CanSealOfficial(nullptr,true,101,102));
    assert(CanSealOfficial(&final,true,101,102)); // exactly the sealed current Final
}
static void DelayedThresholdReplay(){
    Timeline timeline(2); Cursor before{},start{},threshold{},done{};
    Reservation bound{};
    assert(ReserveBound(2,0,bound));assert(timeline.ReserveTick(bound));
    assert(timeline.Record(0,nullptr,0,nullptr,0,Status(Pending,0,0,0,0),nullptr,0,before));timeline.Publish();
    auto e=Event(1,0);SimIncidentView open{0,Open,e};
    assert(ReserveBound(2,0,bound));assert(timeline.ReserveTick(bound));
    assert(timeline.Record(1,&open,1,nullptr,0,Status(Pending,0,0,0,1),nullptr,0,start));timeline.Publish();
    for(uint64_t f=2;f<=20;++f){Cursor c{};assert(ReserveBound(2,1,bound));assert(timeline.ReserveTick(bound));assert(timeline.Record(f,nullptr,0,nullptr,0,Status(Pending,0,0,0,1),nullptr,0,c));timeline.Publish();}
    e.threshold_tick=20;SimIncidentView late{20,Threshold,e};
    assert(ReserveBound(2,1,bound));assert(timeline.ReserveTick(bound));
    assert(timeline.Record(21,&late,1,nullptr,0,Status(Pending,0,0,1,1),nullptr,0,threshold));timeline.Publish();
    assert(!timeline.InvestigationAt(start,1,1));assert(timeline.InvestigationAt(threshold,1,21));
    for(uint64_t f=22;f<=81;++f){Cursor c{};assert(ReserveBound(2,1,bound));assert(timeline.ReserveTick(bound));assert(timeline.Record(f,nullptr,0,nullptr,0,Status(Pending,0,0,1,1),nullptr,0,c));timeline.Publish();}
    e.end_tick=20;SimIncidentView close{81,Closed,e};
    assert(timeline.ReserveTick(bound));assert(timeline.Record(82,&close,1,nullptr,0,Status(Pending,0,0,1,1),nullptr,0,done));timeline.Publish();
    assert(timeline.InvestigationAt(done,1,82));
    assert(!timeline.InvestigationAt(start,1,1)); // late threshold must not appear on early footage
}
static int allowed=0;
static void* FailAllocation(size_t n,size_t s){return allowed-- >0?std::calloc(n,s):nullptr;}
static void FreeAllocation(void* p){std::free(p);}
static void CapacityAndReaders(){
    ChunkStore<uint64_t,4> store({FailAllocation,FreeAllocation});
    allowed=1;assert(!store.Reserve(1));assert(store.SizeWritten()==0&&store.SizePublished()==0);
    allowed=2;assert(store.Reserve(1));assert(store.PushReserved(11));store.Publish();const uint64_t* first=store.Read(0);assert(first&&*first==11);
    allowed=0;assert(!store.Reserve(8));assert(*first==11&&store.SizePublished()==1);
    allowed=4096;
    std::atomic<bool> stop{false},ready{false};std::thread reader([&]{ready.store(true);while(!stop.load()){const auto n=store.SizePublished();assert(store.Read(0)==first);for(size_t i=0;i<n;++i){auto* v=store.Read(i);assert(v&&*v==11+i);}}});
    while(!ready.load())std::this_thread::yield();
    // Allocate new chunks and a new directory page WHILE the reader observes
    // the previous published ranges, not only before starting the reader.
    for(uint64_t i=1;i<=2000;++i){assert(store.Reserve(1));assert(store.PushReserved(11+i));store.Publish();}
    stop.store(true);reader.join();assert(store.Read(0)==first&&*first==11&&store.SizePublished()==2001);
    Timeline t(2,{FailAllocation,FreeAllocation});Reservation r{};assert(ReserveBound(2,0,r));allowed=0;assert(!t.ReserveTick(r));assert(!t.Failed());allowed=100;assert(t.ReserveTick(r));Cursor c{};assert(t.Record(0,nullptr,0,nullptr,0,Status(Pending,0,0,0,0),nullptr,0,c));t.Publish();assert(t.Read(c,0));
}
static void InvalidEvidence(){
    Timeline t(2);Reservation r{};assert(ReserveBound(2,0,r));assert(t.ReserveTick(r));Cursor c{};assert(t.Record(0,nullptr,0,nullptr,0,Status(Pending,0,0,0,0),nullptr,0,c));t.Publish();
    assert(t.ReserveTick(r));auto e=Event(1,100);SimIncidentView v{100,Open,e};Cursor future{};assert(!t.Record(1,&v,1,nullptr,0,Status(Pending,0,0,0,1),nullptr,0,future));assert(t.Failed());t.Publish();assert(t.Read(c,0)&&!t.Read(future,1));
    Timeline final(2);assert(final.ReserveTick(r));auto rows=Official();assert(!final.Record(0,nullptr,0,nullptr,0,Status(Final,0,0,0,1),rows.data(),2,c));
}
static SimIncidentStatus mock_incident{};static SimPenaltyStatus mock_penalty{};static std::array<SimIncidentView,2> mock_views{};
static int32_t MockCreate(const char*,const char*,const char*,const SimRaceSetupV2*,uint32_t,uint64_t,uint32_t,uint32_t,SimRace**){return SIM_OK;}
static int32_t MockIncidents(const SimRace*,SimIncidentEvent*,uint32_t,uint32_t* n){*n=0;return SIM_OK;}
static int32_t MockViews(const SimRace*,uint64_t offset,SimIncidentView* o,uint32_t cap,uint32_t* n){assert(offset<=mock_incident.views);*n=uint32_t(std::min<uint64_t>(cap,mock_incident.views-offset));std::copy_n(mock_views.data()+offset,*n,o);return SIM_OK;}
static int32_t MockIncidentStatus(const SimRace*,SimIncidentStatus* out){*out=mock_incident;return SIM_OK;}
static int32_t MockPenalties(const SimRace*,uint64_t,SimPenaltyEvent*,uint32_t,uint32_t* n){*n=0;return SIM_OK;}
static int32_t MockOfficial(const SimRace*,SimOfficialRow*,uint32_t,uint32_t* n,uint32_t* s){*n=0;*s=Pending;return SIM_OK;}
static int32_t MockPenaltyStatus(const SimRace*,SimPenaltyStatus* out){*out=mock_penalty;return SIM_OK;}
static void* Resolve(const char* name){
#define RESOLVE(fn, mock) if(std::strcmp(name,#fn)==0)return reinterpret_cast<void*>(&mock);
    RESOLVE(sim_race_create_from_setup_with_options,MockCreate) RESOLVE(sim_race_incidents,MockIncidents) RESOLVE(sim_race_incident_views_from,MockViews)
    RESOLVE(sim_race_incident_status,MockIncidentStatus) RESOLVE(sim_race_penalties_from,MockPenalties) RESOLVE(sim_race_official_classification,MockOfficial) RESOLVE(sim_race_penalty_status,MockPenaltyStatus)
#undef RESOLVE
    return nullptr;
}
static void StrategyAbiTest(){
    using S=RaceStrategy::Api; S api;
    for(uint32_t v=7;v<=9;++v){
        assert(RacePersonaPolicy::AcceptAbi(v,10));
        assert(api.Load(v,[](const char*)->void*{assert(false);return nullptr;})==S::Mode::Legacy);
        assert(!api.Complete()&&RaceStrategy::DecideLaunch(S::Mode::Legacy,false,true)==RaceStrategy::LaunchDecision::Legacy);
        assert(RaceStrategy::DecideLaunch(S::Mode::Legacy,true,true)==RaceStrategy::LaunchDecision::Unsupported);
    }
    assert(RacePersonaPolicy::AcceptAbi(10,10)&&!RacePersonaPolicy::AcceptAbi(11,10));
    for(uint32_t v=8;v<=10;++v){
        assert(RacePersonaPolicy::Available(v,10,true,true,true,true,true));
        assert(!RacePersonaPolicy::Available(v,10,true,true,false,true,true));
    }
    auto Complete=[](const char*)->void*{static int fake;return &fake;};
    assert(api.Load(10,Complete)==S::Mode::Ready&&api.Complete());
    assert(RaceStrategy::DecideLaunch(S::Mode::Ready,false,true)==RaceStrategy::LaunchDecision::Legacy);
    assert(RaceStrategy::DecideLaunch(S::Mode::Ready,true,true)==RaceStrategy::LaunchDecision::Enabled);
    assert(RaceStrategy::DecideLaunch(S::Mode::Ready,true,false)==RaceStrategy::LaunchDecision::Unsupported);
    for(const char* Missing:{"sim_race_create_from_setup_with_strategy","sim_race_strategy_status","sim_race_strategy_events"}){
        assert(api.Load(10,[&](const char* n){return std::strcmp(n,Missing)==0?nullptr:Complete(n);})==S::Mode::Incompatible);
        assert(RaceStrategy::DecideLaunch(S::Mode::Incompatible,false,true)==RaceStrategy::LaunchDecision::Incompatible);
    }
    assert(api.Load(11,Complete)==S::Mode::Ready&&api.Complete());
    assert(api.Load(12,Complete)==S::Mode::Ready&&api.Complete());
    assert(api.Load(13,Complete)==S::Mode::Ready&&api.Complete());
    assert(api.Load(14,Complete)==S::Mode::Ready&&api.Complete());
    assert(api.Load(15,Complete)==S::Mode::Incompatible&&!api.Complete());
    RacePenalty::Api penalty;
    assert(penalty.Load(9,Resolve)==RacePenalty::Api::Mode::Ready);
    assert(penalty.Load(10,Resolve)==RacePenalty::Api::Mode::Ready);
    assert(penalty.Load(11,Resolve)==RacePenalty::Api::Mode::Ready);
    assert(RacePersonaPolicy::AcceptAbi(11,11));
    assert(penalty.Load(10,[](const char* n){return std::strcmp(n,"sim_race_official_classification")==0?nullptr:Resolve(n);})==RacePenalty::Api::Mode::Incompatible);
}
static void AbiTest(){
    Api api;assert(api.Load(7,Resolve)==Api::Mode::Legacy&&!api.Complete());assert(api.Load(6,Resolve)==Api::Mode::Incompatible);
    assert(api.Load(9,[](const char* n){return std::strcmp(n,"sim_race_penalty_status")==0?nullptr:Resolve(n);})==Api::Mode::Incompatible);
    assert(api.Load(8,Resolve)==Api::Mode::Legacy);assert(api.Load(9,Resolve)==Api::Mode::Ready&&api.Complete());
    assert(DecideLaunch(Api::Mode::Legacy,false,true)==LaunchDecision::Legacy);
    assert(DecideLaunch(Api::Mode::Legacy,true,true)==LaunchDecision::Unsupported);
    assert(DecideLaunch(Api::Mode::Ready,false,true)==LaunchDecision::Legacy);
    assert(DecideLaunch(Api::Mode::Ready,true,false)==LaunchDecision::Unsupported);
    assert(DecideLaunch(Api::Mode::Ready,true,true)==LaunchDecision::Enabled);
    assert(DecideLaunch(Api::Mode::Incompatible,false,true)==LaunchDecision::Incompatible);
    // Same desktop flags, independent mode transitions. Legacy direct spectator
    // remains unsupported; a garage/test drive does not request either feature.
    const bool requested=true;
    assert(DecideLaunch(Api::Mode::Ready,RequestedForRace(requested,false,false),true)==LaunchDecision::Enabled);
    assert(DecideLaunch(Api::Mode::Ready,RequestedForRace(requested,true,false),false)==LaunchDecision::Legacy);
    assert(DecideLaunch(Api::Mode::Ready,RequestedForRace(requested,true,true),false)==LaunchDecision::Legacy);
    assert(DecideLaunch(Api::Mode::Ready,RequestedForRace(requested,false,true),false)==LaunchDecision::Legacy);
    assert(DecideLaunch(Api::Mode::Ready,RequestedForRace(requested,false,false),true)==LaunchDecision::Enabled);
    assert(DecideLaunch(Api::Mode::Legacy,RequestedForRace(requested,false,false),true)==LaunchDecision::Unsupported);
    assert(DecideLaunch(Api::Mode::Ready,RequestedForRace(requested,false,false),false)==LaunchDecision::Unsupported);
    assert(DecideLaunch(Api::Mode::Incompatible,RequestedForRace(requested,false,false),true)==LaunchDecision::Incompatible);
    assert(!RequestedForRace(false,false,false));
    mock_incident.capture=1;mock_penalty.status=Pending;const SimRace* race=reinterpret_cast<const SimRace*>(&mock_penalty);
    Readback read(api,2);Reservation r{};Timeline timeline(2);assert(read.Prepare(race,r)==Readback::Result::Ready);assert(timeline.ReserveTick(r));Readback::Batch b{};assert(read.ReadAfter(race,b));Cursor c{};assert(timeline.Record(0,b.Views,b.NumViews,b.Penalties,b.NumPenalties,b.Status,b.Official,b.NumOfficial,c));assert(read.Commit());timeline.Publish();
    assert(read.Prepare(race,r)==Readback::Result::Ready);assert(timeline.ReserveTick(r));auto e=Event(1,0);mock_views[0]={0,Open,e};mock_incident.views=1;mock_incident.pending_contacts=1;mock_penalty.pending_contacts=1;
    assert(read.ReadAfter(race,b)&&b.NumViews==1);assert(timeline.Record(1,b.Views,b.NumViews,b.Penalties,b.NumPenalties,b.Status,b.Official,b.NumOfficial,c));assert(read.Commit());timeline.Publish();assert(timeline.ReadView(c,0,1));
    assert(read.Prepare(race,r)==Readback::Result::Ready);assert(timeline.ReserveTick(r));assert(read.ReadAfter(race,b)&&b.NumViews==0&&b.Views==nullptr);assert(timeline.Record(2,b.Views,b.NumViews,b.Penalties,b.NumPenalties,b.Status,b.Official,b.NumOfficial,c));assert(read.Commit());timeline.Publish();
}
// Replay the actual Stage-3 CSV evidence without running the race. The expected
// counts are reconstructed from raw events independently of Timeline's reducer.
struct Csv
{
    std::ifstream File;std::map<std::string,size_t> Col;std::vector<std::string> Row;
    explicit Csv(const char* path):File(path){assert(File);std::string line;assert(std::getline(File,line));auto h=Split(line);for(size_t i=0;i<h.size();++i)Col.emplace(h[i],i);}
    static std::vector<std::string> Split(const std::string& line){std::vector<std::string> r;size_t start=0;for(size_t i=0;i<=line.size();++i)if(i==line.size()||line[i]==','){auto cell=line.substr(start,i-start);if(!cell.empty()&&cell.back()=='\r')cell.pop_back();r.push_back(cell);start=i+1;}return r;}
    bool Next(){std::string line;if(!std::getline(File,line))return false;Row=Split(line);assert(Row.size()==Col.size());return true;}
    const std::string& Get(const char* key)const{return Row.at(Col.at(key));}
    uint64_t Tick(const char* key)const{const auto& v=Get(key);return v.empty()?Missing:std::stoull(v);}
    int32_t Int(const char* key)const{const auto& v=Get(key);return v.empty()?-1:std::stoi(v);}
    double Num(const char* key)const{const auto& v=Get(key);return v.empty()?std::numeric_limits<double>::quiet_NaN():std::stod(v);}
};
static void ActualEvidence(const char* viewsPath,const char* penaltiesPath){
    Csv input(viewsPath),penalties(penaltiesPath);std::vector<SimIncidentView> views;std::vector<SimPenaltyEvent> ps;
    while(input.Next()){
        SimIncidentView v{};v.observed_tick=input.Tick("observed_tick");v.phase=uint32_t(input.Int("phase"));auto& e=v.event;
        e.incident_id=input.Tick("id");const auto& kind=input.Get("kind");e.kind=kind=="contact"?0:kind=="spin"?1:kind=="four_wheels_off"?2:kind=="stopped"?3:4;
        e.car=input.Int("car");e.opponent=input.Int("opponent");e.start_tick=input.Tick("detected_start_tick");e.earliest_start_tick=input.Tick("earliest_start_tick");e.end_tick=input.Tick("end_tick");e.latest_end_tick=input.Tick("latest_end_tick");e.threshold_tick=input.Tick("threshold_tick");
        e.uncertain=input.Get("uncertain")=="true";e.initial_substep=input.Int("initial_substep");e.peak_tick=input.Tick("peak_tick");e.peak_substep=input.Int("peak_substep");e.fastest_tick=input.Tick("fastest_tick");e.fastest_substep=input.Int("fastest_substep");e.peak_force_n=input.Num("peak_force_n");e.max_closing_mps=input.Num("max_closing_mps");views.push_back(v);
    }
    while(penalties.Next()){
        SimPenaltyEvent p{};p.decision_tick=penalties.Tick("decision_tick");p.incident_id=penalties.Tick("incident_id");p.car=uint32_t(penalties.Int("car"));p.opponent=uint32_t(penalties.Int("opponent"));p.seconds=uint32_t(penalties.Int("seconds"));
        const auto& k=penalties.Get("kind");p.kind=k=="Warning"?Warning:k=="FiveSeconds"?Five:k=="TenSeconds"?Ten:ThreeWarnings;
        const auto& r=penalties.Get("rule");p.rule=r=="Rejoin"?1:r=="Rear"?3:r=="Lateral"?4:r=="BlueFlag"?5:0;p.reason=p.kind==ThreeWarnings?Warning:p.kind;ps.push_back(p);
    }
    Timeline timeline(24);size_t vi=0,pi=0;uint64_t pending=0,investigations=0,complete=0;std::map<uint64_t,bool> active;
    std::vector<Cursor> frames;
    for(uint64_t frame=0;frame<=7320;++frame){
        Reservation r{};assert(ReserveBound(24,pending,r));assert(timeline.ReserveTick(r));const auto from=vi,fromP=pi;
        while(vi<views.size()&&views[vi].observed_tick<frame){const auto& v=views[vi++];if(v.event.kind!=Contact)continue;if(v.phase==Open){++pending;active[v.event.incident_id]=false;}else if(v.phase==Threshold){++investigations;active.at(v.event.incident_id)=true;}else if(v.phase==Complete){--pending;++complete;if(active.at(v.event.incident_id))--investigations;active.erase(v.event.incident_id);}}
        while(pi<ps.size()&&ps[pi].decision_tick<frame)++pi;
        Cursor c{};assert(timeline.Record(frame,vi==from?nullptr:views.data()+from,vi-from,pi==fromP?nullptr:ps.data()+fromP,pi-fromP,Status(Pending,pi,complete,investigations,pending),nullptr,0,c));timeline.Publish();frames.push_back(c);
    }
    for(const auto& p:ps){
        RaceStewardSpeech::Ledger l;
        const uint64_t shown=p.decision_tick+1;
        const uint32_t visible=1u<<p.car, bank=1u<<RaceStewardSpeech::Warn;
        const auto previous=l.Pick(timeline,frames[shown-1],shown-1,visible,bank);
        assert(previous.Id!=p.incident_id);
        const auto actual=l.Pick(timeline,frames[shown],shown,visible,bank);
        assert(actual.Id==p.incident_id&&actual.Cue==RaceStewardSpeech::Warn&&actual.Car==p.car&&actual.Fact==p.decision_tick);
        assert(!l.Pick(timeline,frames[shown],shown,0,bank).Id);
        RaceStewardSpeech::CameraIntent camera;
        const uint32_t all=(1u<<24)-1;
        const auto request=l.Pick(timeline,frames[shown],shown,all,bank,p.incident_id,RaceStewardSpeech::Warn);
        assert(request.Id==p.incident_id && request.Car==p.car && camera.Start(request,shown));
        assert(!l.Pick(timeline,frames[shown-1],shown-1,all,bank,p.incident_id,RaceStewardSpeech::Warn).Id);
        assert(camera.Keep(request,shown+1));camera.Cancel();
        assert(!camera.Start(request,shown+1)); // no repeated shot for the same event/phase

        assert(!l.Pick(timeline,frames[shown],shown,visible,0).Id);
        l.SkipThrough(shown);assert(!l.Pick(timeline,frames[shown],shown,visible,bank).Id);
    }
    assert(views.size()==80&&ps.size()==3&&vi==views.size()&&pi==ps.size()&&pending==0&&complete==8&&investigations==0);
    for(const auto& penalty:ps){const auto t=penalty.decision_tick;assert(!MarksAt(*timeline.Read(frames[t],t),penalty.car,t).WarningVisible);assert(MarksAt(*timeline.Read(frames[t+1],t+1),penalty.car,t+1).WarningVisible);assert(!MarksAt(*timeline.Read(frames[t+180],t+180),penalty.car,t+180).WarningVisible);}
    std::puts("PASS 80 actual GT3 views / 3 actual warnings / 8 completions; no future at pre-decision frame");
}
int main(int argc,char** argv){TimelineTest();StewardSpeechPolicy();SealOfficialAfterNormalEnd();DelayedThresholdReplay();CapacityAndReaders();InvalidEvidence();AbiTest();StrategyAbiTest();std::puts("PASS timeline/seek, capacity/retry, immutable concurrent readers, invalid evidence, ABI7/8/9 suffix readback");if(argc==3)ActualEvidence(argv[1],argv[2]);}
