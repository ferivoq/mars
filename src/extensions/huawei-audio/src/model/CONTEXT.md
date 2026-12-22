# What each model is offered

`model.rs` holds one `Features` per product: the noun ("earbuds", "headphones" or "neckband"),
the noise levels (or no noise control), the equaliser preset names (or no equaliser), the
gestures with their sides, the switches, the quiet time before the first write (one model has
one), and whether it has one battery ("One battery", below).
`Features::reads` turns that into what is asked. The model is told from the row's `product.id`,
a mars-devices id; nothing is asked of the device to tell it. Every product has battery and
about, so no product is `unsupported`: only a device without the service is. Sources and short
names (OFB, GB, OMA) are in `../../CONTEXT.md`.

A control also shows only once the device answers its read, and a gesture or preset list holds
only what the device says it offers (`../earbuds/CONTEXT.md`). So a row here is an upper bound.

The bytes of a control need two sources or a capture (`../../CONTEXT.md`); which model has it
comes from the driver OFB runs for it, with its device page's ticks (`docs/devices/`) where it
has a page. A model has controls only when OFB's name map (`DEVICE_TO_DRIVER_MAP` in
`openfreebuds/driver/constants.py`) gives it a driver
(`openfreebuds/driver/huawei/driver/per_model/`) with the handler for that control. A GB
coordinator (`devices/huawei/{freebudspro,freebuds5i,freebuds6,freeclip,freearc}`) is a second
source for a model OFB drives and is not enough alone.

Four models in the table have no driver file of their own. OFB's name map gives three of them
another model's: FreeBuds Pro 4 and FreeClip run the Pro 3 driver (`buds_pro_3.py`) and have
device pages; HONOR Earbuds 2 Lite runs the 4i driver (`buds_4i.py`) and has no page. FreeBuds
6 is in neither the folder nor the map, so it has battery and about only.

Short forms: Q sound quality, L low latency, P auto pause; 2x double tap, 3x triple tap, H press
and hold, C noise cycle, S swipe; "L only" means the device keeps that gesture for one side.

