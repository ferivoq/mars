use std::env;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process;

use mars_core_proto::video_encoder::{Family, VideoEncoder};
use serde_json::json;

use super::candidates;
use super::stamp::Stamp;
use super::va_elements::{self, ListedEncoder, VaEncoder};

const VA_PLUGIN: &str = "Plugin Details:
  Name                     va
  Description              VA-API codecs plugin
  Filename                 /usr/lib/gstreamer-1.0/libgstva.so
  Source release date      2026-11-06

  vah264dec: VA-API H.264 Decoder in Intel(R) Gen Graphics
  vah264lpenc: VA-API H.264 Low Power Encoder in Intel(R) Gen Graphics
  vah264enc: VA-API H.264 Encoder in Intel(R) Gen Graphics
  vah265enc: VA-API H.265 Encoder in Intel(R) Gen Graphics
  vapostproc: VA-API Video Postprocessor in Intel(R) Gen Graphics
  varenderD129h264enc: VA-API H.264 Encoder in AMD Radeon Graphics in renderD129
  varenderD129postproc: VA-API Video Postprocessor in AMD Radeon Graphics in renderD129
  varenderD130h264enc: VA-API H.264 Encoder in a card with no postprocessor in renderD130
  vavp8alphadecodebin: VA-API VP8 Alpha Decoder

  9 features:
  +-- 9 elements
";

const VA_ENCODER_ELEMENT: &str = concat!(
    "Element Properties:\n",
    "\n",
    "  bitrate             : The desired bitrate expressed in kbps (0: auto-calculate)\n",
    "                        flags: readable, writable\n",
    "                        Unsigned Integer. Range: 0 - 2048000 Default: 0\n",
    "  \n",
    "  device-path         : DRM device path\n",
    "                        flags: readable\n",
    "                        String. Default: \"/dev/dri/renderD129\"\n",
    "  \n",
    "  name                : The name of the object\n",
    "                        flags: readable, writable\n",
    "                        String. Default: \"varenderd129h264enc0\"\n",
    "  \n",
);

fn machine(name: &str) -> PathBuf {
    let root = env::temp_dir().join(format!("mars-video-encoder-{}-{name}", process::id()));
    fs::remove_dir_all(&root).ok();
    fs::create_dir_all(&root).unwrap();
    root
}

fn add_render_node(root: &Path, name: &str, driver: &str, boot_display: bool) {
    let device = root.join("sys/class/drm").join(name).join("device");
    fs::create_dir_all(&device).unwrap();
    symlink(
        format!("../../../bus/pci/drivers/{driver}"),
        device.join("driver"),
    )
    .unwrap();
    fs::write(
        device.join("boot_vga"),
        format!("{}\n", u8::from(boot_display)),
    )
    .unwrap();
}

fn add_pci_function(root: &Path, address: &str, class: &str, driver: &str) {
    let function = root.join("sys/bus/pci/devices").join(address);
    fs::create_dir_all(&function).unwrap();
    fs::write(function.join("class"), format!("{class}\n")).unwrap();
    symlink(format!("../../drivers/{driver}"), function.join("driver")).unwrap();
}

fn node(name: &str) -> PathBuf {
    Path::new("/dev/dri").join(name)
}

fn va(encoder: &str, node_name: &str, postproc: Option<&str>, low_power: bool) -> VideoEncoder {
    VideoEncoder::Va {
        encoder: encoder.to_string(),
        node: node(node_name),
        postproc: postproc.map(String::from),
        low_power,
    }
}

#[test]
fn va_is_tried_on_the_boot_display_first_and_never_on_nvidia_or_nouveau() {
    let root = machine("nodes");
    add_render_node(&root, "renderD128", "nouveau", false);
    add_render_node(&root, "renderD129", "i915", false);
    add_render_node(&root, "renderD130", "amdgpu", true);
    add_render_node(&root, "renderD131", "nvidia", false);
    fs::create_dir_all(root.join("sys/class/drm/card0/device")).unwrap();
    fs::create_dir_all(root.join("sys/class/drm/card0-eDP-1")).unwrap();
    let stamp = Stamp::read(&root);
    let nodes = candidates::va_nodes(&root, &stamp.render_nodes);
    fs::remove_dir_all(&root).unwrap();
    let names: Vec<&str> = stamp
        .render_nodes
        .iter()
        .map(|node| node.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["renderD128", "renderD129", "renderD130", "renderD131"]
    );
    assert_eq!(nodes, [node("renderD130"), node("renderD129")]);
}

#[test]
fn the_stamp_changes_with_a_driver_a_node_and_the_va_driver_folder() {
    let root = machine("stamp");
    add_render_node(&root, "renderD128", "i915", true);
    let first = Stamp::read(&root);
    assert_eq!(Stamp::read(&root), first);

    let driver = root.join("sys/class/drm/renderD128/device/driver");
    fs::remove_file(&driver).unwrap();
    symlink("../../../bus/pci/drivers/xe", &driver).unwrap();
    let other_driver = Stamp::read(&root);
    assert_ne!(other_driver, first);

    add_render_node(&root, "renderD129", "amdgpu", false);
    let second_node = Stamp::read(&root);
    assert_ne!(second_node, other_driver);

    fs::create_dir_all(root.join("usr/lib/dri")).unwrap();
    let va_drivers = Stamp::read(&root);
    fs::remove_dir_all(&root).unwrap();
    assert_ne!(va_drivers, second_node);
}

