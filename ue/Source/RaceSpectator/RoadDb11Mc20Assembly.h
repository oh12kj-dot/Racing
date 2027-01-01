#pragma once
struct FEuroCoach
{
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos;
    bool Mc;
    FColor Paint;
    FEuroCoach(bool Mc20,FColor C):Mc(Mc20),Paint(C){}
    int32 Build(FMesh* Pedals=nullptr,FMesh* DriverSeat=nullptr)
    {
        const FSculptBody& Body=Mc?RoadSculptData::Mc20:RoadSculptData::Db11;
        FSculptedShell Form;
        // The Aston wears the AMR lime on its splitter, sill and diffuser edges.
        if(!Form.Unpack(Body,Paint,M,Glass,Stop,Optics,Mc?FSculptedShell::Amber:EuroRoad::AmrEdge)) return INDEX_NONE;
        PlatePos=Body.Plate;
        const EuroRoad::FSkin Skin(Mc);
        CabinMirror(M,Mc?FVector(31.,0.,118.4):FVector(14.,0.,120.2),5);
        const int32 Start=M.P.Num();
        const int32 PedalStart[3]={Pedals?Pedals[0].P.Num():0,Pedals?Pedals[1].P.Num():0,Pedals?Pedals[2].P.Num():0};
        const int32 SeatStart[2]={DriverSeat?DriverSeat[0].P.Num():0,DriverSeat?DriverSeat[1].P.Num():0};
        EuroRoad::Cabin(M,Skin,Pedals,DriverSeat);
        if(Mc)
        {
            // Engine bay seen through the glazed lid.
            M.Loft({{-172.,30.,68.,75.},{-159.,31.,66.,80.},{-114.,31.,66.,84.},
                {-105.,29.,67.,79.}},Carbon,.66,32);
            for(double Side:{-1.,1.})
            {
                M.Rod({-160.,Side*19.,74.},{-109.,Side*20.,80.},2.05,EuroRoad::Matrix,16);
                M.Rod({-156.,Side*10.,77.},{-113.,Side*10.,81.},1.30,EuroRoad::Satin,16);
            }
        }
        Form.Tuck(M,Start,Mc?16.4:19.6);
        if(Pedals) for(int32 K=0;K<3;++K) Form.Tuck(Pedals[K],PedalStart[K],Mc?16.4:19.6);
        if(DriverSeat) for(int32 K=0;K<2;++K) Form.Tuck(DriverSeat[K],SeatStart[K],Mc?16.4:19.6);
        return Start;
    }
};
