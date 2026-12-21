// The body meshes share a car-space origin with X forward, Y right, and Z up (centimetres).
// Part 1: the livery graphics (style chosen by car number), part 2: door/hood number plates.
float px=P.x;
float py=abs(P.y);
float pz=P.z;
int number=(int)clamp(round(CarNumber),1.0,24.0);
// Compress bright chroma in the pigment layer, not in post-process.
float3 trim=max(0.0,Trim.rgb);
float3 livery=max(0.0,Paint.rgb);
float lightness=dot(livery,float3(.2126,.7152,.0722));
float tint=dot(trim,float3(.2126,.7152,.0722));
livery=lerp(livery,lightness.xxx,.12)*.75;
trim=lerp(trim,tint.xxx,.17)*.66;

// Cabin shell (roof and pillars live in the glass mesh): Shell==1. It shares the
// body paint response and carries only the roof number, never the flank stripes.
float shell=saturate(Shell);
// One continuous, anti-aliased accent per car. It fades instead of changing
// on a face/zone boundary. No simulated sponsor blocks, dots, or checker seams.
float f=max(0.65,1.1*fwidth(py));
float spine=1.0-smoothstep(7.0-f,7.0+f,py);
float upper=smoothstep(52.0,65.0,pz);
float flank=smoothstep(61.0,84.0,py);
float sidePos=34.0+0.035*px;
// The race stripe starts at the low rocker and runs up the rear haunch.
// Mesh-local and anti-aliased so it stays attached during pit lifts and
// replays. Both sides read in the same fore/aft direction.
float along = saturate((38.0-px)/138.0);
float rise = along*along*(3.-2.*along);
float ribbon = pz-15.-(number%2 == 0 ? 43. : 31.)*rise;
float aaStripe=clamp(fwidth(ribbon)*.65,.14,4.);
float stripeSpan=smoothstep(-163.,-129.,px)*(1.-smoothstep(72.,119.,px));
float sweep = flank*stripeSpan*(1.-smoothstep(6.8-aaStripe,6.8+aaStripe,abs(ribbon)));
float pinStripe = flank*stripeSpan*(1.-smoothstep(.59-aaStripe,.59+aaStripe,abs(ribbon-9.7)));
pinStripe *= 1.-smoothstep(1.15,3.5,aaStripe);
float pin=1.0-smoothstep(1.0,3.8,abs(pz-sidePos));
float lowerFade=smoothstep(15.0,29.0,pz);
float broad=number%3==0 ? .74*spine*upper : .21*pin*flank*lowerFade;
float3 pinInk = tint>.32 ? float3(.032,.038,.049) : float3(.76,.76,.73);
float flankOn=1.-shell;
livery=lerp(livery,trim,.90*sweep*flankOn);
livery=lerp(livery,pinInk,.83*pinStripe*flankOn);
livery=lerp(livery,trim,broad*flankOn);
// Bonnet and rear-deck stripes for the cars without the number%3==0 spine, so
// the three groups of eight read differently from the front and from behind.
// Mesh-local, filtered by the pixel footprint (they melt into a tint at distance).
float aaY=clamp(fwidth(py)*.6,.3,3.);
// Up-facing surfaces only (hood, rear deck), chosen by the local normal because the
// bonnet height differs by model (41 to 83 cm on the centre line).
float deckOn=saturate((NLocal.z-.50)/.30)*flankOn;
float twin=1.-smoothstep(1.55-aaY,1.55+aaY,abs(py-10.6));
float centre=1.-smoothstep(9.8-aaY,9.8+aaY,py);
float centreEdge=1.-smoothstep(.5-aaY,.5+aaY,abs(py-12.3));
if (number%3==1) livery=lerp(livery,trim,.86*twin*deckOn);
if (number%3==2)
{
    livery=lerp(livery,trim,.84*centre*deckOn);
    livery=lerp(livery,pinInk,.78*centreEdge*deckOn);
}
// Avoid a painted-in shading gradient; the body and clear coat are lit by the scene.

