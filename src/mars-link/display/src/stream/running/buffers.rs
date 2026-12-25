use std::os::fd::AsFd;
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::sync::Arc;

use wayland_client::QueueHandle;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_buffer_params_v1::Flags;
use wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1;

use super::super::StreamError;
use super::super::encoder::Encoder;
use super::super::encoder::EncoderError;
use super::super::encoder::Picture;
use super::super::encoder::importable_modifiers;
use super::super::pictures::ABGR8888;
use super::super::pictures::ARGB8888;
use super::super::pictures::DmaPicture;
use super::super::pictures::GbmAllocator;
use super::super::pictures::Pixels;
use super::super::pictures::Slot;
use super::super::pictures::XBGR8888;
use super::super::pictures::XRGB8888;
use super::super::pictures::allocate_shared;
use super::super::pictures::encoder_fourcc;
use super::super::pictures::memory_format;
use super::super::video_encoder::VideoEncoder;
use super::super::wayland::Capturing;
use super::super::wayland::Constraints;
use super::super::wayland::shm_format;
use super::link::Globals;
use super::link::Link;

const SLOTS: usize = 4;
const SHM_FORMATS: [u32; 4] = [XRGB8888, ARGB8888, XBGR8888, ABGR8888];
const DRI: &str = "/dev/dri";
const RENDER_NODE_PREFIX: &str = "renderD";

pub(super) struct CaptureSlot {
    pub(super) slot: Slot,
    pub(super) buffer: WlBuffer,
}

pub(super) struct EncoderSetup<'a> {
    pub(super) video_encoder: &'a VideoEncoder,
    pub(super) waker: &'a Arc<OwnedFd>,
}

impl EncoderSetup<'_> {
    fn encoder(
        &self,
        picture: &Picture,
        (width, height): (u32, u32),
    ) -> Result<Encoder, EncoderError> {
        let waker = Arc::clone(self.waker);
        let woken = move || super::super::wake(&waker);
        Encoder::new(self.video_encoder, picture, width, height, woken)
    }
}

pub(super) fn buffers(
    link: &mut Link,
    globals: &Globals,
    constraints: &Constraints,
    size: (u32, u32),
    setup: &EncoderSetup<'_>,
) -> Result<(Vec<CaptureSlot>, Encoder), StreamError> {
    if let VideoEncoder::Va {
        postproc: Some(postproc),
        ..
    } = setup.video_encoder
    {
        let on_the_gpu = gpu_slots(link, globals, constraints, size, postproc)
            .and_then(|(slots, picture)| Ok((slots, setup.encoder(&picture, size)?)));
        match on_the_gpu {
            Ok(ready) => {
                log::info!("capturing into GPU buffers");
                return Ok(ready);
            }
            Err(error) => log::info!("capturing into shared memory: {error}"),
        }
    }
    let (slots, picture) = shared_slots(link, globals, constraints, size)?;
    Ok((slots, setup.encoder(&picture, size)?))
}

pub(super) fn gpu_format(
    constraints: &Constraints,
    postproc: &str,
) -> Result<(u32, Vec<u64>), StreamError> {
    constraints
        .dmabuf_formats
        .iter()
        .find_map(|(format, offered)| {
            let importable = importable_modifiers(postproc, encoder_fourcc(*format)?);
            let common: Vec<u64> = offered
                .iter()
                .copied()
                .filter(|modifier| importable.contains(modifier))
                .collect();
            (!common.is_empty()).then_some((*format, common))
        })
        .ok_or(StreamError::NoFormat)
}

pub(super) fn gpu_buffer(
    dmabuf: &ZwpLinuxDmabufV1,
    picture: &DmaPicture,
    qh: &QueueHandle<Capturing>,
) -> Result<WlBuffer, StreamError> {
    let params = dmabuf.create_params(qh, ());
    for (index, plane) in (0_u32..).zip(&picture.planes) {
        let (high, low) = split_modifier(picture.modifier);
        params.add(
            plane.fd.as_fd(),
            index,
            plane.offset,
            plane.stride,
            high,
            low,
        );
    }
    let buffer = params.create_immed(
        i32::try_from(picture.width).map_err(|_| StreamError::Resized)?,
        i32::try_from(picture.height).map_err(|_| StreamError::Resized)?,
        picture.format,
        Flags::empty(),
        qh,
        (),
    );
    params.destroy();
    Ok(buffer)
}