#[test]
fn ffmpeg_tries_each_node_plain_then_low_power() {
    let nodes = [node("renderD129"), node("renderD128")];
    assert_eq!(
        candidates::ffmpeg_va(&nodes),
        [
            va("h264_vaapi", "renderD129", None, false),
            va("h264_vaapi", "renderD129", None, true),
            va("h264_vaapi", "renderD128", None, false),
            va("h264_vaapi", "renderD128", None, true),
        ]
    );
}

#[test]
fn the_va_plugins_h264_encoders_are_listed_plain_first_each_with_its_postprocessor() {
    let listed = |encoder: &str, postproc: &str| ListedEncoder {
        encoder: encoder.to_string(),
        postproc: postproc.to_string(),
    };
    assert_eq!(
        va_elements::listed_encoders(VA_PLUGIN),
        [
            listed("vah264enc", "vapostproc"),
            listed("varenderD129h264enc", "varenderD129postproc"),
            listed("vah264lpenc", "vapostproc"),
        ]
    );
    assert!(va_elements::listed_encoders("No such element or plugin 'va'\n").is_empty());
}

#[test]
fn an_elements_render_node_is_its_device_path_default() {
    assert_eq!(
        va_elements::node_of_element(VA_ENCODER_ELEMENT),
        Some(node("renderD129"))
    );
    let without_the_property = VA_ENCODER_ELEMENT.replace("device-path", "device-name");
    assert_eq!(va_elements::node_of_element(&without_the_property), None);
}

#[test]
fn gstreamer_tries_each_nodes_own_elements_in_node_order() {
    let element = |encoder: &str, postproc: &str, node_name: &str| VaEncoder {
        encoder: encoder.to_string(),
        postproc: postproc.to_string(),
        node: node(node_name),
    };
    let listed = [
        element("vah264enc", "vapostproc", "renderD128"),
        element("varenderD129h264enc", "varenderD129postproc", "renderD129"),
        element("varenderD130h264enc", "varenderD130postproc", "renderD130"),
        element("vah264lpenc", "vapostproc", "renderD128"),
    ];
    let nodes = [node("renderD129"), node("renderD128")];
    assert_eq!(
        candidates::gstreamer_va(&nodes, &listed),
        [
            va(
                "varenderD129h264enc",
                "renderD129",
                Some("varenderD129postproc"),
                false
            ),
            va("vah264enc", "renderD128", Some("vapostproc"), false),
            va("vah264lpenc", "renderD128", Some("vapostproc"), false),
        ]
    );
}

#[test]
fn nvenc_is_a_candidate_only_where_nvidias_driver_runs_a_display_device() {
    let root = machine("nvenc");
    add_pci_function(&root, "0000:00:02.0", "0x030000", "i915");
    add_pci_function(&root, "0000:01:00.1", "0x040300", "nvidia");
    let without = candidates::nvenc(Family::Ffmpeg, &root);
    add_pci_function(&root, "0000:01:00.0", "0x030200", "nvidia");
    let ffmpeg = candidates::nvenc(Family::Ffmpeg, &root);
    let gstreamer = candidates::nvenc(Family::Gstreamer, &root);
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(without, None);
    assert_eq!(
        ffmpeg,
        Some(VideoEncoder::Nvenc {
            encoder: "h264_nvenc".into()
        })
    );
    assert_eq!(
        gstreamer,
        Some(VideoEncoder::Nvenc {
            encoder: "nvh264enc".into()
        })
    );
}

#[test]
fn each_kind_has_its_own_json() {
    let kinds = [
        (
            va("h264_vaapi", "renderD128", None, false),
            json!({"kind": "va", "encoder": "h264_vaapi", "node": "/dev/dri/renderD128"}),
        ),
        (
            va("h264_vaapi", "renderD128", None, true),
            json!({
                "kind": "va",
                "encoder": "h264_vaapi",
                "node": "/dev/dri/renderD128",
                "low_power": true,
            }),
        ),
        (
            va(
                "varenderD129h264enc",
                "renderD129",
                Some("varenderD129postproc"),
                false,
            ),
            json!({
                "kind": "va",
                "encoder": "varenderD129h264enc",
                "node": "/dev/dri/renderD129",
                "postproc": "varenderD129postproc",
            }),
        ),
        (
            VideoEncoder::Nvenc {
                encoder: "nvh264enc".into(),
            },
            json!({"kind": "nvenc", "encoder": "nvh264enc"}),
        ),
        (
            candidates::software(Family::Ffmpeg),
            json!({"kind": "software", "encoder": "libx264"}),
        ),
        (
            candidates::software(Family::Gstreamer),
            json!({"kind": "software", "encoder": "openh264enc"}),
        ),
    ];
    for (encoder, wire) in kinds {
        assert_eq!(serde_json::to_value(&encoder).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<VideoEncoder>(wire).unwrap(),
            encoder
        );
    }
    assert_eq!(
        serde_json::to_value(Family::Ffmpeg).unwrap(),
        json!("ffmpeg")
    );
    assert_eq!(
        serde_json::from_value::<Family>(json!("gstreamer")).unwrap(),
        Family::Gstreamer
    );
    assert!(serde_json::from_value::<Family>(json!("vlc")).is_err());
}
