# Wake sound recorder

A single-page web tool for phones: record a sound from the microphone (audio only, never the camera), see its waveform, spectrogram and spectrum, check whether it will work as a morning alarm, then trim, fade in, loop, normalize and download it as a WAV file.

Everything runs in the browser. No audio is uploaded anywhere.

## Using it

1. Open the GitHub Pages site and tap **Record**. Allow microphone access.
2. Tap **Stop**, then trim with the Start and End sliders.
3. Pick the fade-in and loop length, tap **Preview alarm**, then **Save as WAV**.

Setting it as an alarm:

- **Android:** Clock › your alarm › sound › add a sound or "your sounds" › pick `wake-sound.wav`.
- **iPhone:** open the WAV in GarageBand, Share › Ringtone, then Clock › Alarm › Sound.

Microphone access needs a secure (https) address, which GitHub Pages provides.

Speech in a recording can be transcribed on the page, on your device (Whisper, about 40 MB downloaded the first time).

## Command-line tool (Linux, macOS, Windows)

```sh
make setup                                             # installs rustup if missing (rule 23)
make process IN=samples/sample.wav START=1.4 HP=150   # report, JSON, spectrogram, alarm WAV in out/
make test                                              # unit tests + every case in tests/cases.json
make test TEST_IN=my.wav START=1 HP=150                # also test your own recording
```

Every build runs `scripts/check-env.sh` first. On a problem, it prints a readable line and an `ENV_ERROR code=… found=… expected=… fix=…` line, then stops.

On GitHub, **Actions › Tests › Run workflow** runs the tests on Ubuntu, macOS and Windows, with optional fields for your own file, trim and rumble filter.

## Guides

- [Recording and processing real-world audio](docs/GUIDE-audio.md): capture tips, the pipeline, transcription, frequency charts, what phones capture well, and whether speakers are also microphones
- [Rust to the web (WebAssembly), C, and mobile](docs/GUIDE-rust-web-c-mobile.md)

## Hosting on your own server (HostArmada, Ubuntu)

The whole app is one static file, `index.html`, with no build step and no server code. It works the same on desktop and mobile browsers.

1. Copy `index.html` into a folder your web server serves, for example `/var/www/wake-sound/` (Apache or nginx), or `public_html/wake-sound/` if you use cPanel.
2. Serve it over **https** (for example a Let's Encrypt certificate via `certbot`). Without https, browsers will block the microphone.
3. Open `https://<your-domain>/wake-sound/` and tap **Record**.
