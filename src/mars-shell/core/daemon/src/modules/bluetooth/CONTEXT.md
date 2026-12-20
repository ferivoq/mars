# bluetooth

`bluetooth` (INTERFACE 3.8) reads the adapter and devices from BlueZ's object manager
on the system bus (`util/objmgr.rs`), as the bar's Bluetooth source and the Bluetooth panel show
them. `view.rs` holds the device kinds, glyphs, battery, the panel's rows and lists, the
details page and the bar's Bluetooth source. Golden-tested by `goldens/bluetooth.jsonl`
(recorded over made-up BlueZ objects).

## Reading

GetManagedObjects with NO_AUTO_START (asking never starts bluetoothd) and BlueZ's signals.

## Acting (actions.rs, agent.rs)

A core that may act exports `org.bluez.Agent1` at `/com/marslinux/shell/bluetooth_agent` once and
registers it (`KeyboardDisplay`) whenever the object mirror goes from no BlueZ to BlueZ. It never
calls RequestDefaultAgent: RegisterAgent alone puts an agent in BlueZ's default queue (the first
one registered heads it, later ones wait behind), and mars-link's agent asks to head it only while
its pairing window is open, then unregisters, so BlueZ falls back to this one. Another agent that
registered first (a terminal's) keeps Connect's questions; this core doesn't take them from it.

Being registered all the time means BlueZ hands this agent every request, from any device, and
the adapter stays bondable. So `answers_for` is the whole gate, and it answers only bluetoothd's
name owner:

- the device of a pairing this core started: every question, authorisation (Just Works consent,
  AuthorizeService) granted without a prompt;
- a device this core is connecting: code questions only. A device that lost its key re-pairs
  inside Connect and asks for a numeric comparison (BlueZ sends Connect's auth to the default
  agent; the bonding agent is used only for Pair). The prompt says `again: true` (the device is
  still Paired here).
- everything else is Rejected: strangers, and authorisation for untrusted devices, which mars-link
  relies on to keep phones' audio out (src/mars-link/bluetooth/CONTEXT.md).

BlueZ refuses a Just Works re-pair of a paired device before asking any agent
(`JustWorksRepairing=never`), so headphones and speakers that lost their key only ever fail
Connect with `br-connection-key-missing` / `le-connection-key-missing`. That marks the row
`forgot` while it stays paired and not connected, and the ui offers Pair Again: RemoveDevice,
then Pair once discovery finds the device unpaired at its path. BlueZ drops the old object before
RemoveDevice replies, so only an object seen after the reply counts. For 2 min it waits for the
device (pairing only while the panel shows, so closing it to reach the device is fine), and the
state carries `note`; bluetooth.cancel_pair, the adapter going off, or acting on the device by hand
stops it; not found, `error`. It is never automatic, and never matches by name: a device spoofing
the address fails Connect the same way, and a Pair this core starts accepts Just Works without
asking, so a same-named stranger (or an LE device back under a new private address) is left in
the list for the user to tap.

It discovers (SetDiscoveryFilter `DuplicateData: false`, then StartDiscovery) while `bluetooth`
is shown and the adapter is on, and stops when the panel goes.

- Pair, then Trusted, then Connect, one pairing at a time. Calling it off (prompt.cancel,
  .cancel_pair, the panel closing) sends CancelPairing.
- One prompt at a time: a question from another device while one is open is Canceled, so a
  connect asking for a code never cancels a pairing's prompt.
- Prompts `bt.confirm`, `bt.pin`, `bt.passkey` wait for prompt.answer; `bt.pin_shown` and
  `bt.passkey_shown` are only shown (BlueZ is answered at once) and go when the pairing ends.
  With the panel hidden BlueZ gets `Canceled "the panel closed"`; authorisation is granted.
- Rows carry `busy` (connecting, disconnecting, pairing, forgetting) and the words for a failure for 8 s
  (`error`); those replies are `{connected|disconnected|paired, error?}`. Power and forget
  failures answer `failed` and stand as `error` in the state for 8 s.
- The front door's `send bluetooth connect|disconnect|pair|forget NAME` finds the device by name or
  address (case-insensitive) and does what a click does.

## Sounds

`device-added` / `device-removed` when any device's Connected turns true / false, on any
adapter; the first mirror after the module starts (or after bluetoothd went away) is only the
baseline.

## Naming and order

- A device's name is its Alias, else Name, else Address, else "?" (the bar
  says "a device", `bluetooth.paired` says "Device").
