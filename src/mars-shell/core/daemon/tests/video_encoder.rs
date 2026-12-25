#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::env;
use std::fs;
use std::fs::File;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process;
use std::time::{Duration, Instant, SystemTime};

use common::{Core, calls, eventually, logging_script, remove_dir_if_present};
use mars_core_proto::client::{CallError, Client};
use mars_core_proto::video_encoder::{FORGET, PICK};
use mars_core_proto::{Role, ToCore};
use serde_json::{Value, json};

const SOON: Duration = Duration::from_secs(3);
const TRIAL_LIMIT: Duration = Duration::from_secs(5);
const NO_ENCODER: &str = "this computer has no working video encoder";
const FFMPEG: &str = "ffmpeg";
const GST_LAUNCH: &str = "gst-launch-1.0";
const GST_INSPECT: &str = "gst-inspect-1.0";
const FFMPEG_TRIAL_NAME: &str = r#"
for argument in "$@"; do
    case "$previous" in
        -c:v) name="$argument" ;;
        -vaapi_device) node="${argument##*/}" ;;
        -low_power) low_power=-low-power ;;
    esac
    previous="$argument"
done
[ -n "$node" ] && name="$name-$node$low_power"
"#;
const GST_LAUNCH_TRIAL_NAME: &str = r#"
for argument in "$@"; do
    case "$argument" in
        fdsink) name="$linked" ;;
        "!") linked="$previous" ;;
    esac
    previous="$argument"
done
"#;
const TRIAL_OUTCOME: &str = r#"
echo "$name" >> ROOM/tried
echo $$ > "ROOM/pids/$name"
while [ -e ROOM/hold ]; do /usr/bin/sleep 0.02; done
[ -e "ROOM/hangs/$name" ] && while :; do /usr/bin/sleep 0.05; done
[ -e "ROOM/silent/$name" ] && exit 0
if [ -e "ROOM/works/$name" ]; then
    printf 'h264'
    exit 0
fi
echo "$name: no such encoder" >&2
exit 1
"#;
const FAKE_GST_INSPECT: &str = r#"
for argument in "$@"; do inspected="$argument"; done
[ -e "ROOM/inspect/$inspected" ] || exit 255
[ -e "ROOM/registry.bin" ] && [ -e "ROOM/registry-hides/$inspected" ] && exit 255
while IFS= read -r line; do printf '%s\n' "$line"; done < "ROOM/inspect/$inspected"
"#;

struct Room {
    root: PathBuf,
}

impl Room {
    fn new(name: &str) -> Room {
        let root =
            env::temp_dir().join(format!("mars-core-video-encoder-{}-{name}", process::id()));
        remove_dir_if_present(&root);
        for folder in [
            "bin",
            "works",
            "silent",
            "hangs",
            "pids",
            "inspect",
            "registry-hides",
            "usr/lib/dri",
            "sys/class/drm",
            "sys/bus/pci/devices",
        ] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let room = Room { root };
        let outcome = room.placed(TRIAL_OUTCOME);
        let bin = room.root.join("bin");
        logging_script(&bin, FFMPEG, &format!("{FFMPEG_TRIAL_NAME}{outcome}"));
        logging_script(
            &bin,
            GST_LAUNCH,
            &format!("{GST_LAUNCH_TRIAL_NAME}{outcome}"),
        );
        logging_script(&bin, GST_INSPECT, &room.placed(FAKE_GST_INSPECT));
        room
    }

    fn placed(&self, script: &str) -> String {
        script.replace("ROOM", self.root.to_str().unwrap())
    }

    fn core(&self, extra: &[&str]) -> Core {
        let mut args = vec!["--modules", "video_encoder"];
        args.extend_from_slice(extra);
        let bin = self.root.join("bin");
        Core::start_with(
            &args,
            &[
                ("PATH", bin.to_str().unwrap()),
                ("MARS_SYSROOT", self.root.to_str().unwrap()),
                ("GST_REGISTRY", self.registry().to_str().unwrap()),
            ],
        )
    }

