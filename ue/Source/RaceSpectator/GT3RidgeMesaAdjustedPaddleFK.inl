// Exact fixed-length wheel-local FK from road_final_contact_constraints.digit_pose.
bool GT3AdjustedPaddleGrip(const FGT3GripPose& Base,FGT3GripPose& Out,double Pull,double Approach)
{
    if((Base.Style!=1&&Base.Style!=2&&Base.Style!=3)||Base.Side<0||Base.Side>1||
       !FMath::IsFinite(Pull)||!FMath::IsFinite(Approach)||
       Pull<0.||Pull>1.||Approach<0.||Approach>1.||
       (Pull>0.&&Approach<1.-1.e-8))return false;
    Out=Base;
    const auto& Spec=Base.Style==1?GT3FlareAdjustedPaddle:GT3RidgeMesaAdjustedPaddles[Base.Style-2];
    const int32 Side=Base.Side,J=1+3*Spec.Digit,Ref=16*Side;
    const double Phase=4.*Pull;
    const int32 K=FMath::Min(FMath::FloorToInt(Phase),3);
    double A[4];for(int32 I=0;I<4;++I)
        A[I]=FMath::DegreesToRadians(Approach*FMath::Lerp(Spec.Angles[Side][K][I],Spec.Angles[Side][K+1][I],Phase-K));
    const auto P=[&](int32 Id){return GT3GripRefV17[Ref+Id].Position;};
    const FQuat H=Base.Joint[0].Delta;
    const FVector U=H.RotateVector(P(7)-P(0)).GetSafeNormal();
    FVector V=H.RotateVector(P(10)-P(1)).GetSafeNormal();
    V=(V-U*U.Dot(V)).GetSafeNormal();
    const FVector N=U.Cross(V)*(Side?-1.:1.);
    const FVector Axis=(Base.Joint[J+1].Position-Base.Joint[J].Position).GetSafeNormal().Cross(-N).GetSafeNormal();
    if(U.IsNearlyZero()||V.IsNearlyZero()||N.IsNearlyZero()||Axis.IsNearlyZero())return false;
    const FQuat D=FQuat(N,A[0])*FQuat(Axis,A[1]);
    const FQuat E(D.RotateVector(Axis),A[2]);
    const FQuat F((E*D).RotateVector(Axis),A[3]);
    Out.Joint[J].Delta=(D*Base.Joint[J].Delta).GetNormalized();
    Out.Joint[J+1].Delta=(E*D*Base.Joint[J+1].Delta).GetNormalized();
    Out.Joint[J+2].Delta=(F*E*D*Base.Joint[J+2].Delta).GetNormalized();
    Out.Joint[J+1].Position=Out.Joint[J].Position+Out.Joint[J].Delta.RotateVector(P(J+1)-P(J));
    Out.Joint[J+2].Position=Out.Joint[J+1].Position+Out.Joint[J+1].Delta.RotateVector(P(J+2)-P(J+1));
    return true;
}
