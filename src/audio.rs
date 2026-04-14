use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use bevy::prelude::*;
use ctru::linear::LinearAllocator;
use ctru::services::ndsp::{
    wave::Wave, AudioFormat, AudioMix, InterpolationType, Ndsp, OutputMode,
};

const MAX_CHANNELS: usize = 24;
const STREAM_BUF_SAMPLES: usize = 2048;

/// A one-shot sound to be played (fully loaded in memory).
#[derive(Component)]
pub struct AudioSource {
    pub samples: Vec<i16>,
    pub sample_rate: f32,
    pub looping: bool,
    pub stereo: bool,
}

/// A streaming audio source from a raw PCM16LE file.
#[derive(Component)]
pub struct StreamingAudio {
    pub path: String,
    pub sample_rate: f32,
    pub stereo: bool,
    pub looping: bool,
}

/// Marker: triggers playback on the next frame.
#[derive(Component)]
pub struct PlayAudio;

#[derive(Component)]
struct Playing(u8);

#[derive(Component)]
struct Streaming;

struct ActiveWave {
    channel_id: u8,
    entity: Entity,
    wave: Box<Wave<Vec<u8, LinearAllocator>>>,
}

struct StreamState {
    channel_id: u8,
    entity: Entity,
    file: File,
    stereo: bool,
    looping: bool,
    waves: [Option<Box<Wave<Vec<u8, LinearAllocator>>>>; 2],
}

impl StreamState {
    fn fill_buffer(&mut self) -> Option<Box<Wave<Vec<u8, LinearAllocator>>>> {
        let sample_size = if self.stereo { 4 } else { 2 };
        let byte_len = STREAM_BUF_SAMPLES * sample_size;
        let mut raw = vec![0u8; byte_len];
        let mut total_read = 0;

        loop {
            match self.file.read(&mut raw[total_read..]) {
                Ok(0) => {
                    if self.looping {
                        let _ = self.file.seek(SeekFrom::Start(0));
                        if total_read == 0 {
                            continue;
                        }
                        break;
                    } else {
                        break;
                    }
                }
                Ok(n) => {
                    total_read += n;
                    if total_read >= byte_len {
                        break;
                    }
                }
                Err(_) => break,
            }
        }

        if total_read == 0 {
            return None;
        }

        for b in &mut raw[total_read..] {
            *b = 0;
        }

        let mut buf: Vec<u8, LinearAllocator> =
            Vec::with_capacity_in(byte_len, LinearAllocator);
        buf.extend_from_slice(&raw[..byte_len]);

        let fmt = if self.stereo {
            AudioFormat::PCM16Stereo
        } else {
            AudioFormat::PCM16Mono
        };

        Some(Box::new(Wave::new(buf, fmt, false)))
    }
}

struct NdspHandle {
    ndsp: Ndsp,
    active: Vec<ActiveWave>,
    streams: Vec<StreamState>,
    channels_in_use: [bool; MAX_CHANNELS],
}

impl NdspHandle {
    fn alloc_channel(&mut self) -> Option<u8> {
        for (i, in_use) in self.channels_in_use.iter_mut().enumerate() {
            if !*in_use {
                *in_use = true;
                return Some(i as u8);
            }
        }
        None
    }
}

fn setup_ndsp(world: &mut World) {
    let mut ndsp = Ndsp::new().expect("failed to initialize NDSP audio");
    ndsp.set_output_mode(OutputMode::Stereo);
    world.insert_non_send_resource(NdspHandle {
        ndsp,
        active: Vec::new(),
        streams: Vec::new(),
        channels_in_use: [false; MAX_CHANNELS],
    });
}

fn play_audio_system(
    mut commands: Commands,
    mut ndsp: NonSendMut<NdspHandle>,
    query: Query<(Entity, &AudioSource), With<PlayAudio>>,
) {
    for (entity, source) in query.iter() {
        let Some(channel_id) = ndsp.alloc_channel() else {
            continue;
        };

        let byte_len = source.samples.len() * 2;
        let mut buf: Vec<u8, LinearAllocator> =
            Vec::with_capacity_in(byte_len, LinearAllocator);
        for sample in &source.samples {
            buf.extend_from_slice(&sample.to_le_bytes());
        }

        let fmt = if source.stereo {
            AudioFormat::PCM16Stereo
        } else {
            AudioFormat::PCM16Mono
        };

        let mut wave = Box::new(Wave::new(buf, fmt, source.looping));

        {
            let mut channel = ndsp.ndsp.channel(channel_id).unwrap();
            channel.set_format(fmt);
            channel.set_sample_rate(source.sample_rate);
            channel.set_interpolation(InterpolationType::Linear);
            channel.set_mix(&AudioMix::default());
            channel.queue_wave(&mut wave).unwrap();
        }

        ndsp.active.push(ActiveWave {
            channel_id,
            entity,
            wave,
        });

        commands.entity(entity).remove::<PlayAudio>().insert(Playing(channel_id));
    }
}

