// The body meshes share a car-space origin with X forward, Y right, and Z up (centimetres).
// Part 1: the livery graphics (style chosen by car number), part 2: door/hood number plates.
const float3 ink = float3(0.010, 0.013, 0.020);
const float3 paper = float3(0.86, 0.85, 0.80);

float px = P.x;
float py = abs(P.y);
float pz = P.z;
int number = (int)clamp(round(CarNumber), 1.0, 24.0);
int style = number % 4;
float3 livery = Paint.rgb;
float3 trim = Trim.rgb;

// One-centimetre soft edge keeps the graphics from shimmering at a distance.
bool flank = py > 60.0;
float mask = 0.0;
if (style == 0)
{
    // Rising flank swoosh with a thin pinstripe above it.
    float v = pz - (0.22 * px + 40.0);
    mask = flank ? saturate(0.5 + (7.0 - abs(v)) / 1.0) : 0.0;
    float pin = flank ? saturate(0.5 + (1.4 - abs(v - 12.0)) / 1.0) : 0.0;
    livery = lerp(livery, paper, pin * 0.9);
}
else if (style == 1)
{
    // Two-tone: the lower body in the accent colour with a white break line.
    mask = flank ? saturate(0.5 + (36.0 - pz) / 1.0) : 0.0;
    float pin = flank ? saturate(0.5 + (1.2 - abs(pz - 38.5)) / 1.0) : 0.0;
    livery = lerp(livery, paper, pin * 0.9);
}
else if (style == 2)
{
    // Twin centre stripes across hood, roof and deck.
    float s = abs(py - 17.0);
    mask = (pz > 40.0 && py < 40.0) ? saturate(0.5 + (7.0 - s) / 1.0) : 0.0;
}
else
{
    // Chevrons stepping up the rear quarter.
    float c = fmod(abs(px) * 0.9 + abs(pz - 48.0) * 1.3, 70.0);
    mask = (flank && px < -40.0) ? saturate(0.5 + (16.0 - c) / 1.0) * saturate(0.5 + (c - 2.0) / 1.0) : 0.0;
}
livery = lerp(livery, trim, mask);

// Extra livery layers modelled on real GT3 cars: a contrasting roof, a halftone-dot fade on the front
// fender, and rows of block "lettering" on the rear quarter that read as sponsor text from a distance.
float lum = dot(livery, float3(0.3, 0.55, 0.15));
float3 tone = (number % 2 == 0) ? paper : ink * 2.0;
float3 textInk = lum > 0.30 ? ink * 2.0 : paper;

// Roof panel in a second colour on every third car.
if (number % 3 == 0 && pz > 98.0 && py < 62.0)
    livery = lerp(livery, tone, saturate(0.5 + (pz - 98.0) / 1.5));

// Halftone dots fading toward the nose on the front fender.
if (number % 3 != 1 && flank && px > 70.0 && px < 205.0 && pz > 22.0 && pz < 78.0)
{
    float2 cell = float2(px, pz) / 11.0;
    float2 local = frac(cell) - 0.5;
    float grade = saturate((px - 70.0) / 120.0) * saturate((78.0 - pz) / 30.0);
    float dotMask = saturate(0.5 + (grade * 0.55 - length(local)) * 9.0);
    livery = lerp(livery, (number % 2 == 0) ? trim : tone, dotMask * 0.9);
}

// Sponsor-style lettering rows on both rear quarters.
if (flank && px > -215.0 && px < -62.0 && pz > 34.0 && pz < 60.0)
{
    float row = floor((pz - 34.0) / 8.5);
    float col = floor((px + 215.0) / 6.0);
    float h1 = frac(sin(dot(float2(col * 1.7 + row * 5.3, number * 3.1 + row), float2(12.9898, 78.233))) * 43758.5453);
    float h2 = frac(sin(dot(float2(col + 17.0 * row, number), float2(39.346, 11.135))) * 24634.6345);
    float within = frac((pz - 34.0) / 8.5);
    float xin = frac((px + 215.0) / 6.0);
    float bar = (h1 > 0.28 && within > 0.15 && within < 0.62 && xin < (0.45 + 0.5 * h2)) ? 1.0 : 0.0;
    // Every third row is a short coloured "logo" block instead of letters.
    float logo = (row == 1.0 && col > 6.0 && col < 13.0 && within > 0.1 && within < 0.75) ? 1.0 : 0.0;
    livery = lerp(livery, textInk, bar * 0.92);
    livery = lerp(livery, trim, logo * 0.95);
}

