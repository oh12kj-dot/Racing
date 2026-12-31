#pragma once
#include "RaceHud.h"
#include "RaceRoster.h"
#include "SimRecording.h"

// This adapter is called after the normal timing tower is filled, from the
// exact shown frame. It introduces no live simulation query and no cached
// future result. The explicit display flag does not change scoring or logging.
namespace RacePenaltyPresentation
{
inline FString Words(bool en,bool ja,const TCHAR* English,const TCHAR* Japanese)
{
    if (en && ja) return FString(English)+TEXT(" / ")+Japanese;
    if (ja) return Japanese;
    if (en) return English;
    return {};
}
inline void Reason(uint32 rule,bool accumulated,const TCHAR*& En,const TCHAR*& Ja)
{
    if (accumulated) {En=TEXT("Three warnings");Ja=TEXT("警告3回");return;}
    switch(rule){
        case 1: En=TEXT("Unsafe rejoin");Ja=TEXT("危険なコース復帰");break;
        case 2: En=TEXT("Loss of control");Ja=TEXT("車両制御の喪失");break;
        case 3: En=TEXT("Rear contact");Ja=TEXT("後方からの接触");break;
        case 4: En=TEXT("Causing a contact");Ja=TEXT("接触を起こしたため");break;
        case 5: En=TEXT("Blue flag contact");Ja=TEXT("青旗時の接触");break;
        default: En=TEXT("Recorded steward decision");Ja=TEXT("審判の決定");break;
    }
}
inline void Fill(FHudModel& M,const FSimRecording* Recording,int64 Frame,bool bDisplay,
                 bool en,bool ja,bool bReplayInvestigation,bool bWorkerOfficialComplete)
{
    if (M.bShowPenaltyColumn) for (auto& Row:M.Rows) {Row.Penalty.Reset();Row.OriginalResult.Reset();}
    M.bShowPenaltyColumn=false;
    M.PenaltyColumnTitle.Reset();M.PenaltyBanner={};M.PenaltyReplaySubtitle={};
    if (!Recording || Frame<0 || Frame>=Recording->NumPublished()) return;
    const auto* Timeline=Recording->PenaltyTimeline();
    const auto* Cursor=Recording->GetPenaltyCursor(Frame);
    if (!Timeline || !Cursor) return;
    const auto& VideoFrame=Recording->Get(Frame);
    const auto* State=Timeline->Read(*Cursor,VideoFrame.SimTick);
    if (!State) return;
    // Official standings are shown even if the optional marks are hidden.
    // Never sort on the live track; use validated official rows only when Final.
    const bool bSealed=RacePenalty::CanSealOfficial(State,bWorkerOfficialComplete,Frame,Recording->NumPublished());
    if (!bSealed && M.Header==TEXT("FINAL RESULT"))
    {
        M.Header=Words(en||!ja,ja,TEXT("RESULT PENDING"),TEXT("結果確認中"));
        for(int32 i=0;i<M.NumRows;++i) if(M.Rows[i].Gap==TEXT("WINNER")) M.Rows[i].Gap.Reset();
        if(M.RacePhase.Contains(TEXT("FINAL RESULT"))) M.RacePhase=M.Header;
    }
    if (bSealed && State->CarCount==uint32(M.NumRows))
    {
        for (uint32 i=0;i<State->CarCount;++i)
        {
            bool Found=false;for (int32 j=0;j<M.NumRows;++j) Found|=M.Rows[j].Car==int32(State->OfficialRows[i].car);
            if(!Found)return;
        }
        const int32 FocusCar=M.Rows.IsValidIndex(M.ShownRow)?M.Rows[M.ShownRow].Car:INDEX_NONE;
        int32 ClassPlaces[3]{};
        for (uint32 i=0;i<State->CarCount;++i)
        {
            const auto& Official=State->OfficialRows[i];
            int32 At=int32(i);
            for (;At<M.NumRows && M.Rows[At].Car!=int32(Official.car);++At) {}
            if (At==M.NumRows) return; // cannot safely present a partial foreign roster
            if (At!=int32(i)) Swap(M.Rows[At],M.Rows[i]);
            auto& Row=M.Rows[i];
            Row.Pos=FString::FromInt(Official.position);
            Row.Gap.Reset();Row.Interval.Reset();Row.Ahead=INDEX_NONE;Row.bClose=false;Row.PosDelta=0;
            if (Row.Class>=0 && Row.Class<3) Row.ClassPos=++ClassPlaces[Row.Class];
            if (Row.Car==FocusCar) M.ShownRow=int32(i);
            if (bDisplay) Row.OriginalResult=FString::Printf(TEXT("P%u  +%us"),Official.original_position,Official.penalty_seconds);
        }
        M.Header=Words(en||!ja,ja,TEXT("OFFICIAL RESULT"),TEXT("正式結果"));
    }
    if (!bDisplay) return;
    M.bShowPenaltyColumn=true;
    M.PenaltyColumnTitle=Words(en||!ja,ja,TEXT("PENALTY"),TEXT("審判"));
    for (int32 i=0;i<M.NumRows;++i)
    {
        auto& Row=M.Rows[i];if (Row.Car<0) continue;
        const auto Marks=RacePenalty::MarksAt(*State,uint32(Row.Car),VideoFrame.SimTick);
        if (Marks.Seconds) Row.Penalty=FString::Printf(TEXT("+%us"),Marks.Seconds);
        if (Marks.Investigation) {if(!Row.Penalty.IsEmpty())Row.Penalty+=TEXT(" ");Row.Penalty+=Words(en||!ja,ja,TEXT("INV"),TEXT("審議"));}
        else if (Marks.WarningVisible){if(!Row.Penalty.IsEmpty())Row.Penalty+=TEXT(" ");Row.Penalty+=Words(en||!ja,ja,TEXT("WARN"),TEXT("警告"));}
    }
    if (const auto* Timed=Timeline->BannerAt(*Cursor,VideoFrame.SimTick))
    {
        const auto& P=Timed->Value;
        const TCHAR *En=nullptr,*Ja=nullptr;Reason(P.rule,P.kind==RacePenalty::ThreeWarnings,En,Ja);
        const FString Label=RaceRoster::Label(int32(P.car));
        if(en) M.PenaltyBanner.English=FString::Printf(TEXT("%s   +%us   %s"),*Label,P.seconds,En);
        if(ja) M.PenaltyBanner.Japanese=FString::Printf(TEXT("%s   %u 秒加算   %s"),*Label,P.seconds,Ja);
    }
    if(bReplayInvestigation)
    {
        if(en) M.PenaltyReplaySubtitle.English=TEXT("UNDER INVESTIGATION");
        if(ja) M.PenaltyReplaySubtitle.Japanese=TEXT("審議中");
    }
}
}
