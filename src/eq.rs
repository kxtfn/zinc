use super::*;
use std::f64::consts::TAU;
use windows::Win32::{Media::Audio::*, UI::Controls::Dialogs::*};
pub const FREQ: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
pub fn bank() -> [(&'static str, [i8; 10]); 6] {
    [
        (tr!("Flat", "Ровно"), [0; 10]),
        (tr!("Bass", "Бас"), [4, 5, 3, 1, 0, 0, 0, 0, 0, 0]),
        (tr!("Voice", "Речь"), [-5, -4, -3, -2, 0, 2, 3, 2, 0, -2]),
        (tr!("Games", "Игры"), [-3, -2, -1, -1, 0, 1, 3, 2, 1, 0]),
        (tr!("Night", "Ночь"), [-6, -5, -3, -1, 0, 1, 2, 0, -2, -4]),
        (tr!("Music", "Музыка"), [2, 3, 1, 0, -1, -1, 0, 1, 2, 1]),
    ]
}
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
pub struct Profile {
    pub bands: [f32; 10],
    pub bypass: bool,
}
impl Profile {
    pub fn named(i: usize) -> Self {
        Self {
            bands: bank()[i].1.map(f32::from),
            bypass: false,
        }
    }
    pub fn name(&self) -> &'static str {
        bank()
            .iter()
            .find(|x| x.1.map(f32::from) == self.bands)
            .map_or(tr!("Custom", "Свой"), |x| x.0)
    }
    pub fn pre(&self) -> f32 {
        if self.bypass {
            0.
        } else {
            0.0 - self.bands.iter().map(|b| b.clamp(0., 12.)).sum::<f32>()
        }
    }
    pub fn filters(&self) -> String {
        let mut txt = format!("# Zinc EQ\r\nPreamp: {:.1} dB\r\n", self.pre());
        for (i, hz) in FREQ.iter().enumerate() {
            txt.push_str(&format!(
                "Filter {}: {} PK Fc {hz} Hz Gain {:.1} dB Q 1.41\r\n",
                i + 1,
                if self.bypass { "OFF" } else { "ON" },
                self.bands[i].clamp(-12., 12.)
            ))
        }
        txt
    }
    pub fn export(&self) -> std::io::Result<PathBuf> {
        let root = dir();
        std::fs::create_dir_all(&root)?;
        let path = root.join("Zinc-EQ.txt");
        let txt = self.filters();
        let tmp = root.join("Zinc-EQ.tmp");
        std::fs::write(&tmp, txt)?;
        std::fs::rename(tmp, &path)?;
        Ok(path)
    }
}
#[derive(Clone, Copy, Default)]
struct Filter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}
impl Filter {
    fn peak(rate: u32, f: u32, g: f32) -> Self {
        let w = TAU * f as f64 / rate as f64;
        let a = 10f64.powf(g.clamp(-12., 12.) as f64 / 40.);
        let alpha = w.sin() / (2. * 1.41);
        let norm = 1. + alpha / a;
        let b1 = -2. * w.cos() / norm;
        Self {
            b0: (1. + alpha * a) / norm,
            b1,
            b2: (1. - alpha * a) / norm,
            a1: b1,
            a2: (1. - alpha / a) / norm,
            ..Default::default()
        }
    }
    fn apply(&mut self, x: f64) -> f64 {
        let y = x * self.b0 + self.z1;
        self.z1 = x * self.b1 - y * self.a1 + self.z2;
        self.z2 = x * self.b2 - y * self.a2;
        y
    }
}
pub fn pick(owner: isize) -> Option<PathBuf> {
    unsafe {
        let mut name = [0u16; 32768];
        let mut dialog = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: HWND(owner as _),
            lpstrFilter: w!("PCM WAV\0*.wav\0\0"),
            lpstrFile: PWSTR(name.as_mut_ptr()),
            nMaxFile: name.len() as _,
            Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };
        if GetOpenFileNameW(&mut dialog).as_bool() {
            Some(PathBuf::from(String::from_utf16_lossy(
                &name[..name.iter().position(|v| *v == 0)?],
            )))
        } else {
            None
        }
    }
}
pub struct Clip {
    rate: u32,
    channels: u16,
    samples: Vec<i16>,
    pub name: String,
}
impl Clip {
    pub fn load(path: PathBuf) -> std::result::Result<Self, &'static str> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .map_err(|_| tr!("Could not open the file", "Не удалось открыть файл"))?
            .take(16 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .map_err(|_| tr!("Read error", "Ошибка чтения"))?;
        let bad = tr!(
            "Choose a mono or stereo 16-bit PCM WAV file",
            "Нужен WAV PCM 16 бит, моно или стерео"
        );
        if bytes.len() < 44 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err(bad);
        }
        let u32at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let u16at = |i: usize| u16::from_le_bytes(bytes[i..i + 2].try_into().unwrap());
        let (mut pos, mut rate, mut channels) = (12, 0, 0);
        while pos + 8 <= bytes.len() {
            let size = u32at(pos + 4) as usize;
            let start = pos + 8;
            match &bytes[pos..pos + 4] {
                b"fmt " if size >= 16 && start + 16 <= bytes.len() => {
                    if u16at(start) != 1 || u16at(start + 14) != 16 {
                        return Err(bad);
                    }
                    channels = u16at(start + 2);
                    rate = u32at(start + 4);
                }
                b"data" if (1..=2).contains(&channels) && (8000..=192000).contains(&rate) => {
                    let end = (start + size)
                        .min(bytes.len())
                        .min(start + rate as usize * channels as usize * 2 * 15);
                    let samples: Vec<_> = bytes[start..end]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|p| i16::from_le_bytes([p[0], p[1]]))
                        .collect();
                    if samples.len() < channels as usize {
                        return Err(bad);
                    }
                    return Ok(Self {
                        samples,
                        channels,
                        rate,
                        name: path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into(),
                    });
                }
                _ => (),
            }
            pos = start + size + (size & 1)
        }
        Err(bad)
    }
    pub fn demo() -> Self {
        let rate = 44100;
        let samples = (0..rate * 6)
            .map(|i| {
                let t = i as f64 / rate as f64;
                let f =
                    [110., 164.81, 220., 329.63, 440., 659.25][i as usize * 2 / rate as usize % 6];
                let env = (t * 2.).fract();
                let x = (1..=12)
                    .map(|n| (TAU * f * n as f64 * t).sin() / (n as f64))
                    .sum::<f64>();
                (x * 3700. * (1. - env) * (env * 30.).min(1.)) as i16
            })
            .collect();
        Self {
            rate,
            channels: 1,
            samples,
            name: String::new(),
        }
    }
    fn render(&self, p: &Profile) -> Vec<u8> {
        let mut banks = vec![
            FREQ.iter()
                .enumerate()
                .filter(|(_, f)| !p.bypass && **f * 100 < self.rate * 49)
                .map(|(i, f)| Filter::peak(self.rate, *f, p.bands[i]))
                .collect::<Vec<_>>();
            self.channels as usize
        ];
        let gain = 0.45 * 10f64.powf(p.pre() as f64 / 20.);
        let size = (self.samples.len() * 2) as u32;
        let mut wav = Vec::with_capacity(size as usize + 44);
        wav.extend(b"RIFF");
        wav.extend((size + 36).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(self.channels.to_le_bytes());
        wav.extend(self.rate.to_le_bytes());
        wav.extend((self.rate * 2 * self.channels as u32).to_le_bytes());
        wav.extend((self.channels * 2).to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(size.to_le_bytes());
        for (i, &sample) in self.samples.iter().enumerate() {
            let mut x = sample as f64 * gain;
            for b in &mut banks[i % self.channels as usize] {
                x = b.apply(x)
            }
            wav.extend((x.round() as i16).to_le_bytes());
        }
        wav
    }
}
#[derive(Default)]
pub struct Player {
    buf: Vec<u8>,
}
impl Player {
    pub fn stop(&mut self) {
        if !self.buf.is_empty() {
            unsafe {
                let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
            }
            self.buf.clear();
        }
    }
    pub fn play(&mut self, c: &Clip, p: &Profile) -> bool {
        self.stop();
        self.buf = c.render(p);
        unsafe {
            PlaySoundW(
                PCWSTR(self.buf.as_ptr().cast()),
                None,
                SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
            )
            .as_bool()
        }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.stop()
    }
}
#[test]
fn audio_filters() {
    let c = Clip::demo();
    let mut p = Profile::named(1);
    let x = c.render(&p);
    assert_ne!(x, c.render(&Profile::default()));
    p.bypass = true;
    assert_eq!(c.render(&p), c.render(&Profile::default()));
    assert_eq!(x.len(), 44 + 44100 * 6 * 2)
}
#[test]
fn presets() {
    for (i, (name, _)) in bank().iter().enumerate() {
        let p = Profile::named(i);
        assert_eq!(*name, p.name());
        assert!(p.pre() <= 0.)
    }
}
