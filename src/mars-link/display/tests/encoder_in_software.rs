use std::time::Duration;

use mars_link_display::stream::video_encoder::VideoEncoder;

mod encoding;

const OUTPUT_WITHIN: Duration = Duration::from_secs(20);
const BASELINE_PROFILE: u8 = 66;
const CONSTRAINT_SET_1: u8 = 0x40;

#[test]
fn the_software_encoder_makes_decodable_constrained_baseline_h264() {
    let video_encoder = VideoEncoder::Software {
        encoder: "openh264enc".to_owned(),
    };
    let wanted = encoding::Wanted {
        name: "encoder-software",
        output_within: OUTPUT_WITHIN,
        later_frames_within: None,
        profile: BASELINE_PROFILE,
        constraints: CONSTRAINT_SET_1,
    };
    encoding::assert_low_latency_h264(&video_encoder, &wanted);
}