- The panel reads the first powered adapter (else the first); its devices are those on that
  adapter. The bar's devices are every connected one, on any adapter.
- The other devices keep their order until the set of them changes; then they are put in path
  order and sorted nearest first by RSSI with a stable sort.
- A device's battery is a number (`battery`, as BlueZ last reported it) with the shared charge fields
  (`util/charge.rs`), `low` at Lock & Sleep's `warn_at` (idle/CONTEXT.md); the ui draws the mark
  and the percent.
- The details pages walk every paired device in path order; the rows put the connected ones
  first, so the goldens compare the pages by path.

## Products (products/, dressing.rs)

`share/mars/data/devices/` is a copy of the public mars-devices repo's `index.json` and
`art/generic/`, with `source.json` naming the commit it came from (refresh all three together).
A device's product, first match wins:

- **Advert**: one decoder per scheme reads the device's advert into the scheme's key (index.json
  `keys.<scheme>`) and whether the device is in pairing mode. A device can send more than one
  scheme; the first (Fast Pair, Samsung, Apple) whose key the catalogue lists wins, so an unlisted
  Fast Pair model never hides a listed Samsung one. See Decoders below.
- **Remembered**: `$XDG_STATE_HOME/mars/bluetooth-products.json`, address → product id, for paired
  devices recognised by their advert (a paired device stops sending the pairing advert). Entries go
  when the address is no longer paired on any adapter.
- **Name**: the longest product name (6+ letters and digits, case and punctuation ignored) inside
  the device's name; a tie between products is no match. For display only: nothing that decides
  who is paired with ever goes by name (see Pair Again above).

