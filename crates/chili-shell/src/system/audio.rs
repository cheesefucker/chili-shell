//! Sound through the PulseAudio protocol of PipeWire: the default outputs and inputs, their
//! volume and whether they are muted, followed by subscription.

use std::{
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use libpulse_binding::{
    callbacks::ListResult,
    context::{
        Context, FlagSet, State,
        subscribe::InterestMaskSet,
    },
    mainloop::threaded::Mainloop,
    volume::{ChannelVolumes, Volume},
};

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

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Audio {
    pub sink: Option<Node>,
    pub source: Option<Node>,
    pub sinks: Vec<Node>,
    pub sources: Vec<Node>,
}

/// What the shell asks of the sound server.
#[derive(Debug, Clone)]
pub enum Ask {
    Volume { sink: bool, name: String, channels: u8, volume: f32 },
    Mute { sink: bool, name: String, muted: bool },
    Default { sink: bool, name: String },
}

#[derive(Default)]
struct Building {
    default_sink: String,
    default_source: String,
    sinks: Vec<Node>,
    sources: Vec<Node>,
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
            let mut b = b.lock().expect("not poisoned");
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
                b.lock().expect("not poisoned").sinks.push(node(
                    sink.name.as_deref(),
                    sink.description.as_deref(),
                    &sink.volume,
                    sink.mute,
                ));
            }
            ListResult::End | ListResult::Error => {
                let context = unsafe { &*shared3.context };
                let b = b.clone();
                let publish = publish.clone();
                context.introspect().get_source_info_list(move |item| match item {
                    ListResult::Item(source) => {
                        // What a sink plays is not a microphone.
                        if source.monitor_of_sink.is_none() {
                            b.lock().expect("not poisoned").sources.push(node(
                                source.name.as_deref(),
                                source.description.as_deref(),
                                &source.volume,
                                source.mute,
                            ));
                        }
                    }
                    ListResult::End | ListResult::Error => {
                        let b = std::mem::take(&mut *b.lock().expect("not poisoned"));
                        let sink = b.sinks.iter().find(|n| n.name == b.default_sink).cloned();
                        let source = b.sources.iter().find(|n| n.name == b.default_source).cloned();
                        publish(Audio {
                            sink,
                            source,
                            sinks: b.sinks,
                            sources: b.sources,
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
    std::thread::Builder::new()
        .name("chili-audio".into())
        .spawn(move || {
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
        })
        .expect("a thread for sound");
    send
}

fn run(publish: &Arc<dyn Fn(Audio) + Send + Sync>, asks: &mpsc::Receiver<Ask>) -> Result<(), String> {
    let mut mainloop = Box::new(Mainloop::new().ok_or("no main loop")?);
    let context = Box::into_raw(Box::new(
        Context::new(mainloop.as_ref(), "chili-shell").ok_or("no context")?,
    ));
    let shared = Arc::new(Shared { context });
    let loop_ptr = &mut *mainloop as *mut Mainloop as usize;
    unsafe {
        (*context).set_state_callback(Some(Box::new(move || {
            // Wakes the thread that waits for the connection.
            (*(loop_ptr as *mut Mainloop)).signal(false);
        })));
        (*context)
            .connect(None, FlagSet::NOFLAGS, None)
            .map_err(|e| format!("cannot connect: {e}"))?;
    }
    mainloop.lock();
    mainloop.start().map_err(|e| format!("cannot start: {e}"))?;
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
            InterestMaskSet::SINK | InterestMaskSet::SOURCE | InterestMaskSet::SERVER,
            |_| {},
        );
    }
    refresh(shared.clone(), publish.clone());
    mainloop.unlock();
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
            }
        }
        mainloop.unlock();
    }
    mainloop.lock();
    unsafe {
        (*context).set_subscribe_callback(None);
        (*context).disconnect();
    }
    mainloop.unlock();
    mainloop.stop();
    unsafe { drop(Box::from_raw(context)) };
    Ok(())
}