| Product id | Noise levels | Equaliser | Gestures | Switches | Backed by |
|---|---|---|---|---|---|
| `huawei-freebuds-5i` | 4 | 1, 2, 3, 9 | 2x, 3x, H, C, S | L, Q, P | OFB page `..5i.md`, driver `buds_5i.py`; GB coordinator |
| `huawei-freebuds-6i` | 4 | 1, 2, 3, 9 | 2x, 3x, H, C, S | L, Q, P | OFB page `..6i.md` |
| `huawei-freebuds-7i` | 4, voices | 1, 2, 3, 9 | 2x, 3x, H, C, S | L, Q, P | OFB page `..7i.md`, 7i captures |
| `huawei-freebuds-se-4-anc` | 4, voices | 1, 2, 3, 9 | 2x, 3x, H, C | L | OFB driver `buds_se_4.py`, SE 4 captures; OFB removed auto pause (CHANGELOG, #172) |
| `huawei-freebuds-pro-5` | 4, voices | none | H, C, S | L, Q, P | OFB page `..Pro_5.md`, driver `buds_pro_5.py` |
| `huawei-freebuds-pro-4` | 3 (no dynamic) | 5, 9 named | 2x, H, C, S | L | OFB name map: the Pro 3 driver `buds_pro_3.py`; page `..Pro_4.md`: what it ticks without a warning |
| `huawei-freeclip` | no noise control | 5, 9 named | 2x, S | L, Q, P | OFB name map: the Pro 3 driver; page `..FreeClip.md` (open ear) |
| `huawei-freeclip-2` | no noise control | 1, 2, 3, 9 | 2x, 3x, H (L only), S | L, Q, P | OFB page and driver `free_clip_2.py`; GB coordinator |
| `huawei-freebuds-4i` | modes only | none | 2x, H (L only), C (L only) | P | OFB page `..4i.md`, driver `buds_4i.py` |
| `huawei-freebuds-se-2` | no noise control | 1, 2, 3, 9 | 2x, 3x | L | OFB page `..SE_2.md`; OMA captures for battery |
| `huawei-freebuds-se` | no noise control | none | 2x | none | OFB page `..SE.md` |
| `huawei-freelace-pro-2` | 4, voices | none | H (L only), C (L only) | L, Q | OFB page `..FreeLace_Pro_2.md`, driver `lace_pro_2.py`; a neckband with one battery |
| `honor-earbuds-s2` | 3 | none | none | none | OFB page `HONOR_Earbuds_S2.md`: the device answers no gesture or auto pause command |
| `huawei-freebuds-pro` | modes only | none | none | none | OFB driver `buds_pro.py`, GB coordinator |
| `honor-earbuds-2-lite` | modes only | none | none | none | OFB name map: the 4i driver `buds_4i.py` (its noise handler); no device page |
| `huawei-freebuds-7` | no noise control | none | none | Q | OFB page `..7.md`: only the sound quality frame is verified on hardware |
| `huawei-freebuds-studio` | no noise control | none | none | none | headphones with one battery; OFB driver `buds_studio.py`, page marks everything untested |
| `huawei-freelace-pro` | no noise control | none | none | none | a neckband; OFB driver `lace_pro.py`; battery and about after a quiet time, see below |
| anything else | no noise control | none | none | none | battery and about |

"3" levels are cozy, general, ultra; "4" adds dynamic; "voices" adds the awareness choice
between normal and boost voices; "modes only" is off, noise canceling and awareness.

## Battery and about only

These ids, and any other the table does not name, including an empty id:

- `huawei-freebuds-pro-2`, `huawei-freebuds-pro-3`: OFB has a driver and marks every feature
  untested.
- `huawei-freebuds-4`, `huawei-freebuds-5`, `huawei-freebuds-3i`: no source.
- `huawei-freebuds-6`: OFB has no driver and no name for it. A GB coordinator lists noise
  modes, sound quality and auto pause; one source that names no OFB driver is not enough.
- `huawei-freebuds-3`: OFB ticks double tap, but its codes differ (3 switches noise control, 4
  is next, `buds_3.py`) and the test frames are built, not captured.
- `huawei-freearc`: GB lists it with no capability.
- `huawei-freebuds-se-3`: OMA's captures cover battery only.
- `honor-earbuds-x10-pro`: OFB's noise handler for it is its own, and its gestures and
  equaliser go over the property service; one source.

Their reads of battery and about are the same everywhere (`01 08`, `01 07`). That they answer
them on a model no source names is an assumption; a device that neither answers the battery
read nor pushes its battery loses the link after 3 s and ends as `failed` after the retries
(`../earbuds/CONTEXT.md`, "Asking").

## One battery

OFB builds its battery handler with `w_tws=False` for FreeLace Pro 2 (`lace_pro_2.py`) and
FreeBuds Studio (`buds_studio.py`): tag 2 of the battery frame is never read there, only the
overall figure in tag 1 (`handler/battery.py:25-30`). So `single_battery` is set for
`huawei-freelace-pro-2` and `huawei-freebuds-studio`, and their entry has `battery.single`
alone whatever else the frame holds. Every other model reads tag 2 when it has three bytes and
falls back to tag 1; that includes the FreeLace Pro, whose OFB driver keeps the default.

## Nouns

"headphones" for the Studio, "neckband" for FreeLace Pro and FreeLace Pro 2, "earbuds" for
the rest. The page's sentences follow it (`../../CONTEXT.md`, "The page").

## FreeLace Pro

OFB waits 2 s after its socket connects before it sends anything, "to prevent device hang"
(`_spp_connect_delay` in `per_model/lace_pro.py`). So `huawei-freelace-pro` has a quiet time of
2 s: nothing is asked and every set is refused as not ready until it is over
(`../earbuds/CONTEXT.md`, "Asking").

The quiet time is counted from the moment the base follows a socket (`followed`), for every
socket: the first, one after a retry, and a second one that replaces it.

It is offered battery and about only. OFB's device page also ticks noise control (three levels,
`w_cancel_lvl`), a power button action and one press and hold for both sides, with no capture
and no second source; a write to a model known to hang waits for a device to try it on.

## Ids mars-devices lacks

The code knows these ids before mars-devices' `devices.csv` has them: `huawei-freebuds-7`,
`huawei-freebuds-7i`, `huawei-freebuds-pro-5`, `huawei-freebuds-se-3`,
`huawei-freebuds-se-4-anc`, `huawei-freeclip-2`, `huawei-freelace-pro-2`, `honor-earbuds-s2`,
`honor-earbuds-x10-pro`. A row reaches this program only when core gives it `huawei-audio` as
its `product.extension`, which `devices.csv` decides.

## Not in the table

- FreeBuds 7: OFB's driver offers four noise levels and its page says three, with no capture, so
  it has no noise control; its equaliser, gestures and other switches await hardware
  verification.
- FreeBuds Pro 5: double tap is one setting for both buds, sent with no acknowledgement (OFB
  `handler/multi_tap.py:111-121`), so it has no double tap. Triple tap is left out too.
- FreeBuds Pro 4: OFB's page marks dynamic canceling untested, and reports that auto pause and
  sound quality misbehaved under Windows.
