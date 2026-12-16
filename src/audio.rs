//! Звуки синтезируются при запуске (никаких файлов): квадратная волна, шум, глиссандо.
use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

#[derive(Message, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Beep,
    Go,
    Jump,
    Hit,
    Cap,
    Fail,
    Win,
    Splash,
    Whoosh,
    Bark,
    Honk,
    Click,
    Slip,
    Thud,
    Splat,
    Coin,
}

const ALL: [Sfx; 16] = [
    Sfx::Beep, Sfx::Go, Sfx::Jump, Sfx::Hit, Sfx::Cap, Sfx::Fail, Sfx::Win, Sfx::Splash,
    Sfx::Whoosh, Sfx::Bark, Sfx::Honk, Sfx::Click, Sfx::Slip, Sfx::Thud, Sfx::Splat, Sfx::Coin,
];

#[derive(Resource)]
struct SfxBank(Vec<(Sfx, Handle<AudioSource>)>);

#[derive(Resource)]
pub struct AudioSettings {
    pub enabled: bool,
    pub volume: f32,
}

const RATE: u32 = 22050;

fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&RATE.to_le_bytes());
    v.extend_from_slice(&(RATE * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let x = (s.clamp(-1.0, 1.0) * 32000.0) as i16;
        v.extend_from_slice(&x.to_le_bytes());
    }
    v
}

/// Тон от f0 к f1 за dur секунд, квадрат (duty) или треугольник.
fn tone(f0: f32, f1: f32, dur: f32, square: bool, vol: f32) -> Vec<f32> {
    let n = (dur * RATE as f32) as usize;
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let f = f0 + (f1 - f0) * t;
            phase = (phase + f / RATE as f32).fract();
            let w = if square { if phase < 0.5 { 1.0 } else { -1.0 } } else { 1.0 - 4.0 * (phase - 0.5).abs() };
            let env = (1.0 - t).powf(1.5) * (t * 200.0).min(1.0);
            w * env * vol
        })
        .collect()
}

fn noise(dur: f32, vol: f32, lowpass: f32) -> Vec<f32> {
    let n = (dur * RATE as f32) as usize;
    let mut seed = 12345u32;
    let mut last = 0.0f32;
    (0..n)
        .map(|i| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let r = (seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
            last += (r - last) * lowpass;
            let t = i as f32 / n as f32;
            last * (1.0 - t).powf(2.0) * vol
        })
        .collect()
}

fn cat(parts: Vec<Vec<f32>>) -> Vec<f32> {
    parts.into_iter().flatten().collect()
}

fn synth(s: Sfx) -> Vec<f32> {
    match s {
        Sfx::Beep => tone(660.0, 660.0, 0.12, true, 0.25),
        Sfx::Go => tone(990.0, 990.0, 0.3, true, 0.25),
        Sfx::Jump => tone(300.0, 700.0, 0.15, true, 0.2),
        Sfx::Hit => cat(vec![noise(0.08, 0.6, 0.5), tone(200.0, 90.0, 0.1, true, 0.3)]),
        Sfx::Cap => cat(vec![tone(1200.0, 1200.0, 0.05, true, 0.2), tone(1800.0, 1800.0, 0.1, true, 0.2)]),
        Sfx::Coin => cat(vec![tone(988.0, 988.0, 0.06, true, 0.2), tone(1318.0, 1318.0, 0.15, true, 0.2)]),
        Sfx::Fail => cat(vec![tone(400.0, 380.0, 0.18, true, 0.25), tone(340.0, 320.0, 0.18, true, 0.25), tone(280.0, 180.0, 0.4, true, 0.25)]),
        Sfx::Win => cat(vec![tone(523.0, 523.0, 0.1, true, 0.2), tone(659.0, 659.0, 0.1, true, 0.2), tone(784.0, 784.0, 0.1, true, 0.2), tone(1046.0, 1046.0, 0.3, true, 0.2)]),
        Sfx::Splash => noise(0.4, 0.6, 0.25),
        Sfx::Whoosh => noise(0.25, 0.4, 0.08),
        Sfx::Bark => cat(vec![tone(500.0, 250.0, 0.09, true, 0.3), noise(0.05, 0.3, 0.4), tone(480.0, 240.0, 0.1, true, 0.3)]),
        Sfx::Honk => cat(vec![tone(220.0, 220.0, 0.25, true, 0.25), tone(1.0, 1.0, 0.05, true, 0.0), tone(220.0, 220.0, 0.25, true, 0.25)]),
        Sfx::Click => tone(1500.0, 1500.0, 0.03, true, 0.15),
        Sfx::Slip => tone(900.0, 200.0, 0.3, false, 0.4),
        Sfx::Thud => cat(vec![tone(120.0, 50.0, 0.15, false, 0.6), noise(0.08, 0.3, 0.1)]),
        Sfx::Splat => noise(0.15, 0.5, 0.6),
    }
}

fn setup(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let bank = ALL
        .iter()
        .map(|&s| (s, sources.add(AudioSource { bytes: wav(&synth(s)).into() })))
        .collect();
    commands.insert_resource(SfxBank(bank));
}

fn play(
    mut commands: Commands,
    mut reader: MessageReader<Sfx>,
    bank: Option<Res<SfxBank>>,
    settings: Res<AudioSettings>,
    mut last: Local<Vec<(Sfx, f64)>>,
    time: Res<Time<Real>>,
) {
    let Some(bank) = bank else { return };
    let now = time.elapsed_secs_f64();
    for s in reader.read() {
        if !settings.enabled {
            continue;
        }
        // не играть один и тот же звук чаще 20 раз в секунду
        if let Some(l) = last.iter_mut().find(|(k, _)| k == s) {
            if now - l.1 < 0.05 {
                continue;
            }
            l.1 = now;
        } else {
            last.push((*s, now));
        }
        if let Some((_, h)) = bank.0.iter().find(|(k, _)| k == s) {
            commands.spawn((AudioPlayer(h.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.volume))));
        }
    }
}

pub struct SfxPlugin {
    pub enabled: bool,
}

impl Plugin for SfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Sfx>()
            .insert_resource(AudioSettings { enabled: self.enabled, volume: 0.6 })
            .add_systems(Startup, setup)
            .add_systems(PostUpdate, play);
    }
}
