//! wake-sound: analyze a WAV recording and turn it into an alarm tone.
//! Same analysis as the web page (index.html), for desktops and servers.

use rustfft::{num_complex::Complex, FftPlanner};
use serde_json::json;
use std::{env, f64::consts::PI, process};

const NOTES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

const USAGE: &str = "wake-sound <command> <input.wav> [options]

Commands:
  analyze      Print length, pitch, loudness, brightness and the alarm checklist
  spectrogram  Write a spectrogram picture        (-o out.png, default spectrogram.png)
  alarm        Write an alarm-ready WAV           (-o out.wav, default wake-sound.wav)

Options:
  --start <s>      Trim start in seconds (default 0)
  --end <s>        Trim end in seconds (default: end of file)
  --json           analyze: print JSON instead of text
  --fade <s>       alarm: fade-in seconds (default 5)
  --loop <s>       alarm: repeat to fill this many seconds, 0 = off (default 30)
  --no-normalize   alarm: keep the original level
  --highpass <hz>  alarm: cut rumble below this frequency, 0 = off (try 150)
  -o <path>        Output file";

struct Audio {
    sr: u32,
    x: Vec<f32>,
}

fn read_wav(path: &str) -> Result<Audio, String> {
    let mut r = hound::WavReader::open(path).map_err(|e| format!("can't open {path}: {e}"))?;
    let s = r.spec();
    let ch = s.channels.max(1) as usize;
    let raw: Vec<f32> = match s.sample_format {
        hound::SampleFormat::Float => r
            .samples::<f32>()
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?,
        hound::SampleFormat::Int => {
            let m = (1i64 << (s.bits_per_sample - 1)) as f32;
            r.samples::<i32>()
                .map(|v| v.map(|v| v as f32 / m))
                .collect::<Result<_, _>>()
                .map_err(|e| e.to_string())?
        }
    };
    let n = raw.len() / ch;
    let x = (0..n)
        .map(|i| raw[i * ch..i * ch + ch].iter().sum::<f32>() / ch as f32)
        .collect();
    Ok(Audio { sr: s.sample_rate, x })
}

fn write_wav(path: &str, sr: u32, x: &[f32]) -> Result<(), String> {
    let spec = hound::WavSpec { channels: 1, sample_rate: sr, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).map_err(|e| format!("can't write {path}: {e}"))?;
    for &v in x {
        let c = v.clamp(-1.0, 1.0);
        let s = if c < 0.0 { c * 32768.0 } else { c * 32767.0 };
        w.write_sample(s as i16).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}

fn db(v: f64) -> f64 {
    if v > 0.0 { 20.0 * v.log10() } else { f64::NEG_INFINITY }
}

fn hann(n: usize) -> Vec<f64> {
    (0..n).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / (n - 1) as f64).cos()).collect()
}

/// Magnitude spectrum of x[start..start+n] (zero-padded past the end).
fn spectrum(fft: &dyn rustfft::Fft<f64>, x: &[f32], start: usize, win: &[f64]) -> Vec<f64> {
    let n = win.len();
    let mut buf: Vec<Complex<f64>> = (0..n)
        .map(|i| Complex::new(*x.get(start + i).unwrap_or(&0.0) as f64 * win[i], 0.0))
        .collect();
    fft.process(&mut buf);
    buf[..n / 2].iter().map(|c| c.norm()).collect()
}

fn note_of(f: f64) -> String {
    if f <= 0.0 {
        return "-".into();
    }
    let n = (12.0 * (f / 440.0).log2() + 69.0).round() as i64;
    format!("{}{}", NOTES[n.rem_euclid(12) as usize], n.div_euclid(12) - 1)
}

struct Analysis {
    dur: f64,
    peak: f64,
    rms: f64,
    clip: f64,
    lead: f64,
    tail: f64,
    pitch: f64,
    centroid: f64,
    bands: [f64; 4],
    gain_db: f64,
}