    fn registry(&self) -> PathBuf {
        self.root.join("registry.bin")
    }

    fn gstreamer_has_nvenc(&self) {
        fs::write(self.root.join("inspect/nvh264enc"), "").unwrap();
    }

    fn registry_was_cached_without(&self, element: &str) {
        fs::write(self.registry(), "").unwrap();
        fs::write(self.root.join("registry-hides").join(element), "").unwrap();
    }

    fn driver_link(&self, node: &str) -> PathBuf {
        self.root
            .join("sys/class/drm")
            .join(node)
            .join("device/driver")
    }

    fn has_render_node(&self, node: &str, driver: &str, boot_display: bool) {
        let link = self.driver_link(node);
        let device = link.parent().unwrap();
        fs::create_dir_all(device).unwrap();
        symlink(format!("../../../bus/pci/drivers/{driver}"), &link).unwrap();
        fs::write(
            device.join("boot_vga"),
            format!("{}\n", u8::from(boot_display)),
        )
        .unwrap();
    }

    fn rebinds(&self, node: &str, driver: &str) {
        let link = self.driver_link(node);
        fs::remove_file(&link).unwrap();
        symlink(format!("../../../bus/pci/drivers/{driver}"), &link).unwrap();
    }

    fn has_nvidia_card(&self) {
        let function = self.root.join("sys/bus/pci/devices/0000:01:00.0");
        fs::create_dir_all(&function).unwrap();
        fs::write(function.join("class"), "0x030200\n").unwrap();
        symlink("../../drivers/nvidia", function.join("driver")).unwrap();
    }

    fn gets_a_va_driver(&self) {
        let later = SystemTime::now() + Duration::from_mins(1);
        let folder = File::open(self.root.join("usr/lib/dri")).unwrap();
        folder.set_modified(later).unwrap();
    }

    fn va_plugin_lists(&self, elements: &[(&str, &str)]) {
        use std::fmt::Write;

        let mut plugin = String::from("Plugin Details:\n  Name                     va\n\n");
        for (element, node) in elements {
            writeln!(plugin, "  {element}: VA-API element in a made-up card").unwrap();
            let details = format!(
                "  device-path         : DRM device path\n\
                 \x20                       flags: readable\n\
                 \x20                       String. Default: \"/dev/dri/{node}\"\n\
                 \x20 \n"
            );
            fs::write(self.root.join("inspect").join(element), details).unwrap();
        }
        fs::write(self.root.join("inspect/va"), plugin).unwrap();
    }

    fn trial_of(&self, name: &str, outcome: &str) {
        fs::write(self.root.join(outcome).join(name), "").unwrap();
    }

    fn holds_trials(&self) {
        fs::write(self.root.join("hold"), "").unwrap();
    }

    fn lets_trials_go(&self) {
        fs::remove_file(self.root.join("hold")).unwrap();
    }

