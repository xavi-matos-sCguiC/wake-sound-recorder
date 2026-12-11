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

## Hosting on your own server (HostArmada, Ubuntu)

The whole app is one static file, `index.html`, with no build step and no server code. It works the same on desktop and mobile browsers.

1. Copy `index.html` into a folder your web server serves, for example `/var/www/wake-sound/` (Apache or nginx), or `public_html/wake-sound/` if you use cPanel.
2. Serve it over **https** (for example a Let's Encrypt certificate via `certbot`). Without https, browsers will block the microphone.
3. Open `https://<your-domain>/wake-sound/` and tap **Record**.
