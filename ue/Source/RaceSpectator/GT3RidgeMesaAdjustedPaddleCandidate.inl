// Independent visual-only adjustment proposal, not complete native integration.
// Actual V17 static native wheel mesh and exact source blade/rod/marks; 26 pose samples/style.
// No legacy changes. Visual dimensions approximate; actual OEM CAD unavailable.
// DriverWear/GT3 source: keep existing old hinge tube; add new hinge same radius/length;
// connect original/new shaft ends with two 0.3cm-radius fixed metal braces at Z=0.95/3.55.
// Moving blade/rod/marks keep original local vertices relative to ORIGINAL pivot.
// Put component at new pivot + actual wheel rotation; exact original 12.5 degree travel.
// Pressure0 uses action-ready finger, not rest. Approach/release must interpolate to/from angles0 before/after physical pull.
// Ridge index only may open from actual rim during approach/early pull; retain other five groups.
// Mesa middle retains all six. Axes as road_final_contact_constraints.digit_pose.
struct FGT3AdjustedPaddleVisual { double ForwardCm; double InboardCm; int Digit; /* actual V17 finger ordinal: 0=little,1=ring,2=middle,3=index */ double Angles[2][5][4]; };
static constexpr FGT3AdjustedPaddleVisual GT3RidgeMesaAdjustedPaddles[2]={
    // Raw style 2; pose SHA facaaffcee3cf9f3fb09c150b06989601aad13d34dec56d214d795a7bda7c549, brace SHA a57a1f3adc4c7648fa6ce86ff05bb32d14f3f16c1a801f1160d028d6a3b684d7
    {2.5,1.0,3,{
        {
            {7.337518826,0.036460365,-12.867979185,10.131094927},
            {1.613621296,0.165873970,-2.641399463,1.710996000},
            {0.416300545,-0.049494938,0.827983137,-0.202227597},
            {1.119395425,-0.560357386,1.691207659,-0.441624996},
            {0.000000000,0.000000000,0.000000000,0.000000000},
        },
        {
            {-7.337657761,0.036300172,-12.867535817,10.130858951},
            {-1.613831238,0.165718449,-2.641027397,1.710753544},
            {-0.416193762,-0.049654758,0.828461342,-0.202367869},
            {-1.119163828,-0.560513107,1.691480335,-0.441702681},
            {0.000000000,0.000000000,0.000000000,0.000000000},
        },
    }},
    // Raw style 3; pose SHA 264ffe01e179c1e114d4941a2e3e1cf9de67ea3939c7cac4b207b44743d2e4d7, brace SHA 24e51479a5581b85143b16b5cdff77c2920254c41b56be9c749197ed2ab62da3
    {1.5,1.0,2,{
        {
            {-2.279654217,0.755582650,-1.280793648,-0.052246388},
            {0.279432811,-0.071651819,0.126064934,0.015397970},
            {-0.556182345,0.114593327,-0.303529946,-0.059426827},
            {-0.164023236,-0.003792748,-0.099730273,-0.025997754},
            {0.061161103,-0.022932925,0.038562596,0.010033262},
        },
        {
            {2.279584021,0.755400969,-1.280667174,-0.052207982},
            {-0.279470702,-0.071842968,0.126213218,0.015410182},
            {0.556120274,0.114393611,-0.303345628,-0.059388728},
            {0.163922387,-0.004005166,-0.099503487,-0.025938040},
            {-0.061144511,-0.023132261,0.038716934,0.010073187},
        },
    }},
};