fn analyze(seg: &[f32], sr: u32) -> Result<Analysis, String> {
    let n = seg.len();
    if n < 2048 {
        return Err("the selection is too short to analyze (needs about 0.05 s or more)".into());
    }
    let sr_f = sr as f64;
    let (mut peak, mut sum, mut clip) = (0f64, 0f64, 0usize);
    for &v in seg {
        let a = v.abs() as f64;
        peak = peak.max(a);
        sum += a * a;
        if a >= 0.999 {
            clip += 1;
        }
    }
    let rms = (sum / n as f64).sqrt();
    let thr = (peak * 0.1) as f32;
    let lead = seg.iter().position(|v| v.abs() >= thr).unwrap_or(n);
    let last = seg.iter().rposition(|v| v.abs() >= thr).unwrap_or(0);

    let nfft = 4096;
    let win = hann(nfft);
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let frames = ((n.saturating_sub(nfft)) / (nfft / 2)).clamp(1, 60);
    let step = (n.saturating_sub(nfft) / frames).max(1);
    let mut avg = vec![0f64; nfft / 2];
    for k in 0..frames {
        let m = spectrum(fft.as_ref(), seg, k * step, &win);
        for (a, v) in avg.iter_mut().zip(m) {
            *a += v * v / frames as f64;
        }
    }
    avg.iter_mut().for_each(|a| *a = a.sqrt());

    let (mut pb, mut pv, mut cs, mut ms) = (0usize, 0f64, 0f64, 0f64);
    let mut bands = [0f64; 4];
    for (i, &v) in avg.iter().enumerate().skip(1) {
        let f = i as f64 * sr_f / nfft as f64;
        if f >= 40.0 && v > pv {
            pv = v;
            pb = i;
        }
        cs += f * v;
        ms += v;
        let bi = if f < 300.0 { 0 } else if f < 2000.0 { 1 } else if f < 6000.0 { 2 } else { 3 };
        bands[bi] += v * v;
    }
    let mut pitch = 0.0;
    if pb > 0 && pb < nfft / 2 - 1 {
        let (a, b, c) = (avg[pb - 1], avg[pb], avg[pb + 1]);
        let den = a - 2.0 * b + c;
        let d = if den != 0.0 { 0.5 * (a - c) / den } else { 0.0 };
        pitch = (pb as f64 + d) * sr_f / nfft as f64;
    }
    let tot: f64 = bands.iter().sum::<f64>().max(f64::MIN_POSITIVE);
    bands.iter_mut().for_each(|b| *b /= tot);
    Ok(Analysis {
        dur: n as f64 / sr_f,
        peak,
        rms,
        clip: clip as f64 / n as f64,
        lead: lead as f64 / sr_f,
        tail: (n - 1 - last) as f64 / sr_f,
        pitch,
        centroid: if ms > 0.0 { cs / ms } else { 0.0 },
        bands,
        gain_db: if peak > 0.0 { db(0.891 / peak) } else { 0.0 },
    })
}

/// The alarm checklist: (passes, title, detail). Same rules as the web page.
fn checklist(a: &Analysis) -> Vec<(bool, String, String)> {
    let mut l = vec![];
    l.push(if a.dur < 3.0 {
        (false, "Short clip".into(), "Under 3 seconds. Loop it so it keeps going until you wake.".into())
    } else if a.dur > 60.0 {
        (false, "Long clip".into(), "Over a minute. Trim to the best part.".into())
    } else {
        (true, "Good length".into(), format!("{:.1} s works well as an alarm and loops cleanly.", a.dur))
    });
    l.push(if a.lead > 0.5 {
        (false, "Slow start".into(), format!("{:.2} s of near-silence first. Trim the start (--start).", a.lead))
    } else {
        (true, "Starts right away".into(), "The sound begins within half a second.".into())
    });
    let r = db(a.rms);
    l.push(if r < -26.0 {
        (false, "On the quiet side".into(), format!("Average {r:.1} dB. Normalizing adds about {:.0} dB.", a.gain_db.max(0.0)))
    } else {
        (true, "Loud enough".into(), format!("Average {r:.1} dB."))
    });
    l.push(if a.clip > 0.001 {
        (false, "Some distortion".into(), format!("{:.2}% of samples hit the ceiling.", a.clip * 100.0))
    } else {
        (true, "Clean, no clipping".into(), "Nothing hits the ceiling.".into())
    });
    let c = a.centroid;
    l.push(if a.bands[0] > 0.6 {
        (false, "Mostly bass".into(), "Phone speakers barely play below 300 Hz, so it may sound weak.".into())
    } else if c < 800.0 {
        (false, "Soft and warm".into(), format!("Brightness {:.2} kHz. Gentle, may not cut through deep sleep.", c / 1000.0))
    } else if c > 5000.0 {
        (false, "Very bright".into(), format!("Brightness {:.1} kHz. Effective but may feel harsh; use a fade-in.", c / 1000.0))
    } else {
        (true, "Cuts through".into(), "Most energy sits where ears are most sensitive (1-5 kHz).".into())
    });
    l
}