fn start_streaming_system(
    mut commands: Commands,
    mut ndsp: NonSendMut<NdspHandle>,
    query: Query<(Entity, &StreamingAudio), With<PlayAudio>>,
) {
    for (entity, source) in query.iter() {
        let Some(channel_id) = ndsp.alloc_channel() else {
            continue;
        };

        let file = match File::open(&source.path) {
            Ok(f) => f,
            Err(e) => {
                println!("Failed to open {}: {e}", source.path);
                ndsp.channels_in_use[channel_id as usize] = false;
                continue;
            }
        };

        let fmt = if source.stereo {
            AudioFormat::PCM16Stereo
        } else {
            AudioFormat::PCM16Mono
        };

        {
            let mut channel = ndsp.ndsp.channel(channel_id).unwrap();
            channel.set_format(fmt);
            channel.set_sample_rate(source.sample_rate);
            channel.set_interpolation(InterpolationType::Linear);
            channel.set_mix(&AudioMix::default());
        }

        let mut state = StreamState {
            channel_id,
            entity,
            file,
            stereo: source.stereo,
            looping: source.looping,
            waves: [None, None],
        };

        for i in 0..2 {
            if let Some(mut wave) = state.fill_buffer() {
                {
                    let mut channel = ndsp.ndsp.channel(channel_id).unwrap();
                    channel.queue_wave(&mut wave).unwrap();
                }
                state.waves[i] = Some(wave);
            }
        }

        ndsp.streams.push(state);
        commands.entity(entity).remove::<PlayAudio>().insert(Streaming);
    }
}

fn update_streams_system(mut ndsp: NonSendMut<NdspHandle>) {
    let mut to_queue: Vec<(usize, usize, Box<Wave<Vec<u8, LinearAllocator>>>)> = Vec::new();

    for (si, stream) in ndsp.streams.iter_mut().enumerate() {
        for i in 0..2 {
            let done = stream.waves[i]
                .as_ref()
                .map(|w| w.status() == ctru::services::ndsp::wave::Status::Done)
                .unwrap_or(true);

            if done {
                stream.waves[i] = None;
                if let Some(wave) = stream.fill_buffer() {
                    to_queue.push((si, i, wave));
                }
            }
        }
    }

    for (si, buf_idx, mut wave) in to_queue {
        let channel_id = ndsp.streams[si].channel_id;
        {
            let mut channel = ndsp.ndsp.channel(channel_id).unwrap();
            channel.queue_wave(&mut wave).unwrap();
        }
        ndsp.streams[si].waves[buf_idx] = Some(wave);
    }
}

fn cleanup_finished_system(
    mut commands: Commands,
    mut ndsp: NonSendMut<NdspHandle>,
) {
    let finished: Vec<(u8, Entity)> = ndsp
        .active
        .iter()
        .filter(|a| {
            let channel = ndsp.ndsp.channel(a.channel_id).unwrap();
            !channel.is_playing()
        })
        .map(|a| (a.channel_id, a.entity))
        .collect();

    for (channel_id, entity) in &finished {
        ndsp.channels_in_use[*channel_id as usize] = false;
        commands.entity(*entity).remove::<Playing>();
    }

    ndsp.active.retain(|a| !finished.iter().any(|(id, _)| *id == a.channel_id));
}

fn cleanup_streams_system(
    mut commands: Commands,
    mut ndsp: NonSendMut<NdspHandle>,
) {
    let finished: Vec<u8> = ndsp
        .streams
        .iter()
        .filter(|s| {
            !s.looping
                && s.waves[0].is_none()
                && s.waves[1].is_none()
                && {
                    let channel = ndsp.ndsp.channel(s.channel_id).unwrap();
                    !channel.is_playing()
                }
        })
        .map(|s| s.channel_id)
        .collect();

    for &channel_id in &finished {
        ndsp.channels_in_use[channel_id as usize] = false;
    }

    let entities: Vec<Entity> = ndsp
        .streams
        .iter()
        .filter(|s| finished.contains(&s.channel_id))
        .map(|s| s.entity)
        .collect();

    for entity in entities {
        commands.entity(entity).remove::<Streaming>();
    }

    ndsp.streams.retain(|s| !finished.contains(&s.channel_id));
}

pub struct Audio3dsPlugin;

impl Plugin for Audio3dsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_ndsp);
        app.add_systems(PostUpdate, play_audio_system);
        app.add_systems(PostUpdate, start_streaming_system.after(play_audio_system));
        app.add_systems(PostUpdate, update_streams_system.after(start_streaming_system));
        app.add_systems(PostUpdate, cleanup_finished_system.after(update_streams_system));
        app.add_systems(PostUpdate, cleanup_streams_system.after(cleanup_finished_system));
    }
}
