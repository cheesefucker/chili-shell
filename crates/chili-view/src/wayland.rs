//! What both ends need of the compositor.

use std::os::fd::{AsRawFd, BorrowedFd};

use anyhow::{Context, Result};
use wayland_client::{Dispatch, EventQueue, QueueHandle, backend::WaylandError, protocol::wl_buffer::WlBuffer};
use wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_buffer_params_v1::{Flags, ZwpLinuxBufferParamsV1},
    zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
};

use crate::av::Frame;

/// The node with which this part of the card computes.
pub fn node(device: u64) -> Result<String> {
    let folder = format!("/sys/dev/char/{}:{}/device/drm", libc::major(device), libc::minor(device));
    let all = std::fs::read_dir(&folder).with_context(|| folder.clone())?;
    let name = all.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).find(|n| n.starts_with("renderD"));
    Ok(format!("/dev/dri/{}", name.context("the graphics card can not compute")?))
}

/// The number of a device as the compositor tells it.
pub fn device(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_ne_bytes(bytes.try_into().ok()?))
}

/// Gives the compositor a picture that lies in the memory of the card. Nothing is copied.
pub fn buffer<T>(maker: &ZwpLinuxDmabufV1, handle: &QueueHandle<T>, frame: &Frame) -> Result<WlBuffer>
where
    T: Dispatch<ZwpLinuxBufferParamsV1, ()> + Dispatch<WlBuffer, usize> + 'static,
{
    let plan = frame.plan()?;
    let [w, h] = frame.size();
    let params = maker.create_params(handle, ());
    // SAFETY: the plan holds it open, and the compositor gets one of its own.
    let fd = unsafe { BorrowedFd::borrow_raw(plan.fd) };
    params.add(fd, 0, plan.offset, plan.stride, (plan.modifier >> 32) as u32, plan.modifier as u32);
    let buffer = params.create_immed(w, h, plan.format, Flags::empty(), handle, frame.number());
    params.destroy();
    Ok(buffer)
}

/// Waits until the compositor says something, or the other one, or for so many milliseconds.
pub fn wait<T>(queue: &mut EventQueue<T>, state: &mut T, other: Option<i32>, long: i32) -> Result<()> {
    let some = queue.dispatch_pending(state)? > 0;
    queue.flush()?;
    if some {
        return Ok(());
    }
    if let Some(guard) = queue.prepare_read() {
        let mut all = [guard.connection_fd().as_raw_fd(), other.unwrap_or(-1)].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: the list lives through the call.
        unsafe { libc::poll(all.as_mut_ptr(), 2, long) };
        if all[0].revents != 0 {
            match guard.read() {
                Err(WaylandError::Io(error)) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                end => drop(end?),
            }
        }
    }
    queue.dispatch_pending(state)?;
    Ok(())
}