/// 4th-order (24 dB/octave) Butterworth-style high-pass: two RBJ biquads, Q = 0.707.
fn highpass(x: &[f32], sr: u32, fc: f64) -> Vec<f32> {
    let w = 2.0 * PI * fc / sr as f64;
    let (cs, al) = (w.cos(), w.sin() * std::f64::consts::FRAC_1_SQRT_2);
    let a0 = 1.0 + al;
    let (b0, b1, b2) = ((1.0 + cs) / 2.0 / a0, -(1.0 + cs) / a0, (1.0 + cs) / 2.0 / a0);
    let (a1, a2) = (-2.0 * cs / a0, (1.0 - al) / a0);
    let mut y: Vec<f64> = x.iter().map(|&v| v as f64).collect();
    for _ in 0..2 {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for v in y.iter_mut() {
            let x0 = *v;
            let o = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = x0;
            y2 = y1;
            y1 = o;
            *v = o;
        }
    }
    y.into_iter().map(|v| v as f32).collect()
}

fn render_alarm(seg: &[f32], sr: u32, fade: f64, loop_s: f64, normalize: bool, hp: f64) -> Vec<f32> {
    let filtered;
    let seg = if hp > 0.0 {
        filtered = highpass(seg, sr, hp);
        &filtered[..]
    } else {
        seg
    };
    let len = seg.len();
    let target = len.max((loop_s * sr as f64).round() as usize);
    let edge = ((0.005 * sr as f64) as usize).min(len / 4).max(1);
    let mut out = vec![0f32; target];
    let mut o = 0;
    while o < target {
        for i in 0..len.min(target - o) {
            let mut v = seg[i];
            if i < edge {
                v *= i as f32 / edge as f32;
            } else if i > len - edge {
                v *= (len - i) as f32 / edge as f32;
            }
            out[o + i] = v;
        }
        o += len;
    }
    let pk = out.iter().fold(0f32, |m, v| m.max(v.abs()));
    let g = if normalize && pk > 0.0 { 0.891 / pk } else { 1.0 };
    let fd = (fade * sr as f64) as usize;
    for (i, v) in out.iter_mut().enumerate() {
        *v *= g * if i < fd { i as f32 / fd as f32 } else { 1.0 };
    }
    out
}

fn ramp(t: f64) -> [u8; 3] {
    const S: [[f64; 3]; 5] = [[42., 21., 48.], [122., 36., 90.], [255., 107., 74.], [255., 210., 63.], [255., 248., 220.]];
    let p = t.clamp(0.0, 1.0) * 4.0;
    let i = (p.floor() as usize).min(3);
    let f = p - i as f64;
    let mut c = [0u8; 3];
    for k in 0..3 {
        c[k] = (S[i][k] + (S[i + 1][k] - S[i][k]) * f).round() as u8;
    }
    c
}

fn write_spectrogram(path: &str, seg: &[f32], sr: u32) -> Result<(), String> {
    let (w, h, n) = (800usize, 300usize, 2048usize);
    if seg.len() < n {
        return Err("the selection is too short for a spectrogram".into());
    }
    let win = hann(n);
    let fft = FftPlanner::<f64>::new().plan_fft_forward(n);
    let (fmin, fmax) = (50f64, (sr as f64 / 2.0).min(12000.0));
    let hop = ((seg.len() - n) / w).max(1);
    let mut img = vec![0u8; w * h * 3];
    for c in 0..w {
        let m = spectrum(fft.as_ref(), seg, c * hop, &win);
        for r in 0..h {
            let f = fmin * (fmax / fmin).powf(1.0 - r as f64 / (h - 1) as f64);
            let bin = ((f / sr as f64 * n as f64).round() as usize).min(n / 2 - 1);
            let v = (db(m[bin] / n as f64 * 4.0) + 90.0) / 80.0;
            img[(r * w + c) * 3..(r * w + c) * 3 + 3].copy_from_slice(&ramp(v));
        }
    }
    let file = std::fs::File::create(path).map_err(|e| format!("can't write {path}: {e}"))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(&img).map_err(|e| e.to_string())
}