// Black splitter, skirts and diffuser region at the bottom of the shell. Real GT3 cars carry black
// sills and a deep black front mouth, which gives the body its visual weight.
bool isFront = px > 0.0;
float low = saturate(0.5 + (17.0 - pz) / 2.0);
float bump = (abs(px) > 185.0) ? saturate(0.5 + ((isFront ? 34.0 : 26.0) - pz) / 3.0) : 0.0;
livery = lerp(livery, ink * 2.0, max(low, bump * 0.9));

// Fake ambient occlusion for depth: darker toward the sills and around the wheel arches.
float ao = lerp(0.62, 1.0, saturate((pz - 8.0) / 52.0));
float dFront = length(float2(px - 137.5, pz - 35.0));
float dRear = length(float2(px + 137.5, pz - 35.0));
float arch = min(dFront, dRear);
ao *= lerp(0.55, 1.0, saturate((arch - 36.0) / 24.0));
livery *= ao;

// Panel shut lines: dark thin seams so the shell reads as separate door, hood, fender and deck panels.
float seam = 0.0;
float sideZone = (py > 60.0 && pz > 19.0 && pz < 82.0) ? 1.0 : 0.0;
// Door: front and rear verticals, plus a door-bottom line and a belt line below the window.
seam = max(seam, sideZone * saturate(0.5 + (0.7 - abs(px - 70.0)) / 0.5));
seam = max(seam, sideZone * saturate(0.5 + (0.7 - abs(px + 34.0)) / 0.5) * step(abs(px + 34.0), 5.0));
seam = max(seam, (py > 60.0 && px > -34.0 && px < 70.0) ? saturate(0.5 + (0.7 - abs(pz - 22.0)) / 0.5) : 0.0);
// Front fender / hood edge and the rear quarter / trunk edge on the upper surface.
float topZone = (pz > 39.0 && py < 56.0) ? 1.0 : 0.0;
seam = max(seam, topZone * step(100.0, px) * saturate(0.5 + (0.7 - abs(py - 41.0)) / 0.5));
seam = max(seam, topZone * step(px, -105.0) * saturate(0.5 + (0.7 - abs(py - 41.0)) / 0.5));
seam = max(seam, topZone * step(100.0, px) * step(px, 210.0) * saturate(0.5 + (0.7 - abs(px - 100.0)) / 0.5));
seam = max(seam, topZone * saturate(0.5 + (0.7 - abs(px + 105.0)) / 0.5));
livery *= 1.0 - 0.75 * seam;

// Number plates: door panels and a hood panel.
float2 side = float2(0.5 + sign(P.y) * (P.x - 25.0) / 70.0, (60.0 - P.z) / 40.0);
float2 hood = float2(0.5 - P.y / 70.0, (P.x - 154.0) / 54.0);
bool isDoor = abs(P.y) > 71.0;
bool isHood = P.z > 39.0 && abs(P.y) < 37.0;
float2 uv = isDoor ? side : hood;
if ((!isDoor && !isHood) || any(uv <= 0.0) || any(uv >= 1.0))
    return livery;

const float3 badge = lerp(ink, trim, 0.12);
float3 color = paper;
if (uv.x < 0.03 || uv.x > 0.97 || uv.y < 0.04 || uv.y > 0.96)
    color = ink;
else if (uv.y > 0.74)
    color = badge;

int tens = number / 10;
int ones = number - tens * 10;
float2 glyph = float2((uv.x - (tens > 0 ? 0.19 : 0.36)) * 18.0, (uv.y - 0.11) * 12.5);
int symbol = -1;
if (uv.y < 0.74)
{
    if (tens > 0 && glyph.x < 5.0)
        symbol = tens;
    else
    {
        glyph.x -= tens > 0 ? 6.0 : 0.0;
        symbol = ones;
    }
}
else if (uv.y < 0.96)
{
    glyph = float2((uv.x - 0.335) * 51.0, (uv.y - 0.774) * 45.0);
    int letter = (int)floor(glyph.x / 6.0);
    glyph.x -= letter * 6.0;
    if (letter >= 0 && letter < 3)
        symbol = 10 + letter;
}
if (symbol >= 0 && all(glyph >= 0.0) && glyph.x < 5.0 && glyph.y < 7.0)
{
    static const uint rows[91] = { GLYPH_ROWS };
    uint bits = rows[7 * symbol + (int)glyph.y];
    if (((bits >> (4 - (int)glyph.x)) & 1) != 0)
        color = (uv.y < 0.74) ? ink : paper;
}
return color;
