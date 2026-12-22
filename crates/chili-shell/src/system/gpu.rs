//! Which GPU the compositor draws with: linux-dmabuf feedback tells its main device, so that on
//! a machine with two cards the shell draws on the same one and nothing is copied between them.

use wayland_client::{Connection, Dispatch, QueueHandle, globals::GlobalList};
use wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1,
    zwp_linux_dmabuf_feedback_v1::{self, ZwpLinuxDmabufFeedbackV1},
    zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
};

#[derive(Default)]
struct Feedback {
    main: Option<u64>,
    done: bool,
}

impl Dispatch<ZwpLinuxDmabufV1, ()> for Feedback {
    fn event(_: &mut Self, _: &ZwpLinuxDmabufV1, _: <ZwpLinuxDmabufV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwpLinuxBufferParamsV1, ()> for Feedback {
    fn event(_: &mut Self, _: &ZwpLinuxBufferParamsV1, _: <ZwpLinuxBufferParamsV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwpLinuxDmabufFeedbackV1, ()> for Feedback {
    fn event(
        state: &mut Self,
        _: &ZwpLinuxDmabufFeedbackV1,
        event: zwp_linux_dmabuf_feedback_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_linux_dmabuf_feedback_v1::Event::MainDevice { device } => {
                if let Ok(bytes) = <[u8; 8]>::try_from(device.as_slice()) {
                    state.main = Some(u64::from_ne_bytes(bytes));
                }
            }
            zwp_linux_dmabuf_feedback_v1::Event::Done => state.done = true,
            // The table of formats comes as a file that is not needed: it is closed when dropped.
            _ => {}
        }
    }
}

/// The dev_t of the compositor's main device, if it tells it.
pub fn main_device(conn: &Connection, globals: &GlobalList) -> Option<u64> {
    let mut queue = conn.new_event_queue::<Feedback>();
    let qh = queue.handle();
    let dmabuf: ZwpLinuxDmabufV1 = globals.bind(&qh, 4..=5, ()).ok()?;
    let feedback = dmabuf.get_default_feedback(&qh, ());
    let mut state = Feedback::default();
    for _ in 0..4 {
        if state.done || queue.roundtrip(&mut state).is_err() {
            break;
        }
    }
    feedback.destroy();
    dmabuf.destroy();
    state.main
}