fn num(args: &[String], key: &str, def: f64) -> Result<f64, String> {
    match args.iter().position(|a| a == key) {
        Some(i) => args
            .get(i + 1)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0)
            .ok_or(format!("{key} needs a number of seconds")),
        None => Ok(def),
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 2 || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return if args.len() < 2 { Err("missing command or input file".into()) } else { Ok(()) };
    }
    let (cmd, input) = (args[0].as_str(), args[1].as_str());
    let opts = &args[2..];
    let out = opts.iter().position(|a| a == "-o").and_then(|i| opts.get(i + 1)).cloned();
    let audio = read_wav(input)?;
    let total = audio.x.len() as f64 / audio.sr as f64;
    let start = num(opts, "--start", 0.0)?;
    let end = num(opts, "--end", total)?.min(total);
    if end <= start {
        return Err(format!("--end ({end:.2}) must be after --start ({start:.2})"));
    }
    let seg = &audio.x[(start * audio.sr as f64) as usize..(end * audio.sr as f64) as usize];

    match cmd {
        "analyze" => {
            let a = analyze(seg, audio.sr)?;
            let checks = checklist(&a);
            if opts.iter().any(|o| o == "--json") {
                let v = json!({
                    "file": input, "sample_rate": audio.sr, "recorded_s": total,
                    "selection": {"start_s": start, "end_s": end, "length_s": a.dur},
                    "pitch_hz": a.pitch, "note": note_of(a.pitch), "brightness_hz": a.centroid,
                    "peak_db": db(a.peak), "rms_db": db(a.rms), "clipping_fraction": a.clip,
                    "start_delay_s": a.lead, "end_silence_s": a.tail, "normalize_gain_db": a.gain_db,
                    "bands": {"bass_lt_300": a.bands[0], "mid_300_2k": a.bands[1], "presence_2k_6k": a.bands[2], "air_gt_6k": a.bands[3]},
                    "checklist": checks.iter().map(|(ok, t, d)| json!({"ok": ok, "title": t, "detail": d})).collect::<Vec<_>>()
                });
                println!("{}", serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?);
            } else {
                println!("{input}: {total:.2} s recorded at {} Hz, analyzing {start:.2}-{end:.2} s", audio.sr);
                println!("  Length           {:.2} s", a.dur);
                println!("  Strongest pitch  {:.0} Hz (about {})", a.pitch, note_of(a.pitch));
                println!("  Brightness       {:.2} kHz", a.centroid / 1000.0);
                println!("  Peak level       {:.1} dB", db(a.peak));
                println!("  Average loudness {:.1} dB RMS", db(a.rms));
                println!("  Starts after     {:.2} s   (quiet at end: {:.2} s)", a.lead, a.tail);
                println!("  Bands            bass {:.0}%  mid {:.0}%  presence {:.0}%  air {:.0}%", a.bands[0] * 100.0, a.bands[1] * 100.0, a.bands[2] * 100.0, a.bands[3] * 100.0);
                println!("\nWill it wake you?");
                for (ok, t, d) in checks {
                    println!("  [{}] {t}: {d}", if ok { "ok" } else { "!!" });
                }
            }
        }
        "spectrogram" => {
            let p = out.unwrap_or("spectrogram.png".into());
            write_spectrogram(&p, seg, audio.sr)?;
            println!("Wrote {p}");
        }
        "alarm" => {
            let p = out.unwrap_or("wake-sound.wav".into());
            let hp = num(opts, "--highpass", 0.0)?;
            let x = render_alarm(seg, audio.sr, num(opts, "--fade", 5.0)?, num(opts, "--loop", 30.0)?, !opts.iter().any(|o| o == "--no-normalize"), hp);
            write_wav(&p, audio.sr, &x)?;
            println!("Wrote {p} ({:.1} s)", x.len() as f64 / audio.sr as f64);
        }
        other => return Err(format!("unknown command '{other}'. Use analyze, spectrogram or alarm.")),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("wake-sound: {e}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 48_000;

    fn sine(freq: f64, secs: f64, amp: f32) -> Vec<f32> {
        (0..(secs * SR as f64) as usize)
            .map(|i| amp * (2.0 * PI * freq * i as f64 / SR as f64).sin() as f32)
            .collect()
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn note_names() {
        assert_eq!(note_of(440.0), "A4");
        assert_eq!(note_of(261.63), "C4");
        assert_eq!(note_of(55.0), "A1");
        assert_eq!(note_of(0.0), "-");
    }

    #[test]
    fn finds_pitch_of_a_sine() {
        for f in [220.0, 440.0, 1000.0, 3000.0] {
            let a = analyze(&sine(f, 1.0, 0.5), SR).unwrap();
            assert!((a.pitch - f).abs() < 2.0, "expected {f}, got {}", a.pitch);
        }
    }

    #[test]
    fn levels_of_a_sine() {
        let a = analyze(&sine(1000.0, 1.0, 0.5), SR).unwrap();
        assert!((db(a.peak) - db(0.5)).abs() < 0.1);
        assert!((db(a.rms) - db(0.5 / 2f64.sqrt())).abs() < 0.1);
        assert_eq!(a.clip, 0.0);
        assert!(a.lead < 0.01);
    }

    #[test]
    fn measures_leading_silence() {
        let mut x = vec![0.0; SR as usize]; // 1 s of silence
        x.extend(sine(1000.0, 1.0, 0.5));
        let a = analyze(&x, SR).unwrap();
        assert!((a.lead - 1.0).abs() < 0.01, "lead {}", a.lead);
    }

    #[test]
    fn bands_follow_the_tone() {
        let low = analyze(&sine(100.0, 1.0, 0.5), SR).unwrap();
        let mid = analyze(&sine(1000.0, 1.0, 0.5), SR).unwrap();
        let pres = analyze(&sine(3000.0, 1.0, 0.5), SR).unwrap();
        assert!(low.bands[0] > 0.9);
        assert!(mid.bands[1] > 0.9);
        assert!(pres.bands[2] > 0.9);
        assert!(checklist(&low).iter().any(|(ok, t, _)| !ok && t == "Mostly bass"));
        assert!(checklist(&pres).iter().any(|(ok, t, _)| *ok && t == "Cuts through"));
    }

    #[test]
    fn detects_clipping() {
        let x: Vec<f32> = sine(500.0, 1.0, 2.0).iter().map(|v| v.clamp(-1.0, 1.0)).collect();
        let a = analyze(&x, SR).unwrap();
        assert!(a.clip > 0.1);
        assert!(checklist(&a).iter().any(|(ok, t, _)| !ok && t == "Some distortion"));
    }

    #[test]
    fn rejects_too_short_input() {
        assert!(analyze(&[0.0; 100], SR).is_err());
    }

    #[test]
    fn highpass_cuts_rumble_keeps_voice() {
        let low = highpass(&sine(50.0, 1.0, 0.5), SR, 150.0);
        let high = highpass(&sine(1000.0, 1.0, 0.5), SR, 150.0);
        let skip = SR as usize / 10; // ignore the filter's settling time
        assert!(db(rms(&low[skip..]) / 0.3536) < -30.0, "50 Hz should drop over 30 dB");
        assert!(db(rms(&high[skip..]) / 0.3536).abs() < 0.5, "1 kHz should pass almost untouched");
    }

    #[test]
    fn alarm_loops_normalizes_and_fades() {
        let x = render_alarm(&sine(800.0, 2.0, 0.2), SR, 1.0, 10.0, true, 0.0);
        assert_eq!(x.len(), 10 * SR as usize);
        let pk = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!((pk - 0.891).abs() < 0.01, "peak {pk}");
        assert!(x[..SR as usize / 100].iter().all(|v| v.abs() < 0.02), "fade-in should start near silence");
    }

    #[test]
    fn alarm_without_loop_keeps_length() {
        let x = render_alarm(&sine(800.0, 2.0, 0.2), SR, 0.0, 0.0, false, 0.0);
        assert_eq!(x.len(), 2 * SR as usize);
        assert!(x.iter().fold(0f32, |m, v| m.max(v.abs())) <= 0.2 + 1e-6);
    }

    #[test]
    fn wav_round_trip() {
        let path = env::temp_dir().join("wake-sound-roundtrip.wav");
        let p = path.to_str().unwrap();
        let x = sine(440.0, 0.5, 0.5);
        write_wav(p, SR, &x).unwrap();
        let back = read_wav(p).unwrap();
        assert_eq!(back.sr, SR);
        assert_eq!(back.x.len(), x.len());
        assert!(x.iter().zip(&back.x).all(|(a, b)| (a - b).abs() < 1e-4));
        let _ = std::fs::remove_file(path);
    }
}
