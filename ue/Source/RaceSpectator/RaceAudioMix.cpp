// Makes the samples: engines, tyres, wind, voices and the venue, mixed into one block.
#include "RaceAudio.h"
#include "RaceAudioTone.h"
#include "RoadSportRoster.h"

using namespace RaceTone;

float FRaceAudio::Sample(const TArray<float>& Wave,float Phase) const
{
    const float At=Phase*TableSize;
    const int32 I=FMath::Min(int32(At),TableSize-1);
    return FMath::Lerp(Wave[I],Wave[I+1],At-I);
}

float FRaceAudio::Noise()
{
    Random^=Random<<13; Random^=Random>>17; Random^=Random<<5;
    return (float(Random>>8)/8388608.f)-1.f;
}

void FRaceAudio::CaptureEngineTap(int32 Sample,int32 Car)
{
    const FVoice& V=Voice[Car];
    CaptureTaps.Add({Sample,Car+1,V.Style,int32(V.TGear),int32(V.TCabin),V.Rev,V.TRpm,
        CaptureRecordedRpm[Car],V.TLoad,V.TSpeed,V.TRange,V.Dop,V.TDop,V.TRear});
}

// structure-allow: 1 サンプルごとの 1 つの計算。車の準備と場内放送を関数に出すと丸めが変わり、出る音が前と同じにならなかった（2026-12-27、S1〜S4 で比較）
template<bool bCapture>
void FRaceAudio::Generate(int32 Frames,bool bRunning,int32 CaptureFrames)
{
    Block.SetNumUninitialized(Frames*2);
    if(bSurround) Surround.SetNumUninitialized(Frames*6);
    const int32 CaptureStart=bCapture ? Capture.Num()/2 : 0;
    if constexpr(bCapture)
    {
        if(bCaptureStems)
        {
            CaptureEngine.AddZeroed(2*CaptureFrames);
            CaptureRoad.AddZeroed(2*CaptureFrames);
            CaptureOther.AddZeroed(2*CaptureFrames);
        }
    }
    if(!bRunning || bMuted)
    {
        if(bRunning) AdvanceSilentSpeech(Frames);
        FMemory::Memzero(Block.GetData(),Block.Num()*sizeof(int16));
        if(bSurround) FMemory::Memzero(Surround.GetData(),Surround.Num()*sizeof(int16));
        if constexpr(bCapture)
        {
            constexpr int32 Interval=Rate/100;
            if(bCaptureSoloValid)
                for(int32 I=(Interval-CaptureStart%Interval)%Interval;I<CaptureFrames;I+=Interval)
                    CaptureEngineTap(CaptureStart+I,Solo);
        }
        return;
    }
    // 5.1 sends (unused in stereo). Lfe low-pass: two one-pole stages at 120 Hz.
    const float LfeCut=1.f-FMath::Exp(-TAU*120.f/Rate);
    struct FMixVoice { int32 Car; float Filt, X, Y, Blend, TextureCut, Direct, Room, ExhaustEdge, Rolling, ExteriorAir; int32 Band; };
    TArray<FMixVoice,TInlineAllocator<MaxCars>> Active;
    for(int32 C=0;C<MaxCars;++C)
    {
        auto& V=Voice[C];
        if(V.Amp<.00009f && V.TAmp<.00009f) continue;
        const int32 LastIndex=V.bFormula ? UE_ARRAY_COUNT(AxBandRpm)-1 : UE_ARRAY_COUNT(GtBandRpm)-1;
        const auto P=ProfileFor(V.bFormula,V.bRoad,V.Model);
        const auto& Family=FamilyFor(V.bFormula,V.bRoad,V.Model);
        const float Rear=Ease(.10f,.87f,V.TRear);
        const float Near=1.f/(1.f+FMath::Square(V.TRange/26.f));
        const float Cut=V.TCabin>.5f ? P.CabinHz : FMath::Lerp(770.f,9900.f,Near)*FMath::Lerp(.72f,1.12f,Rear)*FMath::Lerp(1.f,.38f,V.Fence);
        const float TexCut=V.TCabin>.5f ? P.CabinHz*1.12f : FMath::Lerp(980.f,6700.f,Near);
        const float Br=V.bFormula ? FMath::Clamp((V.TRpm-AxBandRpm[0])/2250.f,0.f,float(LastIndex))
            : FMath::Clamp((V.TRpm-2100.f)/2600.f,0.f,2.f);
        const int32 Band=FMath::Min(LastIndex-1,int32(Br));
        const float ExhaustEdge=Family.LowLoadEdge>0.f ?
            FMath::Lerp(Family.LowLoadEdge,Family.Edge,Sat(.65f*V.Load+.55f*Ease(3600.f,7200.f,V.Rev))) :
            Family.Edge;
        const float Rolling=V.bRoad ?
            .020f*(RoadTyreWidth[V.Style]/.265f)*Ease(5.f,54.f,V.TSpeed)*(1.f-.70f*Sat(V.Kerb+V.Gravel)) : 0.f;
        const float ExteriorAir=V.bRoad ?
            .015f*Ease(21.f,73.f,V.TSpeed)*(1.f-Ease(.13f,.50f,FMath::Abs(V.TRear-.5f))) : 0.f;
        Active.Add({C,1.f-FMath::Exp(-TAU*Cut/Rate),
            FMath::Sqrt(.5f*(1.f-V.TPan)),FMath::Sqrt(.5f*(1.f+V.TPan)),Br-Band,
            1.f-FMath::Exp(-TAU*TexCut/Rate),FMath::Lerp(1.10f,.67f,Rear),
            V.TCabin>.5f ? .075f : FMath::Lerp(.18f,.35f,Sat(1.f-V.TAmp)),ExhaustEdge,Rolling,ExteriorAir,Band});
    }
    FProfile Profiles[SoundCapacity];
    for(int32 S=0;S<Sounds.Num();++S) Profiles[S]=ProfileFor(Sounds[S].Class==ERaceClass::Formula,Sounds[S].Class==ERaceClass::Road,Sounds[S].Model);
    const float Balance=1.f/(1.f+.125f*FMath::Max(0,Active.Num()-2));
    const float Px=FMath::Sqrt(.5f*(1.f-FMath::Clamp(PAPan,-1.f,1.f)));
    const float Py=FMath::Sqrt(.5f*(1.f+FMath::Clamp(PAPan,-1.f,1.f)));
    // Venue PA on its own: loudest near the stands and banks, still faintly heard elsewhere outside the cabin.
    const float VenuePAFarGain=.65f*FMath::Max(bVenuePACabin ? 0.f : .05f,FMath::Min(.29f,CrowdT*6.4f));
    // Level in the speech band, measured on the desktop build: the commentary is at .087 at 100 % and .15 at 200 %.
    constexpr float ClipBandLevel=.058f, PAMinBed=.22f, PAUnderSpeech=.42f, PARing=.075f;
    static constexpr int32 PACombLength[PACombCount]={2389,2749,3041,3413,2467,2801,3109,3547};
    float PACombBack[PACombCount];
    for(int32 K=0;K<PACombCount;++K) PACombBack[K]=FMath::Pow(10.f,-3.f*PACombLength[K]/(1.4f*Rate));
    const float CastVolume=bCommentaryEnabled ? GetVolume(ERaceAudioBus::Commentary) : 1.f;
    const float PALevel=.062f*FMath::Pow(FMath::Clamp(CastVolume,.7f,2.f),.8f), PAFullGain=PALevel/ClipBandLevel*UE_SQRT_2;
    const float SpeechLowCut=1.f-FMath::Exp(-TAU*400.f/Rate), SpeechHighCut=1.f-FMath::Exp(-TAU*3500.f/Rate);
    for(int32 I=0;I<Frames;++I)
    {
        const bool bStem=bCapture && bCaptureStems && I<CaptureFrames;
        const bool bTap=bCapture && I<CaptureFrames && (CaptureStart+I)%(Rate/100)==0;
        float PARearL=0.f, PARearR=0.f;
        const float NL=Noise(), NR=Noise();
        Approach(WindL,NL,.030f); Approach(WindR,NR,.033f);
        Approach(MidL,NL,.095f); Approach(MidR,NR,.11f);
        Approach(Crowd,CrowdT,.00035f); Approach(Distant,DistantT,.00045f);
        Approach(HeardRoom,TargetRoom,.00019f);
        const bool bBlendView=CutFade>0;
        if(bBlendView) --CutFade;
        Approach(Master,1.f,.0014f);
        Cheer*=.999978f;
        PACarrier=Wrap(PACarrier+FMath::Clamp(DistantRPM/30.f,60.f,260.f)/Rate);
        const float Bed=Distant*(.11f*Sample(Sine,PACarrier)+.89f*(WindL+WindR));
        const float Ch=Crowd*(1.f+1.85f*Cheer);
        CrowdPhase=Wrap(CrowdPhase+(147.f+20.f*MidR+9.f*Sample(Sine,Wrap(PACarrier*.37f)))/Rate);
        const float Voices=(.48f*Sample(Sine,CrowdPhase)+.32f*Sample(Sine,Wrap(2.f*CrowdPhase+.18f*WindL))
            +.20f*Sample(Sine,Wrap(5.f*CrowdPhase+.29f*WindR)))*(.20f+2.f*FMath::Abs(MidR));
        float L=Bed+Ch*(WindL+1.7f*MidR+.18f*Voices)*(.73f-.20f*CrowdPan);
        float R=Bed+Ch*(WindR+1.7f*MidL+.18f*Voices)*(.73f+.20f*CrowdPan);
        const float BeforePackL=L, BeforePackR=R;
        if(bSingleSeater)
        {
            Approach(FormulaPackL,FormulaPackTargetL,.00023f);
            Approach(FormulaPackR,FormulaPackTargetR,.00023f);
            Approach(FormulaPackRpm,FormulaPackRpmTarget,.00018f);
            FormulaPackPhase=Wrap(FormulaPackPhase+FMath::Clamp(FormulaPackRpm/38.f,70.f,330.f)/Rate);
            const float Texture=.17f*Sample(Sine,FormulaPackPhase)+.10f*Sample(Sine,Wrap(FormulaPackPhase*2.f+.14f*WindR));
            L+=FormulaPackL*(Texture+.78f*WindL+.35f*MidR);
            R+=FormulaPackR*(Texture+.78f*WindR+.35f*MidL);
        }
        float StemEngineL=bStem ? Bed+(L-BeforePackL) : 0.f, StemEngineR=bStem ? Bed+(R-BeforePackR) : 0.f;
        float StemRoadL=0.f, StemRoadR=0.f;
        // 5.1: ambience is copied to the surrounds; cars behind move there; speech moves to the centre.
        const float AmbL=L, AmbR=R;
        float MoveL=0.f, MoveR=0.f, RearL=0.f, RearR=0.f, SpeechC=0.f;
        if(PAKind>=0)
        {
            PAClock+=1.f/Rate;
            float Sig=0.f;
            if(PAClock<.18f) Sig=.15f*Sample(Sine,Wrap(PAClock*(PAKind?615.f:784.f)))*Sat((.18f-PAClock)*11.f);
            else if(PA[PAKind].IsValidIndex(PAIndex)) Sig=PA[PAKind][PAIndex++]*.65f;
            else PAKind=-1;
            Sig*=FMath::Min(.29f,CrowdT*6.4f);
            L+=Sig*Px; R+=Sig*Py;
        }
        // Venue loudspeakers. The sample is taken here and mixed below, where the level of everything else is known.
        const bool bVenuePAOn=VenuePA.Speaking() && (!VenuePA.Waiting() || Clip<0 || bVenuePACabin);
        const float VenuePASample=bVenuePAOn ? VenuePA.Next(float(Rate)) : 0.f;
        if(bVenuePAOn && !bVenuePALift)
        {
            const float Sig=VenuePASample*VenuePAFarGain;
            L+=Sig*Px; R+=Sig*Py;
        }
        if(Wetness>0.f)
        {
            Approach(RainGlass,RainTargetGlass,.00036f);
            if(RainGlass>.001f)
            {
                // Irregular independent, short water impacts and glass hiss.
                // Uses a private random sequence; dry PCM follows the same noise path.
                if(--RainCountdown<=0)
                {
                    RainRandom^=RainRandom<<13; RainRandom^=RainRandom>>17; RainRandom^=RainRandom<<5;
                    RainCountdown=FMath::Max(55,int32((160.f+float(RainRandom&1023u))/FMath::Max(.25f,RainGlass)));
                    RainTickPan=float((RainRandom>>12)&255u)/255.f;
                    RainTick=.34f+.66f*float((RainRandom>>20)&255u)/255.f;
                }
                RainTick*=.9922f;
                const float Tap=RainGlass*RainTick*(.025f*(NL-MidL)+.020f*MidL);
                const float DL=Tap*(1.02f-.53f*RainTickPan)+RainGlass*(.014f*MidL+.012f*WindL);
                const float DR=Tap*(.49f+.53f*RainTickPan)+RainGlass*(.014f*MidR+.012f*WindR);
                RainGlassPeak=FMath::Max(RainGlassPeak,FMath::Max(FMath::Abs(DL),FMath::Abs(DR)));
                L+=DL; R+=DR;
            }
        }
        float ReturnL=0.f,ReturnR=0.f;
        for(const auto& M:Active)
        {
            auto& V=Voice[M.Car];
            Approach(V.Amp,V.TAmp,bBlendView?.00032f:.00115f);
            Approach(V.PanL,M.X,bBlendView?.00039f:.0014f); Approach(V.PanR,M.Y,bBlendView?.00039f:.0014f);
            Approach(V.Fence,V.TFence,.0011f);
            const auto& P=Profiles[V.Style];
            const float Nz=(M.Car%2==0 ? NL:NR);
            Approach(V.Noise,Nz,.094f);
            Approach(V.Drift,Nz,.00082f);
            Approach(V.Rev,V.TRpm,V.Shift>.08f?.0090f:.0035f);
            Approach(V.Dop,V.TDop,.0019f);
            if(bTap && Solo<0) CaptureEngineTap(CaptureStart+I,M.Car);
            Approach(V.Load,V.TLoad,V.TLoad<V.Load?.0028f:.0014f);
            Approach(V.PreviousLoad,V.Load,.00019f);
            Approach(V.Lift,Sat((V.PreviousLoad-V.Load)*2.55f),.0019f);
            Approach(V.TCabinMix,V.TCabin,.0011f);
            Approach(V.Spool,(V.bFormula || (V.bRoad ? RoadSportRoster::IsTurbo(V.Model) : V.Model==2)) ? V.Load*Ease(2100.f,5600.f,V.Rev) : 0.f,
                V.Load>V.Spool?.00021f:.00010f);
            const float Old=V.Phase;
            V.Phase=Wrap(V.Phase+V.Rev*V.Dop*(1.f+.115f*V.Drift)/(120.f*Rate));
            if(V.Phase<Old) V.Pulse=1.f+P.Variance*4.5f*V.Noise;
            Approach(V.LastCycle,V.Pulse,.025f);
            V.GearPhase=Wrap(V.GearPhase+P.Mesh*(205.f+V.TSpeed*(13.f+1.55f*V.TGear))*V.Dop/Rate);
            const auto& S=Soft[V.Style]; const auto& H=Hard[V.Style];
            const float SoftMix=FMath::Lerp(Sample(S[M.Band],V.Phase),Sample(S[M.Band+1],V.Phase),M.Blend);
            const float HardMix=FMath::Lerp(Sample(H[M.Band],V.Phase),Sample(H[M.Band+1],V.Phase),M.Blend);
            const float Cycle=Wrap(V.Phase*P.Pulses);
            const float Gate=.39f+.61f*FMath::Square(FMath::Max(0.f,Sample(Sine,Wrap(Cycle+.16f))));
            // Blip the engine layers, not a sample or a backfire. Pitch still follows
            // the recorded post-shift RPM, while the synthesized load comes and goes.
            const auto& Family=FamilyFor(V.bFormula,V.bRoad,V.Model);
            const float Blip=Ease(0.f,.020f,V.DownAge)*(1.f-Ease(.036f,Family.BlipTime,V.DownAge))*V.DownStrength;
            // 900 hp on narrow tyres is driven at small throttle openings, yet a big blown V8
            // on short pipes is loud there too: open its sound earlier than the pedal.
            const float PedalLoad=V.bRoad && V.Model==RoadSportRoster::Charger ?
                (.20f+.80f*FMath::Sqrt(Sat(V.Load)))*Ease(500.f,1700.f,V.Rev) : V.Load;
            const float SoundLoad=PedalLoad+(1.f-PedalLoad)*Family.BlipLoad*Blip;
            const float WorkingLoad=FMath::Max(SoundLoad,.31f*Ease(1600.f,7500.f,V.Rev));
            const float Drive=FMath::Lerp(SoftMix,HardMix,WorkingLoad)*(.15f+.89f*WorkingLoad)*V.LastCycle;
            Approach(V.Smooth,Drive,M.Filt);
            Approach(V.Rasp,V.Smooth,M.Filt);
            Approach(V.EdgeLow,V.Smooth,.098f);
            const float Exterior=V.Smooth+(V.Smooth-V.EdgeLow)*(.52f+.59f*WorkingLoad)*M.ExhaustEdge;
            const float Exhaust=FMath::Lerp(Exterior,.83f*V.Rasp+.17f*V.Smooth,V.TCabinMix);
            const auto& W=EngineTexture[V.Style];
            float Text=Nz;
            if(W.Num()>2)
            {
                const int32 At=int32(V.TexturePos);
                Text=FMath::Lerp(W[At],W[(At+1==W.Num()) ? 0 : At+1],V.TexturePos-At);
                V.TexturePos+=FMath::Clamp((.72f+V.Rev/26300.f)*V.Dop,.56f,1.38f);
                if(V.TexturePos>=W.Num()) V.TexturePos-=W.Num();
            }
            Approach(V.Texture,Text,M.TextureCut);
            const float Grit=V.Texture*P.Texture*(.26f+.74f*WorkingLoad)*Gate*FMath::Lerp(2.35f,1.25f,V.TCabinMix);
            const float Overrun=P.Lift*V.Lift*(.30f*V.Noise+.70f*V.Texture)*Gate*(.35f+.65f*Ease(2100.f,5600.f,V.Rev));
            Approach(V.Intake,(HardMix-SoftMix)*P.Intake*(.10f+.90f*SoundLoad),.39f);
            const float BoostHiss=.027f*FMath::Lerp(Family.ExteriorBoostHiss,Family.CabinBoostHiss,V.TCabinMix)*(Text-V.Texture);
            const float Turbo=V.Spool*(BoostHiss+.018f*Sample(Sine,Wrap(V.GearPhase*2.f)))+
                .055f*V.Spool*V.Lift*Family.ExteriorBoostHiss*(Text-V.Texture);
            float Blower=0.f;
            if(V.bRoad && V.Model==RoadSportRoster::Camaro)
            {
                // LT4 R1740: four lobes at about 3.125 times crank speed.
                // The pulse table's phase wraps after two crank revolutions.
                const float Rotor=Wrap(V.Phase*25.f);
                const float PitchLevel=.023f*WorkingLoad*Ease(1900.f,5700.f,V.Rev)*FMath::Lerp(FMath::Lerp(.55f,1.25f,V.Front),.86f,V.TCabinMix);
                Blower=PitchLevel*(.79f*Sample(Sine,Rotor)+.21f*Sample(Sine,Wrap(Rotor*2.f)));
            }
            else if(V.bRoad && V.Model==RoadSportRoster::Charger)
            {
                // Weiand-type 6-71 proxy: two lobes at an assumed 1:1 drive.
                // V.Phase runs through one cycle per two crank revolutions.
                const float Lobe=Wrap(V.Phase*4.f);
                const float PitchLevel=.026f*(.35f+.65f*WorkingLoad)*Ease(1200.f,4600.f,V.Rev)*FMath::Lerp(FMath::Lerp(.60f,1.30f,V.Front),1.f,V.TCabinMix);
                Blower=PitchLevel*(.70f*Sample(Sine,Lobe)+.30f*Sample(Sine,Wrap(Lobe*2.f)));
            }
            const float Motor=P.Level*(Exhaust+Grit+Overrun+V.Intake*FMath::Lerp(M.Direct,Family.CabinIntake,V.TCabinMix)*Family.IntakeAir+Turbo+Blower);
            Approach(V.GearAmp,V.TCabinMix*.023f*P.Mesh*Ease(5.f,21.f,V.TSpeed)*(.41f+.59f*V.Load),.0009f);
            V.KerbPhase=Wrap(V.KerbPhase+(16.f+1.45f*V.TSpeed)/Rate);
            Approach(V.KerbOut,V.Kerb,.0013f);
            Approach(V.GravelOut,V.Gravel,.0011f);
            Approach(V.SlipOut,V.Slip,.0010f);
            const float Kerb=V.KerbOut*(.065f*Sample(Sine,V.KerbPhase)+.025f*V.Noise)*Ease(3.f,28.f,V.TSpeed);
            const float Gravel=V.GravelOut*(.10f*Nz*Nz*Nz+.07f*V.Noise)*Ease(3.f,30.f,V.TSpeed);
            const float Tyre=V.SlipOut*(.037f*(Nz-V.Noise)+.022f*Sample(Sine,Wrap(V.GearPhase*5.f)))*Ease(5.f,22.f,V.TSpeed);
            const float Wind=V.TCabin*(.028f*WindL+.023f*MidR)*Ease(7.f,66.f,V.TSpeed);
            const float Gear=V.GearAmp*(.75f*Sample(Sine,V.GearPhase)+.25f*Sample(Sine,Wrap(2.f*V.GearPhase)));
            const float Pop=V.Pop*(.26f*V.Noise+.22f*Nz+.28f*Sample(Sine,Wrap(V.Pop*5.4f)))*V.PopSize*
                (V.TCabin>.5f?.54f:1.f);
            float Click=0.f;
            if(V.ShiftPitch>0.f)
                Click=V.Shift*(.061f*(Text-V.Texture)+.026f*Sample(Sine,Wrap(V.Shift*9.f)))*
                    FMath::Lerp(.29f,1.f,V.TCabinMix);
            if(V.DownAge<.065f)
            {
                const float Strike=Ease(0.f,.003f,V.DownAge)*(1.f-Ease(.008f,Family.StrikeDecay,V.DownAge));
                V.DownPhase=Wrap(V.DownPhase+Family.StrikeHz*V.Dop/Rate);
                Click=Strike*(.078f*(Nz-V.Noise)+Family.Clunk*Sample(Sine,V.DownPhase))*
                    FMath::Lerp(.17f,1.f,V.TCabinMix);
            }
            V.DownAge=FMath::Min(1.f,V.DownAge+1.f/Rate);
            Approach(V.Cut,V.ShiftPitch>0.f ? .79f*Ease(.11f,.7f,V.Shift) : 0.f,.022f);
            V.Pop*=.99930f; V.Shift*=V.ShiftPitch>0.f?.99877f:.99957f;
            float Dry=Motor*(1.f-V.Cut)+Gear+Kerb+Gravel+Tyre+Wind+Click+Pop;
            float RoadDry=bStem ? Kerb+Gravel+Tyre+Wind : 0.f;
            if(V.bRoad)
            {
                const float Roll=M.Rolling*(.64f*V.Noise+(.44f-.20f*V.TCabinMix)*(Nz-V.Noise));
                const float Air=M.ExteriorAir*(1.f-V.TCabinMix)*(.56f*(Nz-V.Noise)+.44f*(WindL+WindR));
                const float Road=Roll+Air;
                Dry+=Road;
                if(bStem) RoadDry+=Road;
            }
            if(bFormulaExterior && V.bFormula)
            {
                // Smooth, speed-linked aero/tyre noise. Side-on turbulence is brief;
                // the rear instead carries exhaust and stays audible after the pass.
                const float Side=1.f-Ease(.14f,.51f,FMath::Abs(V.TRear-.5f));
                const float Flow=Ease(19.f,76.f,V.TSpeed)*(.28f+.72f*Side);
                Dry+=Flow*(.066f*(Nz-V.Noise)+.046f*V.Noise+.039f*(WindL+WindR));
                if(bStem) RoadDry+=Flow*(.066f*(Nz-V.Noise)+.046f*V.Noise+.039f*(WindL+WindR));
            }
            if(V.TCabinMix>.001f)
            {
                // Close onboard cues: engine stays present on coast, while
                // gearbox, tyre and airflow stay audible through the shell.
                // A slow release avoids modulating individual firing pulses.
                const float Cabin=V.TCabinMix;
                Dry+=Cabin*(.30f*Gear+.21f*Wind+.14f*(Kerb+Gravel+Tyre)+.18f*Click);
                const float Magnitude=FMath::Abs(Dry*V.Amp*Balance);
                Approach(V.CabinEnvelope,Magnitude,Magnitude>V.CabinEnvelope ? .0026f : .00022f);
                const float Makeup=FMath::Lerp(1.82f,1.19f,Ease(.10f,.42f,V.CabinEnvelope));
                Dry*=FMath::Lerp(1.f,Makeup,Cabin);
                if(bStem) RoadDry=(RoadDry+Cabin*(.21f*Wind+.14f*(Kerb+Gravel+Tyre)))*FMath::Lerp(1.f,Makeup,Cabin);
            }
            else { V.CabinEnvelope=0.f; }
            if(Wetness>0.f)
            {
                Approach(V.WetRoadEnvelope,V.WetRoad,.00056f);
                const float Air=.026f*(Nz-V.Noise)+.073f*V.Noise+.028f*(MidL+MidR);
                const float Spray=V.WetRoadEnvelope*Air*FMath::Lerp(1.11f,.72f,V.TCabinMix);
                RainRoadPeak=FMath::Max(RainRoadPeak,FMath::Abs(Spray*V.Amp*Balance));
                Dry+=Spray;
                if(bStem) RoadDry+=Spray;
            }
            const float Sig=Dry*V.Amp*Balance;
            L+=Sig*V.PanL; R+=Sig*V.PanR;
            if(bStem)
            {
                const float RoadSig=RoadDry*V.Amp*Balance;
                StemRoadL+=RoadSig*V.PanL; StemRoadR+=RoadSig*V.PanR;
                StemEngineL+=(Sig-RoadSig)*V.PanL; StemEngineR+=(Sig-RoadSig)*V.PanR;
            }
            if(bSurround)
            {
                Approach(V.Front,V.TFront,bBlendView?.00039f:.0014f);
                const float Af=FMath::Sqrt(V.Front), Ar=FMath::Sqrt(1.f-V.Front);
                MoveL+=Sig*V.PanL*(1.f-Af); MoveR+=Sig*V.PanR*(1.f-Af);
                RearL+=Sig*V.PanL*Ar; RearR+=Sig*V.PanR*Ar;
            }
            if(V.TCabinMix>.001f)
            {
                // Real contact is biased to its side; shell transmission adds a
                // quieter opposite-side tap rather than panning the whole engine.
                for (int32 Side=0;Side<2;++Side)
                {
                    const float Contact=V.RoadK[Side], Before=V.RoadEnvelope[Side];
                    Approach(V.RoadEnvelope[Side],Contact,Contact>Before?.0028f:.0010f);
                    V.KerbEdge[Side]=FMath::Clamp(FMath::Max(V.KerbEdge[Side]*.9984f,2.2f*(Contact-Before)),0.f,1.f);
                    V.RoadTone[Side]=Wrap(V.RoadTone[Side]+(12.f+2.08f*V.TSpeed+(Side ? 4.f:0.f))/Rate);
                    const float Ripple=FMath::Square(Sample(Sine,V.RoadTone[Side]));
                    const float Rub=V.RoadS[Side]/(1.f+V.RoadS[Side])+.37f*V.RoadBreak[Side];
                    Approach(V.ScrubEnv[Side],Rub,Rub>V.ScrubEnv[Side]?.0013f:.00065f);
                    const float KerbSide=V.RoadEnvelope[Side]*(.136f*Sample(Sine,Wrap(V.RoadTone[Side]*2.f))+
                        (.045f+.065f*Ripple)*V.Noise)+V.KerbEdge[Side]*(.070f*V.Noise+.062f*Sample(Sine,V.RoadTone[Side]));
                    const float TyreSide=V.ScrubEnv[Side]*(.151f*(Nz-V.Noise)+.074f*V.Noise);
                    static constexpr float Texture[]={.96f,1.10f,.88f,1.03f,1.02f,1.03f,.95f,.99f,1.05f,1.08f,1.07f,.92f,1.04f,1.05f,1.06f,1.05f,.90f};
                    static_assert(UE_ARRAY_COUNT(Texture)==RoadSportRoster::FamilyCount);
                    const float SideSignal=(KerbSide+TyreSide)*V.Amp*V.TCabinMix*Texture[V.Model];
                    L+=SideSignal*(Side==0 ? .86f:.32f);
                    R+=SideSignal*(Side==1 ? .86f:.32f);
                    if(bStem)
                    {
                        StemRoadL+=SideSignal*(Side==0 ? .86f:.32f);
                        StemRoadR+=SideSignal*(Side==1 ? .86f:.32f);
                    }
                }
            }
            ReturnL+=Sig*M.Room*V.PanL; ReturnR+=Sig*M.Room*V.PanR;
        }
        if(bTap && bCaptureSoloValid) CaptureEngineTap(CaptureStart+I,Solo);
        // A quiet first return keeps the car from sounding like a dry mono
        // oscillator attached to the camera; unequal stereo taps, no infinite tail.
        // (Same sums as before, held in named values so 5.1 can reuse them; the stereo result is identical.)
        const float FirstL=.37f*RefR[(RefAt+ReflectionSize-869)%ReflectionSize]+.19f*RefL[(RefAt+ReflectionSize-1519)%ReflectionSize];
        const float FirstR=.37f*RefL[(RefAt+ReflectionSize-1049)%ReflectionSize]+.19f*RefR[(RefAt+ReflectionSize-1661)%ReflectionSize];
        L+=FirstL;
        R+=FirstR;
        // Early pit reflections are feed-forward and quiet, not feedback
        // reverb. Old reflections carry through a cut while new ones fade in.
        const float RoomL=HeardRoom*(.53f*RefL[(RefAt+ReflectionSize-574)%ReflectionSize]
            +.36f*RefR[(RefAt+ReflectionSize-2309)%ReflectionSize]
            +.21f*RefL[(RefAt+ReflectionSize-3921)%ReflectionSize]);
        const float RoomR=HeardRoom*(.50f*RefR[(RefAt+ReflectionSize-619)%ReflectionSize]
            +.34f*RefL[(RefAt+ReflectionSize-2117)%ReflectionSize]
            +.22f*RefR[(RefAt+ReflectionSize-4003)%ReflectionSize]);
        L+=RoomL;
        R+=RoomR;
        RefL[RefAt]=ReturnL; RefR[RefAt]=ReturnR; RefAt=(RefAt+1)%ReflectionSize;
        // Radio retains its level/headroom; only the louder cabin bed ducks
        // more deeply. Exterior commentary keeps its original duck curve.
        Approach(SceneGain,TargetSceneGain,.0022f);
        const float SpeechGain=Speech==ESpeech::Radio ? (bRadioEnabled ? GetVolume(ERaceAudioBus::Radio) : 0.f)
            : (bCommentaryEnabled ? GetVolume(ERaceAudioBus::Commentary) : 0.f);
        const bool bAudibleVoice=Clip>=0 && SpeechGain>.001f;
        const float Duck=Speech==ESpeech::Radio ? .53f : .22f;
        constexpr float CastGain=.72f;
        float TargetDuck=bAudibleVoice ? Duck : 0.f;
        float DuckRate=bAudibleVoice ? .003f : .00065f;
        if(Speech==ESpeech::Broadcast)
        {
            // Keep the track untouched between lines, but keep the presenter in
            // front of the field when twenty cars are near a single camera.
            const float MixPower=.5f*(L*L+R*R);
            Approach(BroadcastBedPower,MixPower,MixPower>BroadcastBedPower ? .0017f : .00065f);
            if(bAudibleVoice)
            {
                const float Desired=.66f*CastGain*ClipGain*ActiveVoice->RMS;
                TargetDuck=FMath::Clamp(1.f-Desired/FMath::Max(.012f,FMath::Sqrt(BroadcastBedPower)),.10f,.89f);
            }
            DuckRate=TargetDuck>SpeechDuck ? .0025f : .00024f;
        }
        Approach(SpeechDuck,TargetDuck,DuckRate);
        L*=1.f-SpeechDuck; R*=1.f-SpeechDuck;
        if(bVenuePALift)
        {
            // An announcement is as loud as the commentary the viewer has set, less about 3 dB (2026-12-25: a level
            // only relative to the engines was far below it, and lost). The rest of the sound gives way while it
            // lasts, at most 13 dB. A commentary or radio line comes first: the PA then goes on under the speaker.
            Approach(PABandLow,.5f*(L+R),SpeechLowCut);
            Approach(PABandHigh,.5f*(L+R)-PABandLow,SpeechHighCut);
            Approach(PABandPower,PABandHigh*PABandHigh,.00005f);
            const bool bHeard=bVenuePAOn && !bVenuePACabin;
            const bool bLift=bHeard && !bAudibleVoice && !TailVoice && FadeIndex>=FadeOut.Num();
            const float BedTarget=bLift ? FMath::Clamp(PALevel/FMath::Max(1.e-4f,FMath::Sqrt(PABandPower)),PAMinBed,1.f) : 1.f;
            Approach(PABed,BedTarget,BedTarget<PABed ? .0005f : .00008f);
            Approach(PAGain,bHeard && !bLift ? PAUnderSpeech*PAFullGain : PAFullGain,.0005f);
            L*=PABed; R*=PABed;
            Approach(PAOpen,bVenuePACabin ? 0.f : 1.f,.002f);
            if(bHeard) PATail=3*Rate;
            if(PATail>0)
            {
                --PATail;
                PALine[PALineAt]=bHeard ? VenuePASample*PAGain : 0.f;
                float X=0.f, Y=0.f;
                for(FPASpeaker& S:PASpeakers)
                {
                    // Another loudspeaker, or the same one from another place: out, move, in again (about 20 ms).
                    const bool bMove=FMath::Abs(S.WantDelay-S.Delay)>Rate/100;
                    if(bMove && S.Gain<.01f) S.Delay=S.WantDelay;
                    Approach(S.Gain,bMove ? 0.f : S.WantGain,.004f);
                    Approach(S.X,S.WantX,.001f); Approach(S.Y,S.WantY,.001f);
                    const float Tap=PALine[(PALineAt-S.Delay)&(PALineSize-1)]*S.Gain;
                    X+=Tap*S.X; Y+=Tap*S.Y;
                }
                if(bVenuePAEcho)
                {
                    // The ringing: damped combs, a different set for each side, fading by 60 dB in about 1.4 s.
                    float Wet[2]={};
                    for(int32 K=0;K<PACombCount;++K)
                    {
                        float& Cell=PACombs[K*PACombSize+(PALineAt&(PACombSize-1))];
                        const float Back=PACombs[K*PACombSize+((PALineAt-PACombLength[K])&(PACombSize-1))];
                        Approach(PACombLow[K],Back,.42f);
                        Cell=.5f*(X+Y)+PACombLow[K]*PACombBack[K];
                        Wet[K/4]+=Back;
                    }
                    X+=PARing*Wet[0]; Y+=PARing*Wet[1];
                    PARearL=.6f*PAOpen*PARing*Wet[0]; PARearR=.6f*PAOpen*PARing*Wet[1];
                }
                PALineAt=(PALineAt+1)&(PALineSize-1);
                L+=PAOpen*X; R+=PAOpen*Y;
            }
        }
        // Keep duck detection calibrated to the stock bed, then apply user level.
        L*=SceneGain; R*=SceneGain;
        if(TailVoice)
        {
            const auto& Tail=TailVoice->PCM;
            const float Sig=Tail[SquelchTailIndex++]*(.50f/32767.f)*(bRadioEnabled ? GetVolume(ERaceAudioBus::Radio) : 0.f);
            L+=Sig; R+=Sig; SpeechC+=Sig; if(bRadioEnabled && GetVolume(ERaceAudioBus::Radio)>.001f) ++RadioSamples;
            if(SquelchTailIndex>=Tail.Num()) TailVoice=nullptr;
        }
        else if(Clip>=0)
        {
            const float Sig=ActiveVoice->PCM[ClipIndex++]*(1.f/32767.f)*(Speech==ESpeech::Radio ? .50f : CastGain*ClipGain)*SpeechGain;
            L+=Sig; R+=Sig; SpeechC+=Sig;
            if(bAudibleVoice) { if(Speech==ESpeech::Radio) ++RadioSamples; else ++CommentarySamples; }
            if(ClipIndex>=ActiveVoice->PCM.Num()) { Clip=INDEX_NONE; ActiveVoice=nullptr; ClipPriority=0; StartQueued(); }
        }
        if(FadeIndex<FadeOut.Num())
        {
            const float Ramp=1.f-float(FadeIndex)/float(FadeOut.Num());
            const float Sig=FadeOut[FadeIndex++]*(1.f/32767.f)*FadeBase*SpeechGain*Ramp;
            L+=Sig; R+=Sig; SpeechC+=Sig;
        }
        const auto PCM=[&](float S)
        {
            const float D=S*.86f*Master;
            const float A=FMath::Abs(D);
            // Keep the existing knee start and slope. The lower ceiling leaves
            // margin for reconstructed peaks between PCM samples.
            constexpr float KneeStart=.72f, Headroom=.055f, KneeSlope=.265f*3.15f;
            const float SoftKnee=A<KneeStart ? A : KneeStart+Headroom*(1.f-FMath::Exp(-KneeSlope/Headroom*(A-KneeStart)));
            const int32 V=FMath::RoundToInt(32767.f*(D<0.f?-SoftKnee:SoftKnee));
            MaxSample=FMath::Max(MaxSample,FMath::Abs(V)); return int16(V);
        };
        Block[2*I]=PCM(L);
        Block[2*I+1]=PCM(R);
        if(bStem)
        {
            const float BedGain=(1.f-SpeechDuck)*PABed*SceneGain;
            const auto WriteStem=[&](int32 Side,float Full,float EngineSignal,float RoadSignal)
            {
                const int32 BlockIndex=2*I+Side, StemIndex=2*CaptureStart+BlockIndex;
                // Apply the actual mix's output gain to both stems, including the shared soft knee.
                const float Linear=.86f*Master;
                const float Level=FMath::Abs(Full*Linear)<.72f ? Linear : float(Block[BlockIndex])/(32767.f*Full);
                const float Scale=32767.f*BedGain*Level;
                const auto Quantize=[](float Value) { return int16(FMath::RoundToInt(FMath::Clamp(Value,-32768.f,32767.f))); };
                CaptureEngine[StemIndex]=Quantize(EngineSignal*Scale);
                CaptureRoad[StemIndex]=Quantize(RoadSignal*Scale);
                CaptureOther[StemIndex]=Quantize(float(Block[BlockIndex])-CaptureEngine[StemIndex]-CaptureRoad[StemIndex]);
            };
            WriteStem(0,L,StemEngineL,StemRoadL);
            WriteStem(1,R,StemEngineR,StemRoadR);
        }
        if(bSurround)
        {
            // Same gains as the stereo bed above: duck, then the user's scene level.
            const float BedGain=(1.f-SpeechDuck)*PABed*SceneGain;
            const float SL=BedGain*(RearL+.55f*AmbL+.60f*(FirstL+RoomL))+SceneGain*PARearL;
            const float SR=BedGain*(RearR+.55f*AmbR+.60f*(FirstR+RoomR))+SceneGain*PARearR;
            const float FL=L-BedGain*(MoveL+.30f*(FirstL+RoomL))-SpeechC;
            const float FR=R-BedGain*(MoveR+.30f*(FirstR+RoomR))-SpeechC;
            const float Centre=1.25f*SpeechC;
            Approach(LfeA,.5f*(FL+FR+SL+SR),LfeCut);
            Approach(LfeB,LfeA,LfeCut);
            int16* Out=&Surround[6*I];
            Out[0]=PCM(FL); Out[1]=PCM(FR); Out[2]=PCM(Centre); Out[3]=PCM(.55f*LfeB); Out[4]=PCM(SL); Out[5]=PCM(SR);
        }
    }
}

template void FRaceAudio::Generate<false>(int32 Frames,bool bRunning,int32 CaptureFrames);
template void FRaceAudio::Generate<true>(int32 Frames,bool bRunning,int32 CaptureFrames);