    fn tried(&self) -> Vec<String> {
        fs::read_to_string(self.root.join("tried"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    fn runs_of(&self, program: &str) -> Vec<String> {
        calls(&self.root.join("bin"))
            .into_iter()
            .filter_map(|call| {
                call.strip_prefix(program)
                    .and_then(|arguments| arguments.strip_prefix(' '))
                    .map(String::from)
            })
            .collect()
    }

    fn still_runs(&self, name: &str) -> bool {
        let pid = fs::read_to_string(self.root.join("pids").join(name)).unwrap();
        fs::read_to_string(format!("/proc/{}/stat", pid.trim()))
            .is_ok_and(|stat| !stat.contains(") Z "))
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        remove_dir_if_present(&self.root);
    }
}

fn pick(client: &mut Client, family: &str) -> Result<Value, CallError> {
    client.call(PICK, json!({"family": family})).unwrap()
}

fn forget(client: &mut Client, family: &str) -> Result<Value, CallError> {
    client.call(FORGET, json!({"family": family})).unwrap()
}

fn asks_without_waiting(client: &mut Client, family: &str) {
    client
        .send(&ToCore::Cmd {
            id: Some("pick".into()),
            verb: PICK.into(),
            args: json!({"family": family}),
        })
        .unwrap();
}

#[test]
fn gstreamer_tries_the_boot_displays_gpu_then_the_others_then_software() {
    let room = Room::new("gstreamer-order");
    room.has_render_node("renderD128", "nouveau", false);
    room.has_render_node("renderD129", "i915", false);
    room.has_render_node("renderD130", "amdgpu", true);
    room.va_plugin_lists(&[
        ("vah264lpenc", "renderD129"),
        ("vah264enc", "renderD129"),
        ("vapostproc", "renderD129"),
        ("varenderD128h264enc", "renderD128"),
        ("varenderD128postproc", "renderD128"),
        ("varenderD130h264enc", "renderD130"),
        ("varenderD130postproc", "renderD130"),
    ]);
    room.trial_of("openh264enc", "works");
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    assert_eq!(
        pick(&mut ctl, "gstreamer").unwrap(),
        json!({"kind": "software", "encoder": "openh264enc"})
    );
    assert_eq!(
        room.tried(),
        [
            "varenderD130h264enc",
            "vah264enc",
            "vah264lpenc",
            "openh264enc"
        ]
    );
    let trials = room.runs_of(GST_LAUNCH);
    assert_eq!(
        trials[0],
        "-q videotestsrc num-buffers=2 ! video/x-raw,width=1280,height=720 ! \
         varenderD130postproc ! video/x-raw(memory:VAMemory),format=NV12 ! \
         varenderD130h264enc ! fdsink fd=1"
    );
    assert_eq!(
        trials[3],
        "-q videotestsrc num-buffers=2 ! video/x-raw,format=I420,width=1280,height=720 ! \
         openh264enc ! fdsink fd=1"
    );
    assert_eq!(
        room.runs_of(GST_INSPECT),
        [
            "--no-colors va",
            "--no-colors vah264enc",
            "--no-colors varenderD128h264enc",
            "--no-colors varenderD130h264enc",
            "--no-colors vah264lpenc",
        ]
    );
}

#[test]
fn ffmpeg_tries_each_gpu_plain_then_low_power_then_software() {
    let room = Room::new("ffmpeg-order");
    room.has_render_node("renderD128", "nouveau", false);
    room.has_render_node("renderD129", "i915", false);
    room.has_render_node("renderD130", "amdgpu", true);
    room.trial_of("libx264", "works");
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    assert_eq!(
        pick(&mut ctl, "ffmpeg").unwrap(),
        json!({"kind": "software", "encoder": "libx264"})
    );
    assert_eq!(
        room.tried(),
        [
            "h264_vaapi-renderD130",
            "h264_vaapi-renderD130-low-power",
            "h264_vaapi-renderD129",
            "h264_vaapi-renderD129-low-power",
            "libx264",
        ]
    );
    let trials = room.runs_of(FFMPEG);
    assert_eq!(
        trials[0],
        "-loglevel error -vaapi_device /dev/dri/renderD130 -f lavfi -i nullsrc=s=1280x720 \
         -vf format=nv12,hwupload -frames:v 2 -c:v h264_vaapi -f h264 -"
    );
    assert_eq!(
        trials[1],
        "-loglevel error -vaapi_device /dev/dri/renderD130 -f lavfi -i nullsrc=s=1280x720 \
         -vf format=nv12,hwupload -frames:v 2 -c:v h264_vaapi -low_power 1 -f h264 -"
    );
    assert_eq!(
        trials[4],
        "-loglevel error -f lavfi -i nullsrc=s=1280x720 -frames:v 2 -c:v libx264 \
         -preset ultrafast -pix_fmt yuv420p -f h264 -"
    );
}

#[test]
fn a_trial_that_fails_or_writes_nothing_is_passed_over() {
    let room = Room::new("passed-over");
    room.has_render_node("renderD128", "i915", true);
    room.trial_of("h264_vaapi-renderD128", "silent");
    room.trial_of("libx264", "works");
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    assert_eq!(
        pick(&mut ctl, "ffmpeg").unwrap(),
        json!({"kind": "software", "encoder": "libx264"})
    );
    assert_eq!(
        room.tried(),
        [
            "h264_vaapi-renderD128",
            "h264_vaapi-renderD128-low-power",
            "libx264"
        ]
    );
}

#[test]
fn a_gpu_encoder_that_works_is_the_answer_with_its_node() {
    let room = Room::new("va");
    room.has_render_node("renderD128", "nouveau", false);
    room.has_render_node("renderD129", "amdgpu", true);
    room.va_plugin_lists(&[("vah264enc", "renderD129"), ("vapostproc", "renderD129")]);
    for encoder in ["h264_vaapi-renderD129", "vah264enc", "libx264"] {
        room.trial_of(encoder, "works");
    }
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    assert_eq!(
        pick(&mut ctl, "ffmpeg").unwrap(),
        json!({"kind": "va", "encoder": "h264_vaapi", "node": "/dev/dri/renderD129"})
    );
    assert_eq!(
        pick(&mut ctl, "gstreamer").unwrap(),
        json!({
            "kind": "va",
            "encoder": "vah264enc",
            "node": "/dev/dri/renderD129",
            "postproc": "vapostproc",
        })
    );
    assert_eq!(room.tried(), ["h264_vaapi-renderD129", "vah264enc"]);
}

#[test]
fn the_low_power_encoder_is_the_answer_where_only_it_works() {
    let room = Room::new("low-power");
    room.has_render_node("renderD128", "i915", true);
    room.va_plugin_lists(&[
        ("vah264enc", "renderD128"),
        ("vah264lpenc", "renderD128"),
        ("vapostproc", "renderD128"),
    ]);
    room.trial_of("h264_vaapi-renderD128-low-power", "works");
    room.trial_of("vah264lpenc", "works");
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    assert_eq!(
        pick(&mut ctl, "ffmpeg").unwrap(),
        json!({
            "kind": "va",
            "encoder": "h264_vaapi",
            "node": "/dev/dri/renderD128",
            "low_power": true,
        })
    );
    assert_eq!(
        pick(&mut ctl, "gstreamer").unwrap(),
        json!({
            "kind": "va",
            "encoder": "vah264lpenc",
            "node": "/dev/dri/renderD128",
            "postproc": "vapostproc",
        })
    );
}

#[test]
fn nvenc_is_tried_where_nvidias_driver_drives_a_card() {
    let room = Room::new("nvidia");
    room.has_render_node("renderD128", "nvidia", true);
    room.has_nvidia_card();
    room.gstreamer_has_nvenc();
    for encoder in ["h264_nvenc", "nvh264enc", "libx264", "openh264enc"] {
        room.trial_of(encoder, "works");
    }
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    assert_eq!(
        pick(&mut ctl, "ffmpeg").unwrap(),
        json!({"kind": "nvenc", "encoder": "h264_nvenc"})
    );
    assert_eq!(
        pick(&mut ctl, "gstreamer").unwrap(),
        json!({"kind": "nvenc", "encoder": "nvh264enc"})
    );
    assert_eq!(room.tried(), ["h264_nvenc", "nvh264enc"]);
    assert_eq!(
        room.runs_of(GST_INSPECT),
        ["--no-colors va", "--no-colors nvh264enc"]
    );
}

#[test]
fn a_registry_cached_without_nvenc_is_rebuilt_once_before_nvenc_is_tried() {
    let room = Room::new("stale-registry");
    room.has_render_node("renderD128", "nvidia", true);
    room.has_nvidia_card();
    room.gstreamer_has_nvenc();
    room.registry_was_cached_without("nvh264enc");
    room.trial_of("nvh264enc", "works");
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    assert_eq!(
        pick(&mut ctl, "gstreamer").unwrap(),
        json!({"kind": "nvenc", "encoder": "nvh264enc"})
    );
    assert!(!room.registry().exists(), "the stale registry is removed");
    assert_eq!(
        room.runs_of(GST_INSPECT),
        [
            "--no-colors va",
            "--no-colors nvh264enc",
            "--no-colors nvh264enc"
        ]
    );
}

#[test]
fn nvenc_missing_even_from_a_rebuilt_registry_is_passed_over() {
    let room = Room::new("no-nvcodec");
    room.has_render_node("renderD128", "nvidia", true);
    room.has_nvidia_card();
    room.trial_of("nvh264enc", "works");
    room.trial_of("openh264enc", "works");
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    assert_eq!(
        pick(&mut ctl, "gstreamer").unwrap(),
        json!({"kind": "software", "encoder": "openh264enc"})
    );
    assert_eq!(room.tried(), ["openh264enc"]);
}

#[test]
fn a_hybrid_laptop_whose_integrated_gpu_encodes_never_looks_at_nvenc() {
    let room = Room::new("hybrid");
    room.has_render_node("renderD128", "nvidia", false);
    room.has_render_node("renderD129", "amdgpu", true);
    room.has_nvidia_card();
    room.gstreamer_has_nvenc();
    room.va_plugin_lists(&[("vah264enc", "renderD129"), ("vapostproc", "renderD129")]);
    for encoder in [
        "h264_vaapi-renderD129",
        "vah264enc",
        "h264_nvenc",
        "nvh264enc",
    ] {
        room.trial_of(encoder, "works");
    }
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    assert_eq!(pick(&mut ctl, "ffmpeg").unwrap()["kind"], "va");
    assert_eq!(pick(&mut ctl, "gstreamer").unwrap()["kind"], "va");
    assert_eq!(room.tried(), ["h264_vaapi-renderD129", "vah264enc"]);
    assert!(
        !room
            .runs_of(GST_INSPECT)
            .contains(&"--no-colors nvh264enc".to_owned()),
        "listing nvh264enc loads NVIDIA's plugin, which wakes the card"
    );
}

#[test]
fn the_families_are_tried_apart() {
    let room = Room::new("families");
    room.has_render_node("renderD128", "i915", true);
    room.va_plugin_lists(&[("vah264enc", "renderD128"), ("vapostproc", "renderD128")]);
    room.trial_of("libx264", "works");
    room.trial_of("openh264enc", "works");
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    pick(&mut ctl, "ffmpeg").unwrap();
    assert_eq!(room.runs_of(FFMPEG).len(), 3);
    assert!(room.runs_of(GST_LAUNCH).is_empty());
    assert!(room.runs_of(GST_INSPECT).is_empty());

    pick(&mut ctl, "gstreamer").unwrap();
    assert_eq!(room.runs_of(FFMPEG).len(), 3);
    assert_eq!(room.runs_of(GST_LAUNCH).len(), 2);
}

#[test]
fn a_kept_answer_runs_nothing_until_a_gpu_or_va_driver_changes_or_it_is_forgotten() {
    let room = Room::new("kept");
    room.has_render_node("renderD128", "i915", true);
    room.trial_of("h264_vaapi-renderD128", "works");
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);
    let va = json!({"kind": "va", "encoder": "h264_vaapi", "node": "/dev/dri/renderD128"});

    assert_eq!(pick(&mut ctl, "ffmpeg").unwrap(), va);
    assert_eq!(pick(&mut ctl, "ffmpeg").unwrap(), va);
    assert_eq!(room.runs_of(FFMPEG).len(), 1, "the second pick ran nothing");

    room.gets_a_va_driver();
    assert_eq!(pick(&mut ctl, "ffmpeg").unwrap(), va);
    assert_eq!(room.runs_of(FFMPEG).len(), 2, "a new VA driver");

    room.rebinds("renderD128", "xe");
    assert_eq!(pick(&mut ctl, "ffmpeg").unwrap(), va);
    assert_eq!(room.runs_of(FFMPEG).len(), 3, "another driver on the node");

    room.has_render_node("renderD129", "amdgpu", false);
    assert_eq!(pick(&mut ctl, "ffmpeg").unwrap(), va);
    assert_eq!(room.runs_of(FFMPEG).len(), 4, "a GPU was plugged in");

    assert_eq!(forget(&mut ctl, "gstreamer").unwrap(), json!({}));
    assert_eq!(pick(&mut ctl, "ffmpeg").unwrap(), va);
    assert_eq!(
        room.runs_of(FFMPEG).len(),
        4,
        "the other family was forgotten"
    );

    assert_eq!(forget(&mut ctl, "ffmpeg").unwrap(), json!({}));
    assert_eq!(pick(&mut ctl, "ffmpeg").unwrap(), va);
    assert_eq!(room.runs_of(FFMPEG).len(), 5, "forgotten");
}

#[test]
fn two_picks_at_once_share_one_trial() {
    let room = Room::new("shared");
    room.trial_of("libx264", "works");
    room.holds_trials();
    let core = room.core(&[]);
    let mut first = core.client(Role::Ctl);
    let mut second = core.client(Role::Ctl);

    asks_without_waiting(&mut first, "ffmpeg");
    asks_without_waiting(&mut second, "ffmpeg");
    for asker in [&mut first, &mut second] {
        forget(asker, "gstreamer").unwrap();
    }
    room.lets_trials_go();

    let software = json!({"kind": "software", "encoder": "libx264"});
    assert_eq!(first.reply("pick").unwrap().unwrap(), software);
    assert_eq!(second.reply("pick").unwrap().unwrap(), software);
    assert_eq!(room.tried(), ["libx264"]);
}

#[test]
fn no_working_encoder_is_an_error_and_the_next_pick_tries_again() {
    let room = Room::new("none");
    room.has_render_node("renderD128", "i915", true);
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    for picks in 1..=2 {
        let failed = pick(&mut ctl, "ffmpeg").unwrap_err();
        assert_eq!(
            (failed.code.as_str(), failed.msg.as_str()),
            ("failed", NO_ENCODER)
        );
        assert_eq!(room.runs_of(FFMPEG).len(), 3 * picks);
    }
    assert!(
        core.log()
            .contains("h264_vaapi-renderD128: no such encoder"),
        "{}",
        core.log()
    );
}

#[test]
fn a_trial_that_never_ends_is_killed_and_passed_over() {
    let room = Room::new("hangs");
    room.has_render_node("renderD128", "i915", true);
    room.trial_of("h264_vaapi-renderD128", "hangs");
    room.trial_of("h264_vaapi-renderD128-low-power", "works");
    let core = room.core(&[]);
    let mut ctl = core.client(Role::Ctl);

    let asked = Instant::now();
    assert_eq!(
        pick(&mut ctl, "ffmpeg").unwrap(),
        json!({
            "kind": "va",
            "encoder": "h264_vaapi",
            "node": "/dev/dri/renderD128",
            "low_power": true,
        })
    );
    assert!(asked.elapsed() >= TRIAL_LIMIT, "{:?}", asked.elapsed());
    eventually(SOON, || !room.still_runs("h264_vaapi-renderD128"));
}

#[test]
fn an_observing_core_picks_too_and_an_unknown_family_is_a_bad_request() {
    let room = Room::new("observing");
    room.trial_of("libx264", "works");
    let core = room.core(&["--observe"]);
    let mut ctl = core.client(Role::Ctl);

    assert_eq!(
        pick(&mut ctl, "ffmpeg").unwrap(),
        json!({"kind": "software", "encoder": "libx264"})
    );
    assert_eq!(forget(&mut ctl, "ffmpeg").unwrap(), json!({}));
    assert_eq!(pick(&mut ctl, "vlc").unwrap_err().code, "bad_request");
    assert_eq!(forget(&mut ctl, "vlc").unwrap_err().code, "bad_request");
    let no_family = ctl.call(PICK, json!({})).unwrap().unwrap_err();
    assert_eq!(no_family.code, "bad_request");
    let no_such_command = ctl
        .call("video_encoder.list", json!({"family": "ffmpeg"}))
        .unwrap()
        .unwrap_err();
    assert_eq!(no_such_command.code, "unknown");
}
