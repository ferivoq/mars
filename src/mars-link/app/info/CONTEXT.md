# Device info (`backends/mars/info/`)

The laptop shows this device's battery, storage, model and Android version. Device → laptop
`mars.device.info {battery 0-100, charging, fullIn (min or -1), batteryTemp? (tenths °C),
storageFree, storageTotal, model, android, playing: {title, artist, playing}|null}`, always the
full body; laptop → device `mars.device.info.ask {}`. The laptop's side: `../../daemon/CONTEXT.md`
(`DeviceInfo()`). `Info.kt` owns the state (one worker thread);
`InfoPackets.kt` builds the body (pure, unit-tested in `InfoPacketsTest`).
- `mars.device.info` (always the full body) goes to a laptop when its link opens and in answer
  to its `mars.device.info.ask`, and to every linked laptop when the battery level or charging
  state changes. `fullIn` or `batteryTemp` alone changing sends nothing.
- Battery: the `ACTION_BATTERY_CHANGED` receiver is registered while at least one laptop is
  linked and unregistered when the last link ends, so nothing runs unlinked. `charging` is
  "plugged in" (`EXTRA_PLUGGED != 0`), level is `EXTRA_LEVEL * 100 / EXTRA_SCALE`, `fullIn` is
  `computeChargeTimeRemaining()` in minutes, -1 when unknown or not plugged in. `batteryTemp`
  is `EXTRA_TEMPERATURE` as Android gives it (tenths of °C), left out when the intent has none;
  it rides along with the battery fields, never its own send. A link opening or an ask re-reads
  the sticky intent.
- Storage: `StatFs` on the data partition (`Environment.getDataDirectory()`, the same partition
  as the primary shared storage), read only on link open and on ask; a battery change reuses it.
- `model` = `Build.MODEL`, `android` = `Build.VERSION.RELEASE`.
- `playing` is always null: the app reads no other app's media session (the notification listener
  (`../CONTEXT.md`, "Notifications on the laptop") skips media notifications; the MPRIS plugin only publishes the laptop's media).
