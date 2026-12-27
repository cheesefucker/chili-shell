//! Sound through the PulseAudio protocol of PipeWire: the default outputs and inputs, their
//! volume and whether they are muted, followed by subscription.

use std::{
    sync::{
        Arc, Mutex, mpsc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use libpulse_binding::{
    callbacks::ListResult,
    context::{
        Context, FlagSet, State,
        subscribe::InterestMaskSet,
    },
    mainloop::threaded::Mainloop,
    sample::{Format, Spec},
    stream::{FlagSet as StreamFlags, PeekResult, SeekMode, State as StreamState, Stream},
    volume::{ChannelVolumes, Volume},
};

/// The name of the stream with the clicks of the keys.
const KEYS: &str = "chili keys";
const RATE: u32 = 48000;
/// The clicks keep their stream for so long after the last one.
const QUIET: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub name: String,
    pub description: String,
    /// 1 is the normal volume; it may go above.
    pub volume: f32,
    pub muted: bool,
    pub channels: ChannelVolumesShape,
}

/// How many channels a node has, to set them all at once.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChannelVolumesShape(pub u8);

/// A program that plays.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Playing {
    pub index: u32,
    pub program: String,
    pub media: String,
    pub volume: f32,
    pub muted: bool,
    pub channels: u8,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Audio {
    pub sink: Option<Node>,
    pub source: Option<Node>,
    pub sinks: Vec<Node>,
    pub sources: Vec<Node>,
    pub streams: Vec<Playing>,
}

/// How loud the default output is now, from 0 to 1, while somebody listens.
pub static PEAK: AtomicU32 = AtomicU32::new(0);

pub fn peak() -> f32 {
    f32::from_bits(PEAK.load(Ordering::Relaxed))
}

/// What the shell asks of the sound server.
#[derive(Debug, Clone)]
pub enum Ask {
    Volume { sink: bool, name: String, channels: u8, volume: f32 },
    Mute { sink: bool, name: String, muted: bool },
    Default { sink: bool, name: String },
    StreamVolume { index: u32, channels: u8, volume: f32 },
    StreamMute { index: u32, muted: bool },
    /// A key of the screen was touched.
    Click { low: bool, loud: f32 },
    /// The screen was locked, or opened.
    Latch { shut: bool, loud: f32 },
    /// A timer is over.
    Chime,
    /// Follow the peak of the default output, or stop.
    Listen(bool),
}

#[derive(Default)]
struct Building {
    default_sink: String,
    default_source: String,
    sinks: Vec<Node>,
    sources: Vec<Node>,
    streams: Vec<Playing>,
}

/// The context, used only under the lock of its main loop.
struct Shared {
    context: *mut Context,
}

unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

fn node(name: Option<&str>, description: Option<&str>, volume: &ChannelVolumes, muted: bool) -> Node {
    Node {
        name: name.unwrap_or_default().to_owned(),
        description: description.unwrap_or_default().to_owned(),
        volume: volume.avg().0 as f32 / Volume::NORMAL.0 as f32,
        muted,
        channels: ChannelVolumesShape(volume.len()),
    }
}

/// Reads everything again and gives the whole when it is read. Runs on the thread of the loop.
fn refresh(shared: Arc<Shared>, publish: Arc<dyn Fn(Audio) + Send + Sync>) {
    let building = Arc::new(Mutex::new(Building::default()));
    let context = unsafe { &*shared.context };
    let introspect = context.introspect();
    let b = building.clone();
    let shared2 = shared.clone();
    introspect.get_server_info(move |info| {
        {
            let mut b = b.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            b.default_sink = info.default_sink_name.as_deref().unwrap_or_default().to_owned();
            b.default_source = info.default_source_name.as_deref().unwrap_or_default().to_owned();
        }
        let context = unsafe { &*shared2.context };
        let introspect = context.introspect();
        let b = b.clone();
        let shared3 = shared2.clone();
        let publish = publish.clone();
        introspect.get_sink_info_list(move |item| match item {
            ListResult::Item(sink) => {
                b.lock().unwrap_or_else(std::sync::PoisonError::into_inner).sinks.push(node(
                    sink.name.as_deref(),
                    sink.description.as_deref(),
                    &sink.volume,
                    sink.mute,
                ));
            }
            ListResult::End | ListResult::Error => {
                let shared4 = shared3.clone();
                let context = unsafe { &*shared3.context };
                let b = b.clone();
                let publish = publish.clone();
                context.introspect().get_source_info_list(move |item| match item {
                    ListResult::Item(source) => {
                        // What a sink plays is not a microphone.
                        if source.monitor_of_sink.is_none() {
                            b.lock().unwrap_or_else(std::sync::PoisonError::into_inner).sources.push(node(
                                source.name.as_deref(),
                                source.description.as_deref(),
                                &source.volume,
                                source.mute,
                            ));
                        }
                    }
                    ListResult::End | ListResult::Error => {
                        let context = unsafe { &*shared4.context };
                        let b = b.clone();
                        let publish = publish.clone();
                        context.introspect().get_sink_input_info_list(move |item| match item {
                            ListResult::Item(input) => {
                                let props = &input.proplist;
                                // The keys of the screen are not a program.
                                if props.get_str("media.name").as_deref() == Some(KEYS) {
                                    return;
                                }
                                let program = props
                                    .get_str("application.name")
                                    .or_else(|| input.name.as_deref().map(str::to_owned))
                                    .unwrap_or_default();
                                b.lock().unwrap_or_else(std::sync::PoisonError::into_inner).streams.push(Playing {
                                    index: input.index,
                                    program,
                                    media: props.get_str("media.name").unwrap_or_default(),
                                    volume: input.volume.avg().0 as f32 / Volume::NORMAL.0 as f32,
                                    muted: input.mute,
                                    channels: input.volume.len(),
                                });
                            }
                            ListResult::End | ListResult::Error => {
                                let b = std::mem::take(&mut *b.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
                                let sink = b.sinks.iter().find(|n| n.name == b.default_sink).cloned();
                                let source = b.sources.iter().find(|n| n.name == b.default_source).cloned();
                                publish(Audio {
                                    sink,
                                    source,
                                    sinks: b.sinks,
                                    sources: b.sources,
                                    streams: b.streams,
                                });
                            }
                        });
                    }
                });
            }
        });
    });
}

/// Connects and follows; the returned sender takes what the shell asks.
pub fn spawn(publish: impl Fn(Audio) + Send + Sync + 'static) -> mpsc::Sender<Ask> {
    let (send, asks) = mpsc::channel::<Ask>();
    let publish: Arc<dyn Fn(Audio) + Send + Sync> = Arc::new(publish);
    chili_services::keep::thread("audio", move || {
        loop {
            if let Err(error) = run(&publish, &asks) {
                log::warn!("sound: {error}");
            }
            // The server went away; it may come back.
            std::thread::sleep(Duration::from_secs(2));
            if matches!(asks.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
                return;
            }
        }
    });
    send
}

fn run(publish: &Arc<dyn Fn(Audio) + Send + Sync>, asks: &mpsc::Receiver<Ask>) -> Result<(), String> {
    let mut mainloop = Box::new(Mainloop::new().ok_or("no main loop")?);
    let context = Box::into_raw(Box::new(
        Context::new(mainloop.as_ref(), "chili-shell").ok_or("no context")?,
    ));
    let shared = Arc::new(Shared { context });
    let loop_ptr = &mut *mainloop as *mut Mainloop as usize;
    let connected = unsafe {
        (*context).set_state_callback(Some(Box::new(move || {
            // Wakes the thread that waits for the connection.
            (*(loop_ptr as *mut Mainloop)).signal(false);
        })));
        (*context).connect(None, FlagSet::NOFLAGS, None).map_err(|e| format!("cannot connect: {e}"))
    };
    mainloop.lock();
    if let Err(error) = connected.and_then(|()| mainloop.start().map_err(|e| format!("cannot start: {e}"))) {
        mainloop.unlock();
        // It holds memory and files, and this is tried again every two seconds.
        unsafe { drop(Box::from_raw(context)) };
        return Err(error);
    }
    loop {
        match unsafe { (*context).get_state() } {
            State::Ready => break,
            State::Failed | State::Terminated => {
                mainloop.unlock();
                mainloop.stop();
                unsafe { drop(Box::from_raw(context)) };
                return Err("the connection failed".into());
            }
            _ => mainloop.wait(),
        }
    }
    unsafe {
        (*context).set_state_callback(None);
        let s = shared.clone();
        let p = publish.clone();
        (*context).set_subscribe_callback(Some(Box::new(move |_, _, _| {
            refresh(s.clone(), p.clone());
        })));
        (*context).subscribe(
            InterestMaskSet::SINK | InterestMaskSet::SOURCE | InterestMaskSet::SERVER | InterestMaskSet::SINK_INPUT,
            |_| {},
        );
    }
    refresh(shared.clone(), publish.clone());
    mainloop.unlock();
    let mut listening = false;
    let mut peak: Option<Box<Stream>> = None;
    let mut keys: Option<(Box<Stream>, Instant)> = None;
    loop {
        let ask = match asks.recv_timeout(Duration::from_secs(5)) {
            Ok(ask) => Some(ask),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        mainloop.lock();
        let state = unsafe { (*context).get_state() };
        if !matches!(state, State::Ready) {
            mainloop.unlock();
            break;
        }
        // The output may sleep when nobody types.
        if keys.as_ref().is_some_and(|(_, at)| at.elapsed() > QUIET)
            && let Some((mut stream, _)) = keys.take()
        {
            let _ = stream.disconnect();
        }
        if let Some(ask) = ask {
            let context = unsafe { &mut *context };
            let mut introspect = context.introspect();
            match ask {
                Ask::Volume { sink, name, channels, volume } => {
                    let mut volumes = ChannelVolumes::default();
                    volumes.set(channels.max(1), Volume((volume.max(0.0) * Volume::NORMAL.0 as f32) as u32));
                    if sink {
                        introspect.set_sink_volume_by_name(&name, &volumes, None);
                    } else {
                        introspect.set_source_volume_by_name(&name, &volumes, None);
                    }
                }
                Ask::Mute { sink, name, muted } => {
                    if sink {
                        introspect.set_sink_mute_by_name(&name, muted, None);
                    } else {
                        introspect.set_source_mute_by_name(&name, muted, None);
                    }
                }
                Ask::Default { sink, name } => {
                    if sink {
                        context.set_default_sink(&name, |_| {});
                    } else {
                        context.set_default_source(&name, |_| {});
                    }
                }
                Ask::StreamVolume { index, channels, volume } => {
                    let mut volumes = ChannelVolumes::default();
                    volumes.set(channels.max(1), Volume((volume.max(0.0) * Volume::NORMAL.0 as f32) as u32));
                    introspect.set_sink_input_volume(index, &volumes, None);
                }
                Ask::StreamMute { index, muted } => {
                    introspect.set_sink_input_mute(index, muted, None);
                }
                Ask::Click { .. } | Ask::Latch { .. } | Ask::Chime => {
                    let sound = match ask {
                        Ask::Latch { shut, loud } => latch(shut, loud),
                        Ask::Click { low, loud } => click(low, loud),
                        Ask::Chime => chime(),
                        _ => Vec::new(),
                    };
                    if keys.as_ref().is_some_and(|(stream, _)| stream.get_state() != StreamState::Ready) {
                        keys = None;
                    }
                    if keys.is_none() {
                        keys = clicks(context, &mut mainloop).map(|stream| (stream, Instant::now()));
                    }
                    if let Some((stream, at)) = &mut keys {
                        *at = Instant::now();
                        let bytes: Vec<u8> = sound.iter().flat_map(|v| v.to_le_bytes()).collect();
                        if let Err(error) = stream.write(&bytes, None, 0, SeekMode::Relative) {
                            log::debug!("no click: {error}");
                        }
                    }
                }
                Ask::Listen(on) => {
                    listening = on;
                    if !on && let Some(mut stream) = peak.take() {
                        let _ = stream.disconnect();
                        PEAK.store(0f32.to_bits(), Ordering::Relaxed);
                    }
                    if on && peak.is_none() {
                        peak = listen(context);
                    }
                }
            }
        }
        mainloop.unlock();
    }
    mainloop.lock();
    if let Some(mut stream) = peak.take() {
        let _ = stream.disconnect();
    }
    if let Some((mut stream, _)) = keys.take() {
        let _ = stream.disconnect();
    }
    let _ = listening;
    unsafe {
        (*context).set_subscribe_callback(None);
        (*context).disconnect();
    }
    mainloop.unlock();
    mainloop.stop();
    unsafe { drop(Box::from_raw(context)) };
    Ok(())
}

/// The click of a key: a knock that dies away at once, with a little noise at its beginning.
fn click(low: bool, loud: f32) -> Vec<f32> {
    let pitch = if low { 620.0 } else { 980.0 };
    let count = RATE as usize * 28 / 1000;
    let mut seed = 0x2545_f491_u32;
    (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let knock = (std::f32::consts::TAU * pitch * t).sin() * (-t * 190.0).exp();
            let attack = (t * 2500.0).min(1.0);
            let end = ((count - 1 - i) as f32 / 200.0).min(1.0);
            (knock * 0.7 + noise * 0.3 * (-t * 700.0).exp()) * attack * end * loud * loud
        })
        .collect()
}

/// Three times three notes of a small bell, each over the end of the one before.
fn chime() -> Vec<f32> {
    const NOTES: [f32; 3] = [880.0, 1108.7, 1318.5];
    let rate = RATE as usize;
    let mut sound = vec![0.0; rate * 4];
    for stroke in 0..9 {
        let from = stroke / 3 * rate * 11 / 10 + stroke % 3 * rate * 15 / 100;
        for (i, sample) in sound[from..].iter_mut().take(rate * 3 / 2).enumerate() {
            let t = i as f32 / RATE as f32;
            let wave = |times: f32, loud: f32, fade: f32| (std::f32::consts::TAU * NOTES[stroke % 3] * times * t).sin() * loud * (-t * fade).exp();
            *sample += (wave(1.0, 0.7, 4.0) + wave(2.76, 0.2, 9.0) + wave(5.4, 0.1, 18.0)) * (t * 800.0).min(1.0) * 0.22;
        }
    }
    // It must not end with a click.
    let count = sound.len();
    for (i, sample) in sound.iter_mut().rev().take(count / 20).enumerate() {
        *sample *= i as f32 / (count / 20) as f32;
    }
    sound
}

/// The lock of Android, see `sounds/README.md`: two short dry clicks. It has to be over within
/// `chili_services::session::LATCH`.
fn latch(shut: bool, loud: f32) -> Vec<f32> {
    let sound: &[u8] = if shut { include_bytes!("../../sounds/lock.pcm") } else { include_bytes!("../../sounds/unlock.pcm") };
    sound
        .as_chunks::<2>()
        .0
        .iter()
        .map(|sample| f32::from(i16::from_le_bytes(*sample)) / 32768.0 * loud * loud)
        .collect()
}

/// A stream for the clicks. It stays open while somebody types: a new one would come too late.
fn clicks(context: &mut Context, mainloop: &mut Mainloop) -> Option<Box<Stream>> {
    let spec = Spec { format: Format::F32le, channels: 1, rate: RATE };
    let mut stream = Box::new(Stream::new(context, KEYS, &spec, None)?);
    let loop_ptr = mainloop as *mut Mainloop as usize;
    stream.set_state_callback(Some(Box::new(move || unsafe { (*(loop_ptr as *mut Mainloop)).signal(false) })));
    // About 20 ms, and every click starts at once.
    let attr = libpulse_binding::def::BufferAttr {
        maxlength: u32::MAX,
        tlength: RATE / 50 * 4,
        prebuf: 4,
        minreq: u32::MAX,
        fragsize: u32::MAX,
    };
    let connected = stream.connect_playback(None, Some(&attr), StreamFlags::ADJUST_LATENCY, None, None);
    while connected.is_ok() {
        match stream.get_state() {
            StreamState::Ready => {
                stream.set_state_callback(None);
                return Some(stream);
            }
            StreamState::Failed | StreamState::Terminated => break,
            _ => mainloop.wait(),
        }
    }
    stream.set_state_callback(None);
    None
}

/// A stream that records nothing but the peaks of the monitor of the default output.
fn listen(context: &mut Context) -> Option<Box<Stream>> {
    let spec = Spec {
        format: Format::F32le,
        channels: 1,
        rate: 25,
    };
    let mut stream = Box::new(Stream::new(context, "chili peak", &spec, None)?);
    let ptr = &mut *stream as *mut Stream;
    stream.set_read_callback(Some(Box::new(move |_| {
        // Runs on the thread of the loop, while the stream lives.
        let stream = unsafe { &mut *ptr };
        loop {
            match stream.peek() {
                Ok(PeekResult::Data(data)) => {
                    if data.len() >= 4 {
                        let at = data.len() - 4;
                        let value = f32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
                        PEAK.store(value.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
                    }
                    let _ = stream.discard();
                }
                Ok(PeekResult::Hole(_)) => {
                    let _ = stream.discard();
                }
                _ => break,
            }
        }
    })));
    let attr = libpulse_binding::def::BufferAttr {
        maxlength: u32::MAX,
        tlength: u32::MAX,
        prebuf: u32::MAX,
        minreq: u32::MAX,
        fragsize: 4,
    };
    stream
        .connect_record(
            Some("@DEFAULT_MONITOR@"),
            Some(&attr),
            StreamFlags::PEAK_DETECT | StreamFlags::ADJUST_LATENCY,
        )
        .ok()?;
    Some(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chime_is_loud_and_not_torn() {
        let sound = chime();
        let peak = sound.iter().fold(0.0f32, |peak, sample| peak.max(sample.abs()));
        assert!((0.15..0.95).contains(&peak), "{peak}");
        assert!(sound[0].abs() < 0.01 && sound[sound.len() - 1].abs() < 0.01);
    }

    #[test]
    fn nothing_stays_open_when_there_is_no_server() {
        let held = || {
            let files = std::fs::read_dir("/proc/self/fd").unwrap().flatten();
            files.filter(|f| std::fs::read_link(f.path()).is_ok_and(|to| to.to_string_lossy().contains("pulseaudio"))).count()
        };
        // Nobody else in the tests asks for the sound.
        unsafe { std::env::set_var("PULSE_SERVER", "unix:/nonexistent/chili") };
        let publish: Arc<dyn Fn(Audio) + Send + Sync> = Arc::new(|_| {});
        let (_send, asks) = mpsc::channel();
        for _ in 0..5 {
            assert!(run(&publish, &asks).is_err());
        }
        assert_eq!(held(), 0);
    }

    #[test]
    fn a_click_begins_and_ends_in_silence() {
        for low in [false, true] {
            let click = click(low, 1.0);
            assert_eq!((click[0], *click.last().unwrap()), (0.0, 0.0));
            let peak = click.iter().fold(0.0_f32, |a, v| a.max(v.abs()));
            assert!((0.3..=1.0).contains(&peak), "{peak}");
        }
    }

    #[test]
    fn a_latch_is_over_before_the_computer_sleeps() {
        for shut in [false, true] {
            let latch = latch(shut, 1.0);
            assert_eq!((latch[0], *latch.last().unwrap()), (0.0, 0.0));
            let peak = latch.iter().fold(0.0_f32, |a, v| a.max(v.abs()));
            assert!((0.9..=0.96).contains(&peak), "{peak}");
            assert!(Duration::from_secs_f32(latch.len() as f32 / RATE as f32) < chili_services::session::LATCH);
        }
    }
}
