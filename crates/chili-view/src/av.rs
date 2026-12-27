//! What is used of ffmpeg, so that nothing else has to deal with raw pointers of it.

#[allow(non_upper_case_globals, non_camel_case_types, non_snake_case, dead_code, unnecessary_transmutes, improper_ctypes, clippy::all)]
pub mod raw {
    include!(concat!(env!("OUT_DIR"), "/av.rs"));
}

use std::{
    ffi::{CStr, CString},
    ptr::{null, null_mut},
};

use anyhow::{Context, Result, bail, ensure};
use raw::{AVBufferRef, AVCodecContext, AVFilterContext, AVFilterGraph, AVFrame, AVPacket, AVPixelFormat};

const AGAIN: i32 = -libc::EAGAIN;

pub fn check(code: i32, what: &str) -> Result<i32> {
    if code >= 0 {
        return Ok(code);
    }
    let mut text = [0; 128];
    // SAFETY: it writes no more than it is told, and ends it with a zero.
    let text = unsafe {
        raw::av_strerror(code, text.as_mut_ptr(), text.len());
        CStr::from_ptr(text.as_ptr())
    };
    bail!("{what}: {}", text.to_string_lossy())
}

/// Something of ffmpeg that counts who holds it.
pub struct Shared(*mut AVBufferRef);

impl Shared {
    fn another(&self) -> *mut AVBufferRef {
        // SAFETY: it lives as long as this one.
        unsafe { raw::av_buffer_ref(self.0) }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: it is held here, and not used after.
        unsafe { raw::av_buffer_unref(&raw mut self.0) };
    }
}

/// The part of the graphics card that films and shows.
pub fn card(node: &str) -> Result<Shared> {
    // SAFETY: it is only a number.
    unsafe { raw::av_log_set_level(raw::AV_LOG_FATAL as i32) };
    let mut card = null_mut();
    let node = CString::new(node)?;
    // SAFETY: the pointers live through the call.
    check(unsafe { raw::av_hwdevice_ctx_create(&raw mut card, raw::AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI, node.as_ptr(), null_mut(), 0) }, "the graphics card")?;
    Ok(Shared(card))
}

/// Pictures of this size in the memory of the card, as red, green and blue.
pub fn pictures(card: &Shared, [w, h]: [i32; 2]) -> Result<Shared> {
    // SAFETY: the kind of the data is told by the function that makes it.
    unsafe {
        let pool = Shared(raw::av_hwframe_ctx_alloc(card.0));
        ensure!(!pool.0.is_null(), "no memory");
        let how = (*pool.0).data.cast::<raw::AVHWFramesContext>();
        (*how).format = AVPixelFormat::AV_PIX_FMT_VAAPI;
        (*how).sw_format = AVPixelFormat::AV_PIX_FMT_BGR0;
        (*how).width = w;
        (*how).height = h;
        check(raw::av_hwframe_ctx_init(pool.0), "pictures in the memory of the card")?;
        Ok(pool)
    }
}

/// A picture of a video lets nothing through, whatever its letters say.
fn without_alpha(format: u32) -> u32 {
    match &format.to_le_bytes() {
        b"AR24" => u32::from_le_bytes(*b"XR24"),
        b"AB24" => u32::from_le_bytes(*b"XB24"),
        _ => format,
    }
}

/// A picture, wherever it is.
pub struct Frame(*mut AVFrame);

impl Drop for Frame {
    fn drop(&mut self) {
        // SAFETY: it is held here, and not used after.
        unsafe { raw::av_frame_free(&raw mut self.0) };
    }
}

/// How others find a picture that lies in the memory of the card.
pub struct Plan {
    pub fd: i32,
    pub offset: u32,
    pub stride: u32,
    pub modifier: u64,
    /// The letters of its format.
    pub format: u32,
    /// It is good for as long as this lives.
    _held: Frame,
}

impl Frame {
    pub fn new() -> Self {
        // SAFETY: nothing is asked for.
        Self(unsafe { raw::av_frame_alloc() })
    }