// One material, one paint surface: no overlay mesh or decal depth fighting.
struct RacePanel
{
    float Box(float2 p, float2 halfSize, float radius)
    {
        float2 d = abs(p)-halfSize+radius;
        return length(max(d,0.0))+min(max(d.x,d.y),0.0)-radius;
    }
    float Stroke(float2 p, float2 a, float2 b)
    {
        float2 d=b-a;
        return length(p-a-d*saturate(dot(p-a,d)/dot(d,d)));
    }
    // Original monoline numerals. Slight bevels and rounded joins keep them readable
    // at distance; a derivative-width edge replaces the old 5x7 pixel lattice.
    float Glyph(float2 p, int n)
    {
        const float2 A=float2(.27,.14), B=float2(.71,.14);
        const float2 C=float2(.81,.25), D=float2(.81,.41);
        const float2 E=float2(.71,.49), F=float2(.30,.49);
        const float2 G=float2(.19,.25), H=float2(.19,.39);
        const float2 I=float2(.81,.60), J=float2(.81,.75);
        const float2 K=float2(.71,.86), L=float2(.29,.86);
        const float2 M=float2(.19,.75), N=float2(.19,.60);
        if (n==0)
        {
            float2 q=abs(p-float2(.5,.5));
            return abs(Box(q,float2(.31,.36),.11));
        }
        if (n==1)
            return min(Stroke(p,float2(.29,.29),float2(.53,.14)),min(
                       Stroke(p,float2(.53,.14),float2(.53,.86)),
                       Stroke(p,float2(.30,.86),float2(.74,.86))));
        if (n==2)
            return min(min(Stroke(p,G,A),Stroke(p,A,B)),min(min(Stroke(p,B,C),Stroke(p,C,D)),
                   min(min(Stroke(p,D,float2(.19,.76)),Stroke(p,float2(.19,.76),float2(.19,.86))),
                       Stroke(p,float2(.19,.86),float2(.81,.86)))));
        if (n==3)
            return min(min(Stroke(p,A,B),Stroke(p,B,C)),min(min(Stroke(p,C,D),Stroke(p,D,E)),
                   min(Stroke(p,E,F),min(min(Stroke(p,E,I),Stroke(p,I,J)),
                   min(Stroke(p,J,K),Stroke(p,K,L))))));
        if (n==4)
            return min(min(Stroke(p,float2(.59,.14),float2(.19,.59)),
                           Stroke(p,float2(.19,.59),float2(.85,.59))),
                           Stroke(p,float2(.65,.14),float2(.65,.86)));
        if (n==5)
            return min(min(Stroke(p,float2(.80,.14),float2(.20,.14)),Stroke(p,float2(.20,.14),F)),
                   min(min(Stroke(p,F,E),Stroke(p,E,I)),min(Stroke(p,I,J),
                   min(Stroke(p,J,K),min(Stroke(p,K,L),Stroke(p,L,M))))));
        if (n==6)
            return min(min(Stroke(p,B,A),Stroke(p,A,G)),min(Stroke(p,G,M),
                   min(min(Stroke(p,M,L),Stroke(p,L,K)),min(Stroke(p,K,J),
                   min(min(Stroke(p,J,I),Stroke(p,I,E)),min(Stroke(p,E,F),Stroke(p,F,N)))))));
        if (n==7)
            return min(Stroke(p,float2(.19,.14),float2(.81,.14)),
                       Stroke(p,float2(.81,.14),float2(.43,.86)));
        if (n==8)
        {
            float upper=abs(Box(p-float2(.5,.32),float2(.30,.18),.11));
            float lower=abs(Box(p-float2(.5,.66),float2(.31,.20),.11));
            return min(upper,lower);
        }
        return min(min(Stroke(p,A,B),Stroke(p,B,C)),min(Stroke(p,C,J),
               min(min(Stroke(p,J,K),Stroke(p,K,L)),min(Stroke(p,A,G),
               min(Stroke(p,G,H),min(Stroke(p,H,F),min(Stroke(p,F,E),Stroke(p,E,D))))))));
    }
    float Cover(float d, float aa)
    {
        return 1.0-smoothstep(-aa,aa,d);
    }
};