pub(super) fn gpu_slots(
    link: &mut Link,
    globals: &Globals,
    constraints: &Constraints,
    (width, height): (u32, u32),
    postproc: &str,
) -> Result<(Vec<CaptureSlot>, Picture), StreamError> {
    let dmabuf = globals
        .dmabuf
        .as_ref()
        .ok_or(StreamError::Missing("linux-dmabuf"))?;
    let device = constraints
        .dmabuf_device
        .ok_or(StreamError::Missing("a dma-buf device"))?;
    let node = render_node(device).ok_or(StreamError::Missing("a render node"))?;
    let (format, modifiers) = gpu_format(constraints, postproc)?;
    let allocator = GbmAllocator::open(&node)?;
    let mut slots = Vec::with_capacity(SLOTS);
    for _ in 0..SLOTS {
        let picture = allocator.allocate(width, height, format, &modifiers)?;
        let buffer = gpu_buffer(dmabuf, &picture, &link.qh)?;
        slots.push(CaptureSlot {
            slot: Slot::gpu(picture)?,
            buffer,
        });
    }
    link.roundtrip()?;
    if link.state.buffer_failed {
        return Err(StreamError::Missing("GPU buffers it can write"));
    }
    let drm_format = match &slots[0].slot.pixels {
        Pixels::Gpu(picture) => picture.drm_format(),
        Pixels::Shared(_) => None,
    }
    .ok_or(StreamError::NoFormat)?;
    let picture = Picture::DmaBuf {
        drm_format,
        postproc: postproc.to_owned(),
    };
    Ok((slots, picture))
}

pub(super) fn split_modifier(modifier: u64) -> (u32, u32) {
    let high = u32::try_from(modifier >> 32).unwrap_or(u32::MAX);
    let low = u32::try_from(modifier & u64::from(u32::MAX)).unwrap_or(u32::MAX);
    (high, low)
}

pub(super) fn shared_slots(
    link: &Link,
    globals: &Globals,
    constraints: &Constraints,
    (width, height): (u32, u32),
) -> Result<(Vec<CaptureSlot>, Picture), StreamError> {
    let format = SHM_FORMATS
        .into_iter()
        .find(|format| constraints.shm_formats.contains(format))
        .ok_or(StreamError::NoFormat)?;
    let memory = memory_format(format).ok_or(StreamError::NoFormat)?;
    let mut slots = Vec::with_capacity(SLOTS);
    for _ in 0..SLOTS {
        let picture = allocate_shared(width, height, format)?;
        let size = i32::try_from(picture.size).map_err(|_| StreamError::Resized)?;
        let pool = globals
            .shm
            .create_pool(picture.memory.as_fd(), size, &link.qh, ());
        let buffer = pool.create_buffer(
            0,
            i32::try_from(width).map_err(|_| StreamError::Resized)?,
            i32::try_from(height).map_err(|_| StreamError::Resized)?,
            i32::try_from(picture.stride).map_err(|_| StreamError::Resized)?,
            shm_format(format),
            &link.qh,
            (),
        );
        pool.destroy();
        slots.push(CaptureSlot {
            slot: Slot::shared(picture)?,
            buffer,
        });
    }
    Ok((slots, Picture::Memory { format: memory }))
}

pub(super) fn render_node(device: u64) -> Option<PathBuf> {
    let entries = std::fs::read_dir(DRI).ok()?;
    let node = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| rustix::fs::stat(path).is_ok_and(|stat| stat.st_rdev == device))?;
    let is_render = node
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(RENDER_NODE_PREFIX));
    if is_render {
        return Some(node);
    }
    let (major, minor) = (rustix::fs::major(device), rustix::fs::minor(device));
    let drm = PathBuf::from(format!("/sys/dev/char/{major}:{minor}/device/drm"));
    std::fs::read_dir(drm)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .find(|name| name.starts_with(RENDER_NODE_PREFIX))
        .map(|name| PathBuf::from(DRI).join(name))
}
