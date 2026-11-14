# Remaster port: music fixes to carry over

Found 2026-11-14 by recording the real Deluxe 1.1 game (Wine, PipeWire capture) and
matching the audio against libopenmpt renders of every order of `music/Insaniq2.mo3`.
Compared with the Godot "Insaniquarium Remaster" (v4.7.2 build), `scripts/audio_manager.gd`.

| Screen | Deluxe 1.1 (measured) | Remaster | Fix in the Rust port |
|---|---|---|---|
| Intro / title screen | `Insaniq2.mo3` from **order 37**, looping orders 37–44 (match 0.97–0.99) | `insaniq2_o50.ogg` (orders 50–57) | Play track 4 from order 37 on the intro screen |
| Tank 1 | order 0: orders 0–11 once (≈113.7 s), then **loops 2–11** (loop point ≈18.96 s) | `insaniq2_o0.ogg` looped from 0 s, so the ~19 s intro replays every loop | Stream the module live (`sexy_core::music`), repeat −1, as upstream already does |

Tone check (tank 1): Deluxe (BASS) and libopenmpt agree within ~0.5 dB below 6 kHz and in
stereo width; Deluxe is 1–2 dB softer above 6 kHz. Not audible enough to act on.

Remaster music map, for reference (`MUSIC` in `audio_manager.gd`): menu o45, title o50,
credits Lullaby, alien Alien.mo3 (loop offset 17.28 s), vtank o49 then o50, world1–4 o0/o12/o25/o37,
bonus o58; the remaster's extra tank (6) reuses world3.

User preference: keep the **original Deluxe music behaviour** (the old music), optionally with a
setting to pick the remaster's choices instead.