    pub fn of(pool: &Shared) -> Result<Self> {
        let frame = Self::new();
        // SAFETY: both are held here.
        check(unsafe { raw::av_hwframe_get_buffer(pool.0, frame.0, 0) }, "a picture in the memory of the card")?;
        Ok(frame)
    }

    pub fn size(&self) -> [i32; 2] {
        // SAFETY: it is held here.
        unsafe { [(*self.0).width, (*self.0).height] }
    }

    /// The number of its place in the memory of the card.
    pub fn number(&self) -> usize {
        // SAFETY: it is held here.
        unsafe { (*self.0).data[3] as usize }
    }

    /// Leaves out so much at every side, and tells when it was.
    pub fn trim(&mut self, rim: usize, at: i64) {
        // SAFETY: it is held here.
        unsafe {
            ((*self.0).crop_left, (*self.0).crop_right, (*self.0).crop_top, (*self.0).crop_bottom) = (rim, rim, rim, rim);
            (*self.0).pts = at;
        }
    }

    /// Waits until it is drawn, and tells where it is.
    pub fn plan(&self) -> Result<Plan> {
        let held = Self::new();
        // SAFETY: the kind of the data is what was asked for.
        unsafe {
            (*held.0).format = AVPixelFormat::AV_PIX_FMT_DRM_PRIME;
            check(raw::av_hwframe_map(held.0, self.0, (raw::AV_HWFRAME_MAP_READ | raw::AV_HWFRAME_MAP_WRITE) as i32), "the place of a picture")?;
            let plan = &*(*held.0).data[0].cast::<raw::AVDRMFrameDescriptor>();
            ensure!(plan.nb_layers == 1 && plan.layers[0].nb_planes == 1, "the picture lies in pieces");
            let part = plan.layers[0].planes[0];
            let object = plan.objects[part.object_index as usize];
            Ok(Plan { fd: object.fd, offset: part.offset as u32, stride: part.pitch as u32, modifier: object.format_modifier, format: without_alpha(plan.layers[0].format), _held: held })
        }
    }
}

/// Brings pictures to another size and other colours, on the card.
struct Turn {
    graph: *mut AVFilterGraph,
    from: *mut AVFilterContext,
    to: *mut AVFilterContext,
}

impl Turn {
    /// `like` is the first of them.
    fn new(like: &Frame, how: &str) -> Result<Self> {
        // SAFETY: everything is checked before it is used, and the graph holds all that is made for it.
        unsafe {
            let graph = raw::avfilter_graph_alloc();
            ensure!(!graph.is_null(), "no memory");
            let mut turn = Self { graph, from: null_mut(), to: null_mut() };
            let find = |name: &CStr| Some(raw::avfilter_get_by_name(name.as_ptr())).filter(|f| !f.is_null()).with_context(|| format!("ffmpeg has no {name:?}"));
            turn.from = raw::avfilter_graph_alloc_filter(graph, find(c"buffer")?, c"from".as_ptr());
            ensure!(!turn.from.is_null(), "no memory");
            let about = raw::av_buffersrc_parameters_alloc();
            ensure!(!about.is_null(), "no memory");
            let first = &*like.0;
            (*about).format = first.format;
            (*about).width = first.width;
            (*about).height = first.height;
            (*about).time_base = raw::AVRational { num: 1, den: 1_000_000 };
            (*about).hw_frames_ctx = first.hw_frames_ctx;
            (*about).color_space = first.colorspace;
            (*about).color_range = first.color_range;
            let set = raw::av_buffersrc_parameters_set(turn.from, about);
            raw::av_free(about.cast());
            check(set, "the pictures that come")?;
            check(raw::avfilter_init_str(turn.from, null()), "the pictures that come")?;
            let mut step = null_mut();
            let how = CString::new(how)?;
            check(raw::avfilter_graph_create_filter(&raw mut step, find(c"scale_vaapi")?, c"turn".as_ptr(), how.as_ptr(), null_mut(), graph), "the card does not turn pictures")?;
            check(raw::avfilter_graph_create_filter(&raw mut turn.to, find(c"buffersink")?, c"to".as_ptr(), null(), null_mut(), graph), "the pictures that go")?;
            check(raw::avfilter_link(turn.from, 0, step, 0), "the pictures that come")?;
            check(raw::avfilter_link(step, 0, turn.to, 0), "the pictures that go")?;
            check(raw::avfilter_graph_config(graph, null_mut()), "the card does not turn these pictures")?;
            Ok(turn)
        }
    }