A pairing advert from an LE random address doesn't carry the public address audio pairs at over
BR/EDR. Its **twin** is the unpaired, named, public-address device whose name gives the same
product (or equals the advert's own name), nearest first; it takes the product, the advert's row
is hidden, and Connect on the advert's card pairs the twin. A pairing advert from a public address is the device to pair and looks for no twin
(Galaxy Buds). A device rotating its address can show two adverts at once: the strongest takes the
twin, and every advert of a product whose twin is taken, or that is paired here, is hidden. That
last rule is the only tie between paired AirPods and their status advert: they bond over BR/EDR
only, so BlueZ never resolves their LE private address and the advert stays a second device. An
unnamed advert in pairing mode with no twin is listed under the product's name; one that isn't in
pairing mode can't be paired, so it dresses a device only when that device sent a name. A name the
person gave (an Alias that isn't the address) is never replaced.

### Decoders (products/fast_pair.rs, samsung.rs, apple.rs)

Neither Samsung nor Apple documents its advert. The layouts come from open-source clients that
read their own devices, and from one capture of Galaxy Buds4 Pro in pairing mode; each rule below
says how sure it is.

The mirror shows `ManufacturerData` keyed by the company id in decimal, one entry per company:
BlueZ replaces the bytes when one report carries the id twice. Set-up Galaxy Buds send 0x0075 in
the advert and again in the scan response, so while the panel discovers (active scan) only the
scan response's 13-byte battery block is there, which has no model, and under the monitor's passive
scan only the advert. So the Samsung decoder reads the model from whichever part arrived.

- **Fast Pair**: ServiceData `0000fe2c-…` of exactly 3 bytes is the model ID, sent only in
  pairing mode. The longer form (account key filter, battery) can't be read without the owner's
  account key and is ignored. Fast Pair's own key-based pairing needs Google's anti-spoofing keys,
  so pairing is the ordinary Pair → Trust → Connect.
- **Samsung** (company 0x0075, Galaxy Buds): the key is a 16-bit id of model and colour (0x0167 =
  Buds4 Pro black), big-endian, in ServiceData `a7a473e9-…` bytes 0-1 and in a `42 09` status frame
  at bytes 12-13 (several clients agree), and in a `02 09` frame at bytes 28-29 (our capture only).
  Pairing mode is a `02 09` frame from a public address: one capture is all the evidence. Set-up
  buds send `42 09` from an address that changes every few minutes, and the service data in both
  modes. Paired buds name the same id at the end of a service UUID, `d908aab5-…-86a553dbXXXX`
  (seen on a Buds4 Pro and a Buds3 Pro here), so buds paired before, or renamed, are still known.
- **Apple** (company 0x004C, AirPods and Beats): the value is a run of `[type][length][payload]`
  records; type 0x07 with length 0x19 is proximity pairing (clones send other lengths and are
  left unread), wherever it sits in the run, but only one that starts the value counts as pairing
mode: that is all the monitor's pattern can watch. Payload byte 0 is 0x01 in a status frame, which every
  pair nearby sends while its lid is open or it is in use, whoever owns it: it names the model and
  never means pairing mode. 0x00 is read as pairing mode. That traces to one project and no
  published frame, and another reader says status frames cover pairing mode too, so it stands
  unconfirmed until AirPods are captured with the case button held. Any other first byte (0x07,
  seen from AirPods 4 on connect) isn't plaintext and is left unread. Bytes 1-2 are the model,
  little-endian, the same number as the Bluetooth product id.

Galaxy Buds send one advert per bud, each from its own address. ServiceData bytes 2-3 are the
**pair tag**: the last, then the second-last octet of the pair's Bluetooth address (one client and
our capture, where one bud's address ends with it). Unpaired devices with the same key and tag are
one product: the bud whose address the tag ends is kept, else one in pairing mode, else the
strongest. Every other is hidden, so there is one row, and a card that came for any of them pairs
the kept one.

Pictures: a product with `picture` 1 has `art/<id>/still.webp` in mars-devices, fetched once from
raw.githubusercontent.com at `source.json`'s commit into `~/.cache/mars/devices/<commit>/`
(mars-cleanup's `device-pictures` job keeps it small). Until it arrives, offline, or with the
`bluetooth-pictures` feature off, the category's generic SVG is drawn.

## Nearby card (nearby/)

The `bluetooth-nearby` module (feature `bluetooth-nearby`) registers a BlueZ
AdvertisementMonitor1 when the core may act, so BlueZ watches for pairing adverts with the panel
closed: offloaded to the controller where it supports it (MSFT/AOSP extensions), else BlueZ's own
passive scan. Its `or_patterns` are service data with the 16-bit UUID 0xFE2C, and manufacturer
data that starts the way a pairing-mode frame does: `75 00 02 09` (Samsung) and `4C 00 07 19 00`
(Apple). The company id alone would match every Samsung television and phone and every pair of
AirPods in use nearby: BlueZ keeps a device for each advert a monitor matches and signals its
changes, which would wake the core for adverts that can't bring a card. An Apple proximity record
that sits behind another record is therefore not watched; it is still decoded once the panel
discovers. BlueZ offers the monitor
manager only with `--experimental` (`root/etc/systemd/system/bluetooth.service.d/mars-nearby.conf`;
it takes effect when bluetoothd restarts). Without it the module says so once and shows nothing.
BlueZ's D-Bus policy lets any local user reach all of org.bluez already, so the flag opens no new
route.

DeviceFound (RSSI above -60 dBm for 1 s) makes a device close; DeviceLost (below -85 for 6 s) takes
it away, and an untouched card with it. While the monitor is registered, an unpaired pairing advert
the mirror shows at -60 dBm or above is close too: after a controller hardware error bluetoothd can
stop calling DeviceFound for every monitor while its device tree still shows the advert with a live
RSSI. It counts once, when the mirror first shows it so, and until DeviceLost or the object leaves:
BlueZ keeps the last RSSI on the object after the adverts stop, so the value alone must not bring a
lost device back. The mirror is usually ahead of DeviceFound (the RSSI is there from the first
advert), so only a DeviceFound still missing 5 s on is warned about, once per advert. A card comes
for a close, unpaired device whose advert is in pairing mode and names a product nobody has paired
here, unless Not Now or Close declined that product this session; a connect that fails and is left
to time out, or one that finishes, leaves it free to come again. An offered card leaves when its
advert does. Connect waits up to 8 s for the twin (the card on screen counts as the Bluetooth
surface being shown, so the bluetooth module discovers while it shows, and its pairing prompts are
answered from the card), then asks `bluetooth.pair` for the twin, else the advert itself; an advert
from a public address with no twin is paired at once. Stopping it (Not Now,
or 90 s without an answer) sends `bluetooth.cancel_pair` naming that device, so a pairing started
elsewhere goes on.
