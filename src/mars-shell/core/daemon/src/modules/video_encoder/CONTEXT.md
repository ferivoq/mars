# video_encoder

Which H.264 encoder works on this computer (INTERFACE 3.17d; "Video encoder" in the GLOSSARY): a
GPU encoder through VA-API, then through NVENC, else the software encoder. Screen recording and a
phone used as a display ask here instead of each naming an encoder; the camera clip doesn't yet
(it names `vah264enc`, so it needs a GPU that encodes through VA-API). The module says which kind
and which element or device; each asker owns its own properties (bitrate, key frames, profile).

## Why a trial, and what counts as working

- Listed is not working: ffmpeg lists `h264_nvenc` on a machine with no NVIDIA card, where it
  exits 255 with no bytes. So each candidate encodes two 1280x720 test frames into a pipe, and
  it works when the child exits 0 **and** bytes came out.
- The GStreamer VA trial goes through the postprocessor into VA memory
  (`POSTPROC ! video/x-raw(memory:VAMemory),format=NV12 ! ENCODER`) because that is the route
  the askers use: a postprocessor that can't feed the encoder has to fail here, not in a clip.
- ffmpeg's VA encoder is tried a second time with `-low_power 1`: some Intel chips only have the
  low-power entry point. GStreamer names that one as an element of its own (`…h264lpenc`), so
  its answer has no `low_power`, and ffmpeg's has no `postproc`.
- A trial took 0.1 to 0.8 s on an idle laptop and up to 2.3 s under heavy load. Each child gets
  5 s, then it is killed and the next candidate is tried. `gst-inspect-1.0` gets the same limit, except
  its first run, the `va` plugin's listing, which gets a minute and runs even on a machine with
  no VA candidate: the first GStreamer program after an install, a plugin update or a cleared
  `~/.cache/gstreamer-1.0` rebuilds the plugin registry (about 7 s here, longer under load),
  and a trial that paid for that scan would be passed over as broken.
- The children are found on core's `PATH`, get the parent-death signal and are killed when the
  module's task ends. A trial writes nothing (the one file ever removed is a
  cache, GStreamer's registry, below), so the commands are not acting and a dev core answers them.

## When it runs

- Nothing at start-up and no topic: nothing shows the encoder, and most sessions never record.
  The first `pick` for a family runs its trial as a task; everyone who asks meanwhile waits for
  that one answer. `pick` has no command timeout, since the list is finite and every child has
  its own limit; the default 30 s could cut off a machine whose GPU trials all hang.
- The families are tried apart, each only when asked for: their GPU encoders need different
  libraries (ffmpeg's NVENC `libnvidia-encode`, GStreamer's `libcuda` and its own plugin), and a
  recording should not pay for GStreamer's trial.
- An answer is kept in memory with the stamp it was tried under: every `/sys/class/drm/renderD*`
  with its driver's name (an external GPU plugged or pulled) and the modification time of
  `/usr/lib/dri` (a VA driver package installed mid-session). The stamp is read on every `pick`
  (a readdir, a readlink per node, one stat; no watcher) and a kept answer counts only under
  the same stamp. "No working encoder" is never kept.
- Tried again also when core starts, which is every login (a new kernel driver or a GPU switch
  takes a restart of the computer, so there is no hook for those), and after `forget`, which an
  asker sends when the picked encoder failed in use.

## Which GPUs are tried

- VA candidates come from sysfs, never from opening a node: opening the render node of a
  sleeping discrete card wakes it. Only `device/driver` and `device/boot_vga` are read, never
  anything under `power/`.
- A node whose driver is `nvidia` or `nouveau` is left out: neither encodes through VA
  (`libva-nvidia-driver` only decodes). The node of the boot display comes first.
- GStreamer names the first device's elements `vah264enc` and `vapostproc`, every other device's
  `varenderD129h264enc` and `varenderD129postproc`; which device is "first" is GStreamer's
  choice. So the `va` plugin's features are listed with `gst-inspect-1.0`, and each encoder is
  matched to its node by the default of its `device-path` property, which `gst-inspect-1.0`
  prints without opening the node. An encoder whose postprocessor is not listed is left out.
  `--no-colors` keeps the output plain whatever the environment says.
- NVENC comes after VA failed everywhere, and only when a display-class PCI device is bound
  to `nvidia`, so a hybrid laptop whose integrated GPU encodes never wakes the NVIDIA card: even
  listing `nvh264enc` loads GStreamer's NVIDIA plugin, which starts CUDA. It needs
  `nvidia_uvm` loaded (`/dev/nvidia-uvm`); without it CUDA fails with `CUDA_ERROR_UNKNOWN`
  and both families' NVENC trials fail.

## GStreamer's registry and NVENC

GStreamer keeps what each plugin offered in `~/.cache/gstreamer-1.0/registry.*.bin` (or
`$GST_REGISTRY`) and loads a plugin again only when its file changes. Its NVIDIA plugin
registers no element where CUDA can't start (nouveau, a boot before the driver was in place,
`nvidia_uvm` not loaded), and that empty answer is kept after the driver works. So before the
GStreamer NVENC trial `nvh264enc` is looked up, and when it isn't listed the registry files are
removed and it is looked up again, with the minute a rebuild may take (about 3 s on a GTX 1650
laptop). The cache removed is the one core's children and mars-link read (`xdg::cache()`, core's
own `XDG_CACHE_HOME`). mars-link loads the registry when a display starts, after its pick, so it
reads the rebuilt one. Where the plugin is missing or CUDA still fails, the rebuild is paid once
per core start, since the software answer is then kept.

## Decisions

- A module of its own, not part of camera or capture: the other askers would call `camera.*`
  or `capture.*` for something that is neither, and capture's commands are acting.
- One owner task, not a shared type behind a lock: two askers share a trial by construction,
  and the recording script and mars-link are outside core, so a command on the socket is needed
  anyway.
- Not a script with a stamp file: its text would be parsed in three places and need a lock.
- Not a trial at login, and not each asker walking its own list: 1 to 3 s at every login for
  what most sessions never use, or three copies of the order with the failed tries paid on
  every use.
- `Family` and `VideoEncoder` live in `mars-core-proto` (its CONTEXT.md).

## Tests

The crate's unit tests cover the order from a made-up sysfs, what is read from
`gst-inspect-1.0` and each kind's JSON. `daemon/tests/video_encoder.rs` runs a test core against
fake programs (daemon/tests/CONTEXT.md).
