# Voice & Dialogue Plan (`docs/VOICES.md`)

This document tracks the planned voice generation, voice acting/TTS banks, and dialogue script expansion for Wiel RTS.

## 1. Voice Profiles to Generate / Record

### Female Voices (Varied)
- **F1 — Marine / Tactical Soldier (alto, firm, radio-filtered)**: combat callouts, moving, reloading, welding/barricading, wounded.
- **F2 — Police / S.W.A.T. Officer (clear, authoritative)**: breach & clear callouts, sector clear, suspect spotted, perimeter orders.
- **F3 — Scientist / Researcher (measured, urgent under stress)**: specimen warnings, containment protocols, recruitment dialogue.
- **F4 — Civilian / Colonist (natural, varied age)**: fleeing, asking for help, trading/negotiating, gratitude.
- **F5 — Field Medic / Engineer (calm under fire)**: reviving, treating infection, repairing vehicles, sealing doors.

### Male Voices (Expanded Variety)
- **M1 — Veteran Marine (gravelly, steady)**: heavy gunner, suppressing fire, squad banter.
- **M2 — Young Rifleman (fast, energetic)**: flanking, grenade out, reloading.
- **M3 — Police / S.W.A.T. Lead (commanding)**: stack up, flashbang out, room clear.
- **M4 — Colony Engineer / Mechanic (practical)**: welding bulkheads, fixing APCs, building barricades.
- **M5 — Scientist / Officer (formal, analytical)**: tactical briefings, anomaly reports, mission updates.
- **M6 — Civilian (varied)**: panic, barter, evacuation pleas.

### Sci-Fi AI & Station PA Alarm Voices
- **AI-1 — Station Synthetic Female PA (clean, slightly resonant, calm even in crisis)**:
  - *"Warning: containment breach detected in Sector 4."*
  - *"Bulkhead door sealed. Structural integrity reinforced."*
  - *"Alert: hostile bio-signatures approaching perimeter."*
  - *"Caution: bulkhead integrity critical. Evacuation recommended."*
  - *"Security door unsealed. Atmospheric lock disengaged."*
  - *"Biohazard level elevated. Medical quarantine active."*
- **AI-2 — Military Tactical AI / Dropship Computer (clipped, synthetic neutral)**:
  - *"Armor integrity below twenty percent."*
  - *"Turret online. Hostile lock confirmed."*
  - *"Vehicle hull damaged. Field repair advised."*

## 2. Script Categories to Write

Each archetype needs short, punchy lines (1–3 seconds) grouped by event:
1. **Civilians**: idle chatter, greeting, scared/fleeing, pleading for escort, negotiating payment/items, rescued/safe.
2. **Sci-Fi Personnel (Colonists, Station Crew, Habitat Techs)**: shift reports, hull/airlock checks, spore/xeno panic, agreeing to join for safety or credits.
3. **Military (Marines, Gunners, Medics, Engineers)**: order acknowledged, moving to cover, welding door, barricading window, repairing vehicle, reloading, grenade out, man down, enemy neutralized.
4. **Police / S.W.A.T.**: stacking on door, breaching, flashbang out, room clear, holding perimeter, civilian secured.
5. **Scientists**: data/sample remarks, infection analysis, warning about hive/chimera, offering medkits or intel.
6. **Officers / Commanders**: mission briefings, wave warnings, extraction countdown, squad regroup orders.

## 3. Technical Integration Plan
- Store compressed voice banks or synthesized formant/WAV assets under `assets/voices/` (embedded or streamed cleanly on startup without hot-loop allocations).
- Route voice playback through a dedicated `VOICES` bus in `wiel_engine::audio` with spatial attenuation + radio bandpass option for squad comms.
- Map `(Gender, Archetype, VoiceVariant, LineEvent)` in `src/game/sound.rs` with cooldowns so units never talk over each other.
