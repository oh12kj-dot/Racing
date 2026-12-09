// The body meshes share a car-space origin with X forward, Y right, and Z up.
float2 side = float2(0.5 + sign(P.y) * (P.x - 25.0) / 70.0, (60.0 - P.z) / 40.0);
float2 hood = float2(0.5 - P.y / 70.0, (P.x - 154.0) / 54.0);
bool isDoor = abs(P.y) > 71.0;
bool isHood = P.z > 39.0 && abs(P.y) < 37.0;
float2 uv = isDoor ? side : hood;
if ((!isDoor && !isHood) || any(uv <= 0.0) || any(uv >= 1.0))
    return Paint.rgb;

const float3 ink = float3(0.010, 0.013, 0.020);
const float3 paper = float3(0.86, 0.85, 0.80);
const float3 badge = lerp(ink, Trim.rgb, 0.12);
float3 color = paper;
if (uv.x < 0.03 || uv.x > 0.97 || uv.y < 0.04 || uv.y > 0.96)
    color = ink;
else if (uv.y > 0.74)
    color = badge;

int number = (int)clamp(round(CarNumber), 1.0, 24.0);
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
