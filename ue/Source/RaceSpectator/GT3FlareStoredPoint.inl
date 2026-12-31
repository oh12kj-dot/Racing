struct FFlareStoredPoint
{
    double X,Y,Z;
    FVector Decode() const{return FVector(X,Y,Z);}
};