    fn turn(&mut self, frame: &Frame) -> Result<Frame> {
        let out = Frame::new();
        // SAFETY: the graph is ready, and the frame stays with who has it.
        unsafe {
            check(raw::av_buffersrc_add_frame_flags(self.from, frame.0, raw::AV_BUFFERSRC_FLAG_KEEP_REF as i32), "a picture")?;
            check(raw::av_buffersink_get_frame(self.to, out.0), "a turned picture")?;
        }
        Ok(out)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        // SAFETY: it is held here, and not used after.
        unsafe { raw::avfilter_graph_free(&raw mut self.graph) };
    }
}

struct Coder(*mut AVCodecContext);

impl Drop for Coder {
    fn drop(&mut self) {
        // SAFETY: it is held here, and not used after.
        unsafe { raw::avcodec_free_context(&raw mut self.0) };
    }
}

struct Packet(*mut AVPacket);

impl Packet {
    fn new() -> Self {
        // SAFETY: nothing is asked for.
        Self(unsafe { raw::av_packet_alloc() })
    }

    /// Holds a copy of these bytes.
    fn fill(&mut self, bytes: &[u8]) -> Result<()> {
        // SAFETY: there is room for so many bytes once it is made.
        unsafe {
            raw::av_packet_unref(self.0);
            check(raw::av_new_packet(self.0, bytes.len() as i32), "no memory")?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), (*self.0).data, bytes.len());
        }
        Ok(())
    }
}

impl Drop for Packet {
    fn drop(&mut self) {
        // SAFETY: it is held here, and not used after.
        unsafe { raw::av_packet_free(&raw mut self.0) };
    }
}

/// Makes a video of pictures. What goes in comes out at once.
pub struct Films {
    coder: Coder,
    turn: Turn,
    packet: Packet,
}

impl Films {
    /// The first picture tells how all of them are. `rate` is in thousands of bits in a second.
    pub fn new(card: &Shared, like: &Frame, [w, h]: [i32; 2], frames: u32, rate: u32) -> Result<Self> {
        let turn = Turn::new(like, &format!("w={w}:h={h}:format=nv12:out_color_matrix=bt709:out_range=tv:mode=fast"))?;
        // SAFETY: everything is checked before it is used.
        unsafe {
            let how = raw::avcodec_find_encoder_by_name(c"h264_vaapi".as_ptr());
            ensure!(!how.is_null(), "ffmpeg makes no videos on the card");
            let coder = Coder(raw::avcodec_alloc_context3(how));
            let c = &mut *coder.0;
            (c.width, c.height) = (w, h);
            c.time_base = raw::AVRational { num: 1, den: 1_000_000 };
            c.framerate = raw::AVRational { num: frames as i32, den: 1 };
            c.pix_fmt = AVPixelFormat::AV_PIX_FMT_VAAPI;
            c.max_b_frames = 0;
            // Nothing is lost on the way, so a whole picture is needed only at the beginning.
            c.gop_size = 100_000;
            c.bit_rate = i64::from(rate) * 1000;
            c.rc_max_rate = c.bit_rate;
            // No picture may be much larger than the others, or it is late.
            c.rc_buffer_size = (c.bit_rate * 3 / i64::from(frames)).min(i64::from(i32::MAX)) as i32;
            c.color_range = raw::AVColorRange::AVCOL_RANGE_MPEG;
            c.colorspace = raw::AVColorSpace::AVCOL_SPC_BT709;
            c.color_primaries = raw::AVColorPrimaries::AVCOL_PRI_BT709;
            c.color_trc = raw::AVColorTransferCharacteristic::AVCOL_TRC_BT709;
            c.flags |= raw::AV_CODEC_FLAG_LOW_DELAY as i32;
            c.hw_device_ctx = card.another();
            c.hw_frames_ctx = raw::av_buffer_ref(raw::av_buffersink_get_hw_frames_ctx(turn.to));
            for (name, choice) in [(c"async_depth", c"1"), (c"rc_mode", c"CBR"), (c"aud", c"0")] {
                check(raw::av_opt_set(c.priv_data, name.as_ptr(), choice.as_ptr(), 0), "an option of the video")?;
            }
            check(raw::avcodec_open2(coder.0, how, null_mut()), "the card makes no such video")?;
            Ok(Self { coder, turn, packet: Packet::new() })
        }
    }

