
from pathlib import Path
d=Path('ue/Source/RaceSpectator')
def E(f,a,b):
 p=d/f;s=p.read_text(encoding='utf-8'); assert a in s,(f,a);p.write_text(s.replace(a,b,1),encoding='utf-8')
E('RaceStartMenu.h','\tTFunction<void(bool)> Weather;','\tTFunction<void(bool)> Weather;\n\tTFunction<void(bool)> ContactDamage;')
E('RaceStartMenu.h','bool RunInputCheck(uint32 Laps, bool bMouse, bool bRain);','bool RunInputCheck(uint32 Laps, bool bMouse, bool bRain, bool bDamage);')
E('RaceStartMenu.h','\tbool bRainSelected = false;','''    TSharedPtr<SButton> DamageChoice;
    bool bDamageSelected = false;
    FReply ToggleDamage();
    bool bRainSelected = false;''')
E('RaceStartMenu.cpp','''                    + SVerticalBox::Slot().AutoHeight().Padding(0.f,0.f,0.f,13.f)''','''                    + SVerticalBox::Slot().AutoHeight().Padding(0.f,0.f,0.f,8.f)''')
E('RaceStartMenu.cpp','''\t\t\t\t\t+ SVerticalBox::Slot().AutoHeight()
\t\t\t\t\t[
\t\t\t\t\t\tSNew(SHorizontalBox)
\t\t\t\t\t\t+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 6.f, 0.f)[ShortRace.ToSharedRef()]''','''                    + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,15)
                    [
                        SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().AutoWidth().Padding(0,0,8,0)
                        [
                            SAssignNew(DamageChoice,SButton).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
                            .OnClicked_Lambda([this](){return ToggleDamage();})
                            [
                                SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Paper)
                                .Text_Lambda([this](){return FText::FromString(bDamageSelected ?
                                    TEXT("接触ダメージ：ON") : TEXT("接触ダメージ：OFF"));})
                            ]
                        ]
                        + SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
                        [Text(TEXT("Optional  |  Severe impacts can cost power"), 13, Muted)]
                    ]
                    + SVerticalBox::Slot().AutoHeight()
                    [
                        SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 6.f, 0.f)[ShortRace.ToSharedRef()]''')
E('RaceStartMenu.cpp','FReply SRaceStartMenu::OnKeyDown','''FReply SRaceStartMenu::ToggleDamage()
{
    bDamageSelected = !bDamageSelected;
    if (Actions.ContactDamage) Actions.ContactDamage(bDamageSelected);
    return FReply::Handled();
}

FReply SRaceStartMenu::OnKeyDown''')
E('RaceStartMenu.cpp','\telse if (Key == EKeys::R) return SetWeather(!bRainSelected);','\telse if (Key == EKeys::R) return SetWeather(!bRainSelected);\n\telse if (Key == EKeys::D) return ToggleDamage();')
E('RaceStartMenu.cpp','bool SRaceStartMenu::RunInputCheck(uint32 Laps, bool bMouse, bool bRain)','bool SRaceStartMenu::RunInputCheck(uint32 Laps, bool bMouse, bool bRain, bool bDamage)')
E('RaceStartMenu.cpp','    if (bRainSelected != bRain) return false;','''    if (bDamage)
    {
        if (bMouse)
        {
            const FGeometry& G=DamageChoice->GetCachedGeometry();
            const FVector2D Point=G.LocalToAbsolute(G.GetLocalSize()*.5f);
            const TSet<FKey> Buttons { EKeys::LeftMouseButton };
            const FPointerEvent Event(0,Point,Point,Buttons,EKeys::LeftMouseButton,0.f,FModifierKeysState());
            if (!DamageChoice->OnMouseButtonDown(G,Event).IsEventHandled()) return false;
        }
        else
        {
            const FKeyEvent Event(EKeys::D,FModifierKeysState(),0,false,0,0);
            if (!OnKeyDown(GetCachedGeometry(),Event).IsEventHandled()) return false;
        }
    }
    if (bRainSelected != bRain || bDamageSelected != bDamage) return false;''')
E('RaceSpectatorGameMode.h','    bool bStartMenuTestRain = false;','    bool bStartMenuTestRain = false;\n    bool bStartMenuTestDamage = false;\n    bool bRaceContactDamage = false;')
E('RaceSpectatorGameMode.cpp','\t\tbStartMenuTestRain = FParse::Param(Cmd, TEXT("SimAppRaceMenuTestRain"));','\t\tbStartMenuTestRain = FParse::Param(Cmd, TEXT("SimAppRaceMenuTestRain"));\n\t\tbStartMenuTestDamage = FParse::Param(Cmd, TEXT("SimAppRaceMenuTestDamage"));')
E('RaceSpectatorGameMode.cpp','\t\tActions.Weather = [this](bool bRain) { if (!PendingMenuLaps) bRaceRain = bRain; };','\t\tActions.Weather = [this](bool bRain) { if (!PendingMenuLaps) bRaceRain = bRain; };\n        Actions.ContactDamage = [this](bool bEnable) { if (!PendingMenuLaps) bRaceContactDamage = bEnable; };')
E('RaceSpectatorGameMode.cpp','''!StartMenu->RunInputCheck(StartMenuTestLaps, bStartMenuTestMouse, bStartMenuTestRain)
\t\t\t|| PendingMenuLaps != StartMenuTestLaps || bRaceRain != bStartMenuTestRain)''','''!StartMenu->RunInputCheck(StartMenuTestLaps, bStartMenuTestMouse, bStartMenuTestRain, bStartMenuTestDamage)
            || PendingMenuLaps != StartMenuTestLaps || bRaceRain != bStartMenuTestRain || bRaceContactDamage != bStartMenuTestDamage)''')
E('RaceSpectatorGameMode.cpp','''&& bRaceRain == bStartMenuTestRain && CompoundCount == SimMaxCars;''','''&& bRaceRain == bStartMenuTestRain && bRaceContactDamage == bStartMenuTestDamage && CompoundCount == SimMaxCars;''')
E('RaceSpectatorGameMode.cpp','weather=%s matching_tyres=%u")','weather=%s matching_tyres=%u damage=%s")')
E('RaceSpectatorGameMode.cpp','bRaceRain ? TEXT("wet") : TEXT("dry"), CompoundCount);','bRaceRain ? TEXT("wet") : TEXT("dry"), CompoundCount, bRaceContactDamage ? TEXT("on") : TEXT("off"));')
E('RaceSpectatorGameMode.cpp','    if (!MenuLaps) bRaceRain = FParse::Param(FCommandLine::Get(), TEXT("SimAppLightRain"));','''    if (!MenuLaps)
    {
        bRaceRain = FParse::Param(FCommandLine::Get(), TEXT("SimAppLightRain"));
        bRaceContactDamage = FParse::Param(FCommandLine::Get(),TEXT("SimAppContactDamage"));
    }''')
E('RaceSpectatorGameMode.cpp','''    if (Preset==SIM_PRESET_APP && (Mixed==2 || Mixed==3) &&
        !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoContactDamage")))''','''    if (bRaceContactDamage && Preset==SIM_PRESET_APP && (Mixed==2 || Mixed==3))''')
E('RaceSpectatorGameMode.cpp','''    Inputs.bStopAtFieldFinish = (RunSeconds <= 0.0 && !bScripted) ||''','''    if (bRaceContactDamage && !Inputs.EnableContactDamage)
    {
        Fail(TEXT("This simulator build does not include optional contact damage"),3);
        return;
    }
    Inputs.bStopAtFieldFinish = (RunSeconds <= 0.0 && !bScripted) ||''')

