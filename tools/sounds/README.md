# Sounds and voices

Everything in `game/assets/sounds` is computed by a script here; everything in `game/assets/voices` is spoken by open speech models from
the texts of the scenarios. No recording was used.

    python3 tools/sounds/build.py [names…]                      # sounds (all: 1 to 4 minutes), then new or changed speech
    python3 tools/sounds/check.py [names…] [--sheet folder]     # length, loudness, peak, spectrum, loop seam; spectrograms

A name is a file (`rain_open`), a family (`knock_pipe`), a folder (`loop` `shot` `music` `voices`) or a module (`water`).

Needs Python 3.12 with numpy and scipy, and ffmpeg. New speech also needs `uv`, an NVIDIA card with 3 GB free for Japanese and 5 GB for
English, and, the first time, 18 GB of models, which land in `$HD_CACHE/raw/speech` (default `~/.cache/helpful-drones`). While others fill the
card it waits, and an interrupted run goes on where it stopped.

## In the game

48 kHz Ogg Vorbis. Files are level within their class, so the mixer sets only what differs in the world.

| Class | Where | Channels | Loudness (BS.1770) |
|---|---|---|---|
| Loops | `sounds/loop` | mono; `town_morning` stereo | −23 LUFS, whole loop; `fire_crackle` −24, for its snaps |
| Single sounds | `sounds/shot` | mono; `quake_rumble` stereo | −20 LUFS, loudest 400 ms |
| Interface | `sounds/shot` | stereo; `tick` mono | −27 LUFS, loudest 400 ms; `tick` is quieter still |
| Alarms: `alarm_battery` `alarm_link` `quake_warning` | `sounds/shot` | mono; `alarm_battery` stereo | −21 LUFS, loudest 400 ms |
| Music | `sounds/music` | stereo | −20 LUFS, whole piece |
| Speech | `voices/ja` `voices/en` | mono | −19 LUFS, whole line |

True peak stays below −1 dBTP everywhere.

- **Loops** close without a seam and are marked `loop=true` in the `*.import` notes beside them. Start each player at a random place, so that
  two equal vehicles do not run in step.
- **`quake_warning`** is one turn of 1.2 s: repeat it for as long as the warning stands.
- **Variants** are numbered from 1 (`rubble_small_1`…): pick one at random, never the same twice.
- **Pitch** follows the machine: `rotor_*` and `motor_whine` are made at 45 rev/s (`pitch_scale = speed / 45`), `crawler_*` at 1 m/s. Rotor noise
  grows by about 17 dB per doubling of speed.
- **Distance** is already in `*_far`, `breach`, `siren_far` and `town_morning`: no low-pass on top. `knock_*` and `*_muffled` have come through rubble.
- **Speech is clean**: radio colour is the game's business; `radio_open`, `radio_close` and `radio_hiss` go with it.

Levels at one metre as the simulation has them (`crates/sim/src/unit.rs`, `ops/watch.rs`), dB(A): aircraft 89, crawler 66 moving and 36 still, boat
62–78, helicopter 118.

## How it is made

| File | Holds |
|---|---|
| `rotors` `machines` `weather` `water` `fire` `town` `impacts` `signals` `music` | the generators; a line above each says what it is meant to be |
| `kit/core` | noise, filters and slow randomness, for rings (loops) and for lines (single sounds) |
| `kit/matter` | bars, plates and lumps that are struck; bubbles |
| `kit/events` | many small sounds scattered in time |
| `kit/space` | air, streets, valleys, hollows under rubble |
| `kit/instruments` | felt piano, strings, struck bars |
| `kit/master` `kit/catalogue` | loudness, peaks, files; the classes above |
| `voices.py` `speech/` | who says what, the engines, the listener and the judge, the best take |

Loops are computed on a ring: filters, noise and events wrap around, so there is nothing to crossfade. A new sound is a function with
`@loop(seconds)` or `@shot(variants)` above it. Seeds come from names: the same script gives the same file.

## Voices

| File | Made from |
|---|---|
| `{scenario}_{person}_{index}` | `story` of a person in `sites/*/{scenario}.json`, index from 0 |
| `{scenario}_note_{index}` | the `note` events of the scenario, counted among themselves from 0 |
| `call_{elder_f,woman,man}_{1,2,3}`, also `…_muffled` | `calls` in `speech/directions.json` |
| all others | the key in `lines.json` |

After a scenario or `lines.json` has changed, run `python3 tools/sounds/build.py voices`. `voices.lock.json` remembers what each file was made
from, so only new and changed lines are spoken, and lines nobody wants any more are removed.

- **A new person** needs nothing: they get a voice of their own from `look` and `age`. To choose it, describe them in `speech/cast.json`.
- **One voice per person for good**: it is kept as a recording in `speech/voices`, and every line is spoken like it. Another one:
  `python3 tools/sounds/voices.py --recast ja/haruko`.
- **How a line is said** (Japanese): give it delivery tags in `speech/directions.json`. Names an engine misreads go to `readings` there.
- **Checked by machines**: of several takes the one a recogniser understands best is kept and, among equals, the one that sounds most natural
  to a model taught by listening panels. What they found stands in the lock file; a line still misheard after three rounds is printed with
  “listen to”.

## Sources and licences

The sounds and the music are original and computed from scratch. The models below were run on this machine; none of them is part of the
repository, and their licences leave the output free to use and to pass on.

| Part | Model | Licence |
|---|---|---|
| Japanese voices | [Irodori-TTS-v5-Small](https://huggingface.co/Aratako/Irodori-TTS-v5-Small) with [Semantic-DACVAE-Japanese-32dim](https://huggingface.co/Aratako/Semantic-DACVAE-Japanese-32dim) | MIT, © 2026 Aratako |
| English voices | [Qwen3-TTS-12Hz-1.7B](https://github.com/QwenLM/Qwen3-TTS) VoiceDesign and Base | Apache-2.0, © 2026 Alibaba Cloud |
| Checking only | [whisper-large-v3-turbo](https://huggingface.co/openai/whisper-large-v3-turbo) | MIT, © 2022 OpenAI |
| Checking only | [UTMOS22](https://github.com/sarulab-speech/UTMOS22) by way of [SpeechMOS](https://github.com/tarepan/SpeechMOS) | MIT, © 2022 Saruwatari & Koyama laboratory, The University of Tokyo; © 2023 tarepan |

The credit to show in the game is `game/assets/voices/CREDITS.txt`.

- Every voice was invented from a written description. Irodori-TTS asks that nobody's voice be imitated without consent and that nobody be misled
  with it: keep to that, and never use these files as real emergency messages.
- Japanese files carry the engine's inaudible watermark ([SilentCipher](https://github.com/sony/silentcipher), MIT), which marks them as synthetic.
- `quake_warning` was kept apart on purpose from the public signals (NHK, area mail, J-Alert). Do not replace it with an imitation of them.
