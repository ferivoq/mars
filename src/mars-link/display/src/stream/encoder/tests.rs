use std::path::PathBuf;

use gstreamer_video as gst_video;

use super::Picture;
use super::VideoEncoder;
use super::launch;
use super::most_frames_per_second;

const WIDTH: u32 = 2800;
const HEIGHT: u32 = 1752;

fn va(encoder: &str, postproc: &str) -> VideoEncoder {
    VideoEncoder::Va {
        encoder: encoder.to_owned(),
        node: PathBuf::from("/dev/dri/renderD128"),
        postproc: Some(postproc.to_owned()),
        low_power: false,
    }
}

fn nvenc() -> VideoEncoder {
    VideoEncoder::Nvenc {
        encoder: "nvh264enc".to_owned(),
    }
}

fn software() -> VideoEncoder {
    VideoEncoder::Software {
        encoder: "openh264enc".to_owned(),
    }
}

fn from_memory() -> Picture {
    Picture::Memory {
        format: gst_video::VideoFormat::Bgrx,
    }
}

fn from_the_gpu(postproc: &str) -> Picture {
    Picture::DmaBuf {
        drm_format: "AR24:0x0100000000000009".to_owned(),
        postproc: postproc.to_owned(),
    }
}

#[test]
fn the_first_gpu_keeps_the_pipelines_from_before_the_pick() {
    let video_encoder = va("vah264enc", "vapostproc");
    assert_eq!(
        launch::pipeline(&video_encoder, &from_the_gpu("vapostproc")),
        "appsrc name=frames is-live=true format=time do-timestamp=false \
         ! vapostproc ! video/x-raw(memory:VAMemory),format=NV12 \
         ! vah264enc name=encoder \
         ! video/x-h264,profile=high,stream-format=byte-stream,alignment=au \
         ! appsink name=encoded sync=false emit-signals=false"
    );
    assert_eq!(
        launch::pipeline(&video_encoder, &from_memory()),
        "appsrc name=frames is-live=true format=time do-timestamp=false \
         ! videoconvert n-threads=4 ! video/x-raw,format=NV12 \
         ! vah264enc name=encoder \
         ! video/x-h264,profile=high,stream-format=byte-stream,alignment=au \
         ! appsink name=encoded sync=false emit-signals=false"
    );
}

#[test]
fn another_gpu_puts_its_own_elements_in_the_same_pipelines() {
    let video_encoder = va("varenderD129h264enc", "varenderD129postproc");
    assert_eq!(
        launch::pipeline(&video_encoder, &from_the_gpu("varenderD129postproc")),
        "appsrc name=frames is-live=true format=time do-timestamp=false \
         ! varenderD129postproc ! video/x-raw(memory:VAMemory),format=NV12 \
         ! varenderD129h264enc name=encoder \
         ! video/x-h264,profile=high,stream-format=byte-stream,alignment=au \
         ! appsink name=encoded sync=false emit-signals=false"
    );
    assert_eq!(
        launch::pipeline(&video_encoder, &from_memory()),
        "appsrc name=frames is-live=true format=time do-timestamp=false \
         ! videoconvert n-threads=4 ! video/x-raw,format=NV12 \
         ! varenderD129h264enc name=encoder \
         ! video/x-h264,profile=high,stream-format=byte-stream,alignment=au \
         ! appsink name=encoded sync=false emit-signals=false"
    );
}

#[test]
fn nvenc_takes_nv12_from_memory_and_repeats_the_headers_without_delimiters() {
    assert_eq!(
        launch::pipeline(&nvenc(), &from_memory()),
        "appsrc name=frames is-live=true format=time do-timestamp=false \
         ! videoconvert n-threads=4 ! video/x-raw,format=NV12 \
         ! nvh264enc name=encoder bitrate=12000 gop-size=1024 zerolatency=true aud=false \
         repeat-sequence-header=true \
         ! video/x-h264,profile=high,stream-format=byte-stream,alignment=au \
         ! appsink name=encoded sync=false emit-signals=false"
    );
}

#[test]
fn the_software_encoder_takes_i420_and_writes_constrained_baseline() {
    assert_eq!(
        launch::pipeline(&software(), &from_memory()),
        "appsrc name=frames is-live=true format=time do-timestamp=false \
         ! videoconvert n-threads=4 ! video/x-raw,format=I420 \
         ! openh264enc name=encoder bitrate=12000000 max-bitrate=20000000 \
         rate-control=bitrate enable-frame-skip=false gop-size=1024 complexity=low \
         multi-thread=4 \
         ! video/x-h264,profile=constrained-baseline,stream-format=byte-stream,alignment=au \
         ! appsink name=encoded sync=false emit-signals=false"
    );
}

#[test]
fn only_the_software_encoder_has_a_frame_rate() {
    assert_eq!(most_frames_per_second(&va("vah264enc", "vapostproc")), None);
    assert_eq!(most_frames_per_second(&nvenc()), None);
    assert_eq!(most_frames_per_second(&software()), Some(30));
}

#[test]
fn the_caps_name_the_frame_rate_only_when_there_is_one() {
    assert_eq!(
        launch::caps(&from_memory(), WIDTH, HEIGHT, None),
        "video/x-raw,format=BGRx,width=2800,height=1752,framerate=0/1"
    );
    assert_eq!(
        launch::caps(&from_the_gpu("vapostproc"), WIDTH, HEIGHT, None),
        "video/x-raw(memory:DMABuf),format=DMA_DRM,drm-format=AR24:0x0100000000000009,\
         width=2800,height=1752,framerate=0/1"
    );
    assert_eq!(
        launch::caps(&from_memory(), WIDTH, HEIGHT, Some(30)),
        "video/x-raw,format=BGRx,width=2800,height=1752,framerate=30/1"
    );
}
