from pathlib import Path
import numpy as np
R=Path('cam-lamp/ue/Source/RaceSpectator');g=np.load('cam_lamp_picks.npz')
def decl(key):
 a=g[key]
 return '    inline static constexpr FCamLampXY CamaroEye'+key.title()+'[] = {\n'+'\n'.join('        '+', '.join('{%+.5f,%+.5f}'%tuple(x) for x in a[i:i+4])+',' for i in range(0,len(a),4))+'\n    };\n'
p=R/'RoadCamaroLampPress.inl'
p.write_text('''// Members of FGmRoadCoach: local optical carrier coordinates, outward/up.
// MY24 ZL1 1LE, standard lamps (not the deleted bumper-mounted DRLs).
// Source: same unmodified manual example, VIN ending 118333; axial/low quarter.
    struct FCamLampXY { double X,Y; };
'''+decl('rim')+decl('guide')+'''    static FVector2D CamaroEyeBoundary(double U,double V)
    {
        const double Len=FMath::Sqrt(U*U+V*V);
        if(Len<1.e-10) return {0.,0.};
        const double X0=U/Len,Y0=V/Len;
        double First=1.e10;
        constexpr int Count=sizeof(CamaroEyeRim)/sizeof(*CamaroEyeRim);
        for(int K=0;K<Count;++K)
        {
            const auto& A=CamaroEyeRim[K]; const auto& B=CamaroEyeRim[(K+1)%Count];
            const double Dx=B.X-A.X,Dy=B.Y-A.Y,Den=X0*Dy-Y0*Dx;
            if(FMath::Abs(Den)<1.e-12) continue;
            const double T=(A.X*Dy-A.Y*Dx)/Den, E=(A.X*Y0-A.Y*X0)/Den;
            if(T>0. && E>=-1.e-9 && E<=1.+1.e-9) First=FMath::Min(First,T);
        }
        const double Scale=First<1.e9?First:1.;
        return {U*Scale,V*Scale};
    }
''',encoding='utf-8')
p=R/'RoadGmArt.h';s=p.read_text(encoding='utf-8')
s=s.replace('    struct Aperture {', '#include "RoadCamaroLampPress.inl"\n    struct Aperture {',1)
s=s.replace('            if(F.Kind==1)\n', '''            if(!Zr && F.Kind==1)
            {
                const auto P=CamaroEyeBoundary(Side*U,V);
                return {Side*P.X,P.Y};
            }
            if(F.Kind==1)
''',1)
s=s.replace('.1008,.270,.700,1}', '.1008,0.,1.,1}').replace('.1008,-.270,.700,1}', '.1008,0.,1.,1}')
s=s.replace('Ring(.965,.6,.855,D,Lamp?Steel:Inlet);','Ring(.965,.6,.855,D,(!Zr && Front && F.Kind==1)?FColor(47,49,53,174):(Lamp?Steel:Inlet));')
old=s[s.index('                        Optics.Projector(M,Rim(.37*S'):s.index('                    }\n                    else\n',s.index('                        Optics.Projector(M,Rim(.37*S'))]
new='''                        const auto Seat=[&](double O,double V){
                            return YZ(F.U+F.W*S*O,F.V+F.H*V);
                        };
                        Optics.Projector(M,Seat(.207,.301)-N*1.97,N,3.05);
                        const FVector C0=Seat(-.527,.275)-N*1.77;
                        Optics.Reflectors.Oval(C0,{.57,2.36,1.16},Steel,22);
                        for(int J=1;J<int(sizeof(CamaroEyeGuide)/sizeof(*CamaroEyeGuide));++J)
                        {
                            const auto& A1=CamaroEyeGuide[J-1]; const auto& B1=CamaroEyeGuide[J];
                            M.Line(Seat(A1.X,A1.Y)-N*1.15,Seat(B1.X,B1.Y)-N*1.15,N,1.14,Ice);
                        }
'''
# Preserve ZR1 front logic, even though its lenses are built in the hood rather than this aperture.
s=s.replace(old,'                        if(!Zr)\n                        {\n'+''.join('    '+line for line in new.splitlines(keepends=True))+'                        }\n                        else\n                        {\n'+''.join('    '+line for line in old.splitlines(keepends=True))+'                        }\n')
p.write_text(s,encoding='utf-8')