    pub fn film(&mut self, frame: &Frame, mut give: impl FnMut(&[u8]) -> Result<()>) -> Result<()> {
        let turned = self.turn.turn(frame)?;
        // SAFETY: the bytes live until the packet is used again.
        unsafe {
            check(raw::avcodec_send_frame(self.coder.0, turned.0), "a picture for the video")?;
            loop {
                match raw::avcodec_receive_packet(self.coder.0, self.packet.0) {
                    AGAIN => return Ok(()),
                    code => check(code, "a picture of the video")?,
                };
                give(std::slice::from_raw_parts((*self.packet.0).data, (*self.packet.0).size as usize))?;
                raw::av_packet_unref(self.packet.0);
            }
        }
    }
}

/// Makes pictures of a video. What goes in comes out at once.
pub struct Shows {
    coder: Coder,
    turn: Option<Turn>,
    packet: Packet,
}

unsafe extern "C" fn on_the_card(_: *mut AVCodecContext, mut formats: *const AVPixelFormat::Type) -> AVPixelFormat::Type {
    // SAFETY: the list ends with none.
    unsafe {
        while *formats != AVPixelFormat::AV_PIX_FMT_NONE {
            if *formats == AVPixelFormat::AV_PIX_FMT_VAAPI {
                return *formats;
            }
            formats = formats.add(1);
        }
    }
    AVPixelFormat::AV_PIX_FMT_NONE
}

impl Shows {
    pub fn new(card: &Shared) -> Result<Self> {
        // SAFETY: everything is checked before it is used.
        unsafe {
            let how = raw::avcodec_find_decoder(raw::AVCodecID::AV_CODEC_ID_H264);
            ensure!(!how.is_null(), "ffmpeg does not know this video");
            let coder = Coder(raw::avcodec_alloc_context3(how));
            let c = &mut *coder.0;
            c.hw_device_ctx = card.another();
            c.get_format = Some(on_the_card);
            c.flags |= raw::AV_CODEC_FLAG_LOW_DELAY as i32;
            c.thread_count = 1;
            c.extra_hw_frames = 6;
            check(raw::avcodec_open2(coder.0, how, null_mut()), "the video can not be read")?;
            Ok(Self { coder, turn: None, packet: Packet::new() })
        }
    }

    /// The last picture there is after these bytes.
    pub fn show(&mut self, bytes: &[u8]) -> Result<Option<Frame>> {
        self.packet.fill(bytes)?;
        let mut last = None;
        // SAFETY: all of it is held here.
        unsafe {
            check(raw::avcodec_send_packet(self.coder.0, self.packet.0), "a picture of the video")?;
            loop {
                let frame = Frame::new();
                match raw::avcodec_receive_frame(self.coder.0, frame.0) {
                    AGAIN => break,
                    code => check(code, "a picture of the video")?,
                };
                last = Some(frame);
            }
        }
        let Some(frame) = last else { return Ok(None) };
        if self.turn.is_none() {
            // Each card has its own order of the colours.
            let mut all = ["bgr0", "bgra", "rgb0", "rgba"].iter().map(|colours| Turn::new(&frame, &format!("format={colours}:out_range=pc:mode=fast")));
            self.turn = all.find_map(Result::ok);
            ensure!(self.turn.is_some(), "the card does not turn the video into a picture");
        }
        self.turn.as_mut().map(|t| t.turn(&frame)).transpose()
    }
}
