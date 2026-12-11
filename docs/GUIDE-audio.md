# Guide: recording and processing real-world audio

> **Project check:** you're in **wake-sound-recorder** (`xavi-matos-sCguiC/wake-sound-recorder`), the alarm-sound recorder.
> Web app: `index.html` (live at https://xavi-matos-scguic.github.io/wake-sound-recorder/) · Command-line tool: `cli/` · Build: `Makefile`

This guide covers how to capture sound from real life ("IRL sources") with a phone or computer, how this project processes it, how transcription works, and what frequencies different sounds live at. It ends with a fact check on speakers being usable as microphones and the other way round.

---

## 1. Where things live in this project

| Piece | What it does | Runs on |
|---|---|---|
| `index.html` | Records from the mic (audio only), analyzes, transcribes speech, makes the alarm WAV | Any modern browser: desktop and mobile |
| `cli/` (Rust) | Same analysis, spectrogram PNG, alarm WAV with rumble filter | Linux (Ubuntu/HostArmada), macOS, Windows |
| `Makefile` + `scripts/check-env.sh` | Checks the environment (rule 23), builds, runs `make process` | Anywhere with `make` and `sh` (Windows: Git Bash or MSYS2) |
| `samples/sample.wav` | The first real-world test recording | n/a |
| `.github/workflows/pages.yml` | Publishes `index.html` to GitHub Pages on each push | GitHub Actions |

Quick run on any machine:

```sh
make setup                          # installs rustup if missing
make process IN=samples/sample.wav START=1.4 HP=150
# -> out/report.txt, out/report.json, out/spectrogram.png, out/wake-sound.wav
```

---

## 2. Capturing sound from real life

**Distance and level.** Hold the phone 20 to 50 cm from a voice or instrument. Closer gives more bass and more breath noise; farther gives more room echo. Aim for peaks around -6 to -1 dB. The analyzer's "Peak level" tells you, and anything at 0 dB has clipped (the "Clean, no clipping" check).

**Rumble is the most common problem.** Wind, handling the phone, traffic, air conditioning and footsteps all put energy below about 150 Hz. Our first sample had **82% of its energy below 300 Hz**, mostly rumble at about 55 Hz. Fixes:

- While recording: keep the phone still, put it down on something soft, shield the mic from wind.
- After recording: use the rumble filter (`--highpass 150`, or "Cut rumble below 150 Hz" on the web page).

**Phones process audio on their own.** Most phones apply echo cancellation, noise suppression and automatic gain to the mic. That's good for calls but bad for music and sound effects. Our recorder asks the browser to turn all three off (`echoCancellation`, `noiseSuppression` and `autoGainControl` set to false). Some phones ignore this request.

**Starting and stopping.** Leave a second of quiet before and after the sound, then trim it. Our sample had 1.47 s of near-silence at the start, which the "Starts right away" check flags.

**Formats.** The browser records in whatever the phone supports (WebM/Opus on Android and desktop Chrome, MP4/AAC on iPhone). The app decodes it and always saves **16-bit mono WAV**, which every platform and the Rust tool can read.

> **Project check:** still **wake-sound-recorder**. Next: what the processing steps actually do.

---

## 3. The processing pipeline

The web page and the Rust tool use the same steps in the same order:

1. **Trim**: keep only `--start` to `--end`.
2. **High-pass (optional)**: a 4th-order filter (24 dB per octave) at 150 Hz that removes rumble a phone speaker can't play anyway.
3. **Loop**: repeat the clip until it fills 30 s or 1 min, with 5 ms fades at each join so the loop doesn't click.
4. **Normalize**: scale so the loudest point sits at -1 dB.
5. **Fade in**: ramp up over 0 to 10 s for a gentler wake-up.
6. **Export**: 16-bit mono WAV at the original sample rate.

### What the analysis measures

| Readout | Meaning |
|---|---|
| Strongest pitch | The tallest peak in the average spectrum, refined between FFT bins, plus the nearest note name |
| Brightness | The spectral centroid, the "center of mass" of the spectrum. Higher means sharper or tinnier |
| Peak and RMS (average) level | dB relative to the digital maximum (0 dB) |
| Band shares | Energy in bass (<300 Hz), mid (300 Hz–2 kHz), presence (2–6 kHz) and air (>6 kHz) |
| Starts after | Time until the sound first reaches 10% of its peak |

### Worked example: `samples/sample.wav`

| | Raw (trimmed from 1.4 s) | After `--highpass 150` and normalize |
|---|---|---|
| Strongest pitch | 55 Hz (rumble) | 239 Hz (about A#3) |
| Brightness | 2.51 kHz | 3.05 kHz |
| Bass share | 84% | 54% |
| Phone-speaker check | Mostly bass ✗ | Cuts through ✓ |

---

## 4. Transcription notes

The web page can transcribe speech in the trimmed part of a recording with **Whisper** (the `Xenova/whisper-tiny` model through Transformers.js 4.3.2).

- **Runs on the device.** The first use downloads about 40 MB of model files, which the browser then caches. No audio is uploaded.
- **Whisper expects 16 kHz mono**, so the page converts the recording first. You'll see 16 kHz in many speech tools for this reason.
- **Language:** "Detect automatically" works, but picking the language helps with short clips.
- **Timestamps:** results come in segments with start and end times, and audio longer than 30 s is processed in overlapping 30 s chunks.
- **Non-speech sounds** like alarms, music or rumble can make Whisper invent words. Treat any transcript of a non-speech sound with suspicion.
- **Better input, better text:** be close to the speaker, cut rumble, and avoid two people talking at once.
- **Phones:** tiny is the smallest Whisper model and still accurate enough for clear speech. Larger models (base, small) are more accurate but slower and much larger to download.

The Rust tool doesn't transcribe yet. The plan for adding it (whisper-rs, bindings to whisper.cpp) is in [GUIDE-rust-web-c-mobile.md](GUIDE-rust-web-c-mobile.md).

> **Project check:** **wake-sound-recorder**, transcription section done. Next: frequencies.

---

## 5. Frequency guide

### Bands and what lives there

| Band | Range | What you hear | Phone mic | Phone speaker |
|---|---|---|---|---|
| Sub-bass | 20–60 Hz | Rumble, felt more than heard: wind, traffic, kick-drum thump | Weak (rolls off) | Almost nothing |
| Bass | 60–250 Hz | Warmth, body, low notes of voices and bass instruments | Partly | Very weak |
| Low-mid | 250–500 Hz | Fullness, and "boxiness" if there's too much | Good | Starts working |
| Mid | 500 Hz–2 kHz | Most melody and the core of speech vowels | Good | Good |
| Presence | 2–6 kHz | Clarity, consonants, attack; the ear is most sensitive here | Good | Good, often boosted |
| Air | 6–20 kHz | Sparkle, cymbals, breath, "s" sounds | Good up to about 10 kHz+ | Varies |

The ear is most sensitive between roughly 2 and 5 kHz, which is why the analyzer's "Cuts through" check looks for a brightness of 1 to 5 kHz.

### Fundamental ranges of common sources

The fundamental is the note you hear. Harmonics at 2×, 3×, 4×… the fundamental reach much higher.

| Source | Fundamental range |
|---|---|
| Piano | 27.5 Hz – 4.2 kHz (A0–C8) |
| Double bass / bass guitar | about 41 Hz – 250–300 Hz (E1 up) |
| Kick drum | about 30–150 Hz |
| Cello | about 65 Hz – 1 kHz |
| Guitar (acoustic) | about 82 Hz – 1.2 kHz (low E string is 82.4 Hz) |
| Male voice (bass/tenor) | about 85–500 Hz |
| Female voice (alto/soprano) | about 175 Hz – 1 kHz |
| Trumpet | about 165 Hz – 990 Hz |
| Violin | 196 Hz – about 3.1 kHz (G3 up) |
| Flute | about 262 Hz – 2.1 kHz (C4 up) |
| Whistling, birdsong, bells | roughly 1–4 kHz |

---

## 6. What phones capture easily

Two hardware facts shape everything here:

- **Phone microphones (MEMS) lose sensitivity below about 75–100 Hz.** They're built for voice, so very low notes come through weak.
- **Phone speakers produce very little below about 250 Hz,** and the phone speaker is often tuned around 500 Hz. Bass you record may not come back out of the phone at all.

**Easiest to capture and play back on a phone** (mostly 200 Hz – 5 kHz, moderate volume):

- Speaking and singing voice, especially alto, tenor and higher
- Acoustic guitar, ukulele, mandolin
- Violin, viola, flute, recorder, clarinet, harmonica
- Piano in the middle of the keyboard
- Whistles, bells, chimes, kalimba, glockenspiel, birdsong. These make great alarm sounds: bright, clear and they cut through.

**Harder:**

- **Bass guitar, double bass, tuba, kick drum, organ pedals.** Their fundamentals sit below what the mic and speaker handle. You still hear the pitch because the harmonics imply the missing fundamental, but the weight is lost.
- **Loud sources up close** (drum kit, brass, amplified music) can overload the mic and clip. Step back.
- **Cymbals and hi-hats**: very short attacks and lots of energy above 6 kHz. These can sound smeared after compression.
- **Anything outdoors in wind**: rumble swamps the sound unless you shield the mic.

> **Project check:** **wake-sound-recorder**. Last section: the speaker/microphone fact check.

---

## 7. Fact check: "Most speakers can be microphones, and vice versa"

**Verdict: mostly true for speakers, only sometimes true for microphones.**

**Speaker → microphone: yes, physically.** A normal loudspeaker or headphone driver is a *dynamic* (moving-coil) transducer: a coil attached to a cone, sitting in a magnetic field. Push current through the coil and the cone moves (a speaker). Move the cone with sound and the coil generates a current (Faraday's law), which makes it a microphone. This is called **reciprocity**, and simple intercoms use one driver for both jobs. In 2016, researchers at Ben-Gurion University showed malware ("SPEAKE(a)R") that silently re-tasks a PC's audio jack so plugged-in headphones record intelligible speech from several meters away.

Limits:

- It only works on **passive** drivers wired straight to the jack. Powered speakers (most Bluetooth and desktop speakers) have an amplifier in the way that only passes signal one direction.
- **Phone speakers** are tiny dynamic drivers, but they're wired to an output amplifier, so apps can't record from them.
- Quality is poor next to a real mic: low sensitivity and an uneven frequency response.

**Microphone → speaker: depends on the type.**

- **Dynamic microphones** (stage mics, some headsets): yes. They're the same mechanism in reverse, just faint.
- **Piezo elements** (buzzers, contact mics): yes, both ways.
- **Condenser, electret and MEMS microphones**, including every modern phone mic, cheap headset and laptop mic: effectively no. They sense movement through changes in capacitance and have no motor to push air, and MEMS mics include a one-way amplifier chip.

So the physics is real, and it matters for privacy: unplugged headphones are safest. But the statement doesn't hold for most microphones in use today, because those are MEMS or electret mics.

---

## Sources

- Guri et al., *SPEAKE(a)R: Turn Speakers to Microphones for Fun and Profit*, USENIX WOOT 2017: https://www.usenix.org/conference/woot17/workshop-program/presentation/guri · paper: https://arxiv.org/pdf/1611.07350
- University of Iowa physics demo, *Reciprocity: Speaker as a Microphone / Microphone as a Speaker*: https://instructional-resources.physics.uiowa.edu/demos/3e3020-reciprocity-speaker-microphone-microphone-speaker
- Hackaday, *Eavesdropping Via Headphones* (discussion of condenser mics not working in reverse): https://hackaday.com/2016/12/18/eavesdropping-via-headphones
- MEMS microphone low-frequency roll-off (US patent 10,589,984): https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/10589984
- Knowles, *Frequency Response and Latency of MEMS Microphones*: https://www.knowles.com/docs/default-source/default-document-library/frequency-response-and-latency-of-mems-microphones---theory-and-practice.pdf
- Small-speaker low-frequency limit around 250 Hz (US patent 9,596,530): https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/9596530
- Phone speaker resonance around 500 Hz (US patent 12,604,141): https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/12604141
- HyperPhysics, *Playing Ranges of Instruments*: https://hyperphysics.gsu.edu/hbase/Music/orchins.html
- LibreTexts, *Instrument Ranges*: https://human.libretexts.org/Workbench/From_Ear_to_Engineer/03%3A_Psychoacoustics/3.05%3A_Instrument_Ranges
- Zytrax, *Audio frequency ranges*: https://zytrax.com/tech/audio/audio.html
- Note frequencies (guitar and bass strings): https://www.seventhstring.com/resources/notefrequencies.html
