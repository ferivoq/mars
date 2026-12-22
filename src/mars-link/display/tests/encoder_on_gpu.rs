use std::path::PathBuf;
use std::time::Duration;

use mars_link_display::stream::video_encoder::VideoEncoder;

mod encoding;

const OUTPUT_WITHIN: Duration = Duration::from_secs(2);
const LATER_FRAMES_WITHIN: Duration = Duration::from_millis(60);
const HIGH_PROFILE: u8 = 100;
const NO_CONSTRAINTS: u8 = 0;

fn wanted(name: &str) -> encoding::Wanted<'_> {
    encoding::Wanted {
        name,
        output_within: OUTPUT_WITHIN,
        later_frames_within: Some(LATER_FRAMES_WITHIN),
        profile: HIGH_PROFILE,
        constraints: NO_CONSTRAINTS,
    }
}

#[test]
#[ignore = "needs the VA-API encoder (run by hand on the laptop)"]
fn frames_from_memory_come_out_as_decodable_low_latency_h264() {
    let video_encoder = VideoEncoder::Va {
        encoder: "vah264enc".to_owned(),
        node: PathBuf::from("/dev/dri/renderD128"),
        postproc: Some("vapostproc".to_owned()),
        low_power: false,
    };
    encoding::assert_low_latency_h264(&video_encoder, &wanted("encoder-va"));
}

#[test]
#[ignore = "needs NVIDIA's driver and nvh264enc (run by hand on an NVIDIA machine)"]
fn nvenc_makes_decodable_low_latency_h264_from_memory() {
    let video_encoder = VideoEncoder::Nvenc {
        encoder: "nvh264enc".to_owned(),
    };
    encoding::assert_low_latency_h264(&video_encoder, &wanted("encoder-nvenc"));
}
