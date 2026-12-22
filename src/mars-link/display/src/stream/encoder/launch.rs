use super::GOP_FRAMES;
use super::KILOBITS_PER_SECOND;
use super::Picture;
use super::TARGET_PERCENT;
use super::VideoEncoder;

const TARGET_KILOBITS_PER_SECOND: u32 = KILOBITS_PER_SECOND * TARGET_PERCENT / 100;
const BITS_PER_KILOBIT: u32 = 1_000;
const TARGET_BITS_PER_SECOND: u32 = TARGET_KILOBITS_PER_SECOND * BITS_PER_KILOBIT;
const MOST_BITS_PER_SECOND: u32 = KILOBITS_PER_SECOND * BITS_PER_KILOBIT;
const ANY_FRAME_RATE: u32 = 0;
const SOURCE: &str = "appsrc name=frames is-live=true format=time do-timestamp=false";
const IN_VA_MEMORY: &str = "video/x-raw(memory:VAMemory),format=NV12";
const ON_THE_CPU: &str = "videoconvert n-threads=4";
const SINK: &str = "appsink name=encoded sync=false emit-signals=false";

struct Encoding {
    memory_format: &'static str,
    element: String,
    profile: &'static str,
}

fn encoding(video_encoder: &VideoEncoder) -> Encoding {
    match video_encoder {
        VideoEncoder::Va { encoder, .. } => Encoding {
            memory_format: "NV12",
            element: format!("{encoder} name=encoder"),
            profile: "high",
        },
        VideoEncoder::Nvenc { encoder } => Encoding {
            memory_format: "NV12",
            element: format!(
                "{encoder} name=encoder bitrate={TARGET_KILOBITS_PER_SECOND} \
                 gop-size={GOP_FRAMES} zerolatency=true aud=false repeat-sequence-header=true"
            ),
            profile: "high",
        },
        VideoEncoder::Software { encoder } => Encoding {
            memory_format: "I420",
            element: format!(
                "{encoder} name=encoder bitrate={TARGET_BITS_PER_SECOND} \
                 max-bitrate={MOST_BITS_PER_SECOND} rate-control=bitrate \
                 enable-frame-skip=false gop-size={GOP_FRAMES} complexity=low multi-thread=4"
            ),
            profile: "constrained-baseline",
        },
    }
}

pub(super) fn pipeline(video_encoder: &VideoEncoder, picture: &Picture) -> String {
    let Encoding {
        memory_format,
        element,
        profile,
    } = encoding(video_encoder);
    let conversion = match picture {
        Picture::Memory { .. } => format!("{ON_THE_CPU} ! video/x-raw,format={memory_format}"),
        Picture::DmaBuf { postproc, .. } => format!("{postproc} ! {IN_VA_MEMORY}"),
    };
    format!(
        "{SOURCE} ! {conversion} ! {element} \
         ! video/x-h264,profile={profile},stream-format=byte-stream,alignment=au ! {SINK}"
    )
}

pub(super) fn caps(
    picture: &Picture,
    width: u32,
    height: u32,
    most_frames_per_second: Option<u32>,
) -> String {
    let frames_per_second = most_frames_per_second.unwrap_or(ANY_FRAME_RATE);
    match picture {
        Picture::Memory { format } => format!(
            "video/x-raw,format={},width={width},height={height},framerate={frames_per_second}/1",
            format.to_str()
        ),
        Picture::DmaBuf { drm_format, .. } => format!(
            "video/x-raw(memory:DMABuf),format=DMA_DRM,drm-format={drm_format},width={width},height={height},framerate={frames_per_second}/1"
        ),
    }
}
