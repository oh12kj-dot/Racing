# Race voice: progression, not more takes

The original English bank already has 1,136 clips. The issue was selection:
for example, in one 160-second live replay a persistent P1–P2 chase drew
two nearly equivalent pressure calls, while the in-car engineer twice used
a generic defense observation. More recordings or a longer cooldown alone
would not fix either issue.

- A story belongs to an unordered pair, so changing rank or cue labels cannot
  make the same battle a new story. Closing, immediate pressure, genuine
  overlap, an established clear lead, and a recorded pass are different facts.
  Position, measured distance, and a sustained observation qualify a call.
  A second chase description needs significant additional closing; a long but
  static clear lead is not reannounced.
- Keep the start/finish, pit events, and timed results. Hold fresh fastest lap
  information briefly while another clip finishes, consider different verified
  battles in the field, and only offer generic context once per playback.
- In-car calls prioritize an actual obstacle and spotter overlap/clearance.
  A stable spatial time estimate or corroborated timing-line interval gives a
  short spoken gap, with a material-change threshold. Automatic driver replies
  are reserved for strategy commands; existing pit and checkered exchanges
  retain their baked English speech and subtitles.
- Voice bank, role genders, radio processing, volume and bilingual subtitle
  settings are unchanged. The numeric observation is an estimate, not a
  claim to independent official timing; left/right is not invented for an
  existing generic alongside clip.

For an A/B test, use the same native seed, lap format, exact replay interval
and start-camera script. Capture the live broadcast and passenger-seat radio
with `-SimAppVoiceCastReport` enabled. Run
`python tools/ue_build/check_voice_semantics.py --baseline BEFORE_CAST BEFORE_RADIO --candidate AFTER_CAST AFTER_RADIO`.
Review actual cue/subject pairs, content coverage, speech seconds and longest
inter-call gaps together; distinct recordings are not distinct race facts.

