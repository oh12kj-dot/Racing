#include "RoadCivicApproxTravel.inl"
#include "RoadCivicApproxTransfer.inl"
#include "RoadCivicApproxTransferSupport.inl"
double CivicApproxClutchPressure(double Cue){return CivicApproxEase((Cue-.2)/.8);}
void CivicApproxFootPose(int32 Side,double Cue,double Brake,double Gas,double Transfer,FVector& Ankle,FQuat& Boot,FVector& KneePole)
{
    const auto Pedal=[](int32 K,double Pressure,double& Pitch)
    {
        const FVector* P=K==0?CivicApproxAnkle0:K==1?CivicApproxAnkle1:CivicApproxAnkle2;
        const double* Q=K==0?CivicApproxBootPitch0:K==1?CivicApproxBootPitch1:CivicApproxBootPitch2;
        const double SampleAt=FMath::Clamp(Pressure,0.,1.)*20.;const int32 I=FMath::Min(19,FMath::FloorToInt(SampleAt));
        Pitch=FMath::Lerp(Q[I],Q[I+1],SampleAt-I);return FMath::Lerp(P[I],P[I+1],SampleAt-I);
    };
    double Pitch=55.;
    if(Side==0)
    {
        KneePole=CivicApproxKneePoleR;
        if(Cue<=.2)
        {
            const double T=FMath::Clamp(Cue/.2,0.,1.);
            Ankle=CivicApproxClutchReadyPose(T);
            const FVector Span=(Ankle-FVector(5.,28.,48.6)).GetSafeNormal();
            KneePole=FQuat(Span,FMath::DegreesToRadians(CivicApproxReadyKneePoleDegrees(T))).RotateVector(KneePole);
        }
        else Ankle=Pedal(0,CivicApproxClutchPressure(Cue),Pitch);
    }
    else
    {
        KneePole=CivicApproxKneePoleL;
        const double T=FMath::Clamp(Transfer,0.,1.);
        Ankle=CivicApproxReleasedGasToBrake(T);
        double P0=55.,Pg=55.,Pb=55.;
        const FVector Gas0=Pedal(2,0.,P0),GasAt=Pedal(2,Gas,Pg);
        const FVector Brake0=Pedal(1,0.,P0),BrakeAt=Pedal(1,Brake,Pb);
        if(T<.25)
        {
            const double W=1.-CivicApproxEase(T*4.);
            Ankle.X+=(GasAt.X-Gas0.X)*W;Pitch+=W*(Pg-55.);
        }
        else if(T>.75)
        {
            const double W=CivicApproxEase((T-.75)*4.);
            Ankle.X+=(BrakeAt.X-Brake0.X)*W;Pitch+=W*(Pb-55.);
        }
        Ankle.Z=CivicApproxSupportedTransferZ(T,Brake,Gas,Ankle.Z);
    }
    Boot=FQuat(FVector::RightVector,-FMath::DegreesToRadians(Pitch));
}
