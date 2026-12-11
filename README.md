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