RacePanel panel;
const float3 ink=float3(.016,.018,.021);
const float3 paper=float3(.83,.84,.83);
// Positions are existing body-local projections. Negative/positive Y are read in
// opposite directions so numbers read normally from each side of the same car.
bool isDoor=shell<.5 && abs(P.y)>71.0;
bool isHood=shell<.5 && P.z>50.0 && P.x>85.0 && abs(P.y)<26.0;
// Roof number: Roof = (plate centre x, crown height, plate length), all cm.
// Digits read from the car's right side, tops toward the left: +X is the reading direction.
bool isRoof=shell>.5 && pz>Roof.y-9.0 && abs(P.x-Roof.x)<Roof.z*.56 && py<27.0;
float2 side=float2(sign(P.y)*(P.x-25.0)/61.0,(40.0-P.z)/42.0);
float2 hood=float2(-P.y/43.0,(P.x-136.5)/37.0);
float2 roof=float2((P.x-Roof.x)/Roof.z,P.y/44.0);
float2 q=isDoor ? side : (isHood ? hood : roof);
float2 dudv=isDoor ? fwidth(side) : (isHood ? fwidth(hood) : fwidth(roof));
if (!isDoor && !isHood && !isRoof)
    return float4(livery,0.0);
float aa=clamp(.70*max(dudv.x,dudv.y),.001,.065);
if (any(abs(q)>.53+aa))
    return float4(livery,0.0);

float outer=panel.Cover(panel.Box(q,float2(.50,.49),.033),aa);
float inset=panel.Cover(panel.Box(q,float2(.487,.476),.029),aa);
float3 vinyl=lerp(ink,paper,inset);
float stripe=1.0-smoothstep(-aa,aa,q.y+(isDoor ? .312 : (isHood ? .366 : 9.)));
float3 band=lerp(float3(.048,.060,.071), saturate(trim)*.68,.44);
vinyl=lerp(vinyl,band,stripe*inset);
// Own class mark on the door panel, not a borrowed sponsor logo.
// Open G, T, then three rising strokes, above the race number.
float2 emblem=float2(q.x-.186,q.y+.391);
emblem.x+=.20*emblem.y;
float G=abs(panel.Box(emblem,float2(.042,.042),.017))-.010;
if(emblem.x>.010 && emblem.y<.006 && emblem.y>-.025) G=1.;
G=min(G,panel.Box(emblem-float2(.024,.006),float2(.021,.009),.001));
float T=min(panel.Box(emblem-float2(.104,-.041),float2(.043,.011),.002),
            panel.Box(emblem-float2(.105,.000),float2(.012,.048),.002));
float wing=1.;
for(int j=0;j<3;j++) wing=min(wing,panel.Box(emblem-float2(.18+j*.037,.0),float2(.010,.048),.002));
float mark=panel.Cover(min(G,min(T,wing)),aa)*(1.-smoothstep(.012,.039,aa));
vinyl=lerp(vinyl,paper,mark*inset*(isDoor?1.:0.));
// Two restrained registration keys at the other end of the strip.
float keyOne=panel.Cover(panel.Box(q-float2(-.366,-.393),float2(.055,.017),.005),aa);
float keyTwo=panel.Cover(panel.Box(q-float2(-.276,-.393),float2(.012,.017),.004),aa);
vinyl=lerp(vinyl,paper,.60*(keyOne+keyTwo)*stripe*inset*(isDoor ? 1.0 : 0.0));

int tens=number/10;
float yg=(q.y+(isDoor ? .295 : (isHood ? .345 : .40)))/(isDoor ? .75 : .80);
// Thin team-colour keyline inside the roof plate (the door has its class strip).
float keyline=isRoof ? inset*(1.-panel.Cover(panel.Box(q,float2(.452,.442),.024),aa)) : 0.;
vinyl=lerp(vinyl,saturate(trim)*.78,keyline);
float width=tens>0 ? .37 : .46;
float center=tens>0 ? (q.x<0.0 ? -.206 : .206) : 0.0;
int n=(tens>0 && q.x<0.0) ? tens : number-10*tens;
float d=panel.Glyph(float2(.5+(q.x-center)/width,yg),n)-.089;
float ga=clamp(.58*max(dudv.x/width,dudv.y/.75),.002,.17);
float glyph=panel.Cover(d,ga)*inset*(1.0-stripe);
// Reuse the exact, filtered outline for the specular finish. This is
// coverage of the vinyl, not opacity of the car or darkness of the ink.
return float4(lerp(livery,lerp(vinyl,ink,glyph),outer),outer);
