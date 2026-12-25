# parts/accessory

The parts of a Bluetooth accessory's Controls page that no brand owns. An extension's page
(`ui/qml/bluetooth/CONTEXT.md`) lays out its own rows and says its own words; these are what it
builds them from, through the `Accessory*` names of `Mars.Kit`. They read a topic of one shape,
`{ROW_ID: entry}`, whose entry has `link` (`connecting`, `ready`, `needs_setup`, `failed`, `unsupported`),
`battery` and `charging` (`single`, `left`, `right`, `case`), `switches` (`{WORD: bool}`), `about`
(`[{key, name, value}]`), `ringing`, `noun` when the brand knows the word, and one key per
control the model has, each null when it has none. A control holding one pick from a list is a
choice, `{chosen: KEY | null, options: [{key, name}]}`, in every brand's entry.

- `AccessoryState` is a device's entry, the calls and the one refusal every part reads. The page
  makes it with `device` (the row it is handed), `extension` (the page's own `Extension`: the
  extension's id comes from the file that makes it, so it cannot be made here), `topicName`
  and `objectPrefix` (the start of every part's `objectName`). `noun` is the word the notice and
  the refusals say ("the earbuds"): the entry's `noun` when it has one, else the word of the
  row's `product.kind` (`Headphones`, `Neckband`, `Speaker`; `earbuds` for any other). A page
  sets it only to say one word of its own for every model. `plural` follows it (a noun ending
  in s) and decides `isNot` and `thisOne`. The calls are the base's `set`, `ring` and `retry`.
  `needs_setup` is a link the base cannot open until the accessory was paired a second way
  (the base's `set_up` verb). No page asks the person about it: while a page is open for a
  connected device whose link is `needs_setup`, the state calls `set_up` once by itself and
  the notice reads "Setting up the NOUN…". Once is per time the link turns `needs_setup`
  (`setUpAskedFor` holds the row it asked for and empties when the link moves on), so a set-up
  that failed shows the usual notice with Try Again, and Try Again (`retry`) leads back
  through `needs_setup` to one more `set_up`. A `set_up` call that is answered with a failure
  leaves the link at `needs_setup` with nothing under way, so the state then counts the device
  as `unreachable` (`setUpRefused`): the same notice and Try Again, and there `retry` asks
  `set_up` again. A brand whose devices can need it lists `set_up` in its manifest's `commands`.
  `control(key)` is a control of the entry, null until `ready`; `chosenName(choice)` is the name
  of a choice's pick, empty when nothing is picked or the choice is null.
- Every part takes the state as `accessory` and asks `accessory.change(control, value, done)`;
  `trouble(control)` is the words for the refusal of that control, `refuses(control)` whether it
  is that one. One refusal is held at a time and a new call clears it. A call refused with
  `busy` is not a refusal: another call of the same control is out and says what it says.
  A call answered `denied` (the device itself refused the write) says the device turned it
  down, in the words of `declined` below.
  A device that turns a set down after the call was answered puts `refused: {control, message}`
  in its entry (`declined`); `trouble` then says its `message`, or that the device turned it
  down. The extension clears it, not the page.
- A refusal is said where it was asked: a switch's or level's row, the list row that was
  picked (`asked` keeps which), or a line the page puts where its own control sits. The ring
  call's control is `ringControl`.
- `AccessoryLevel` is a slider row for a `{value, max}` control. It sends once, when let go
  (`settle`), never while dragging: every set is a frame to the accessory. With `value` null the
  knob sits at the high end, or at the centre when `middle` is given, and no number is shown.
  `reading` picks how the level is said beside the title: `step` (the default, "6 of 11": a
  position among the steps, for a level with no unit), `percent` ("70%", for a strength) or
  `number` (the value as it is, for a band or a tone level). With `middle` the words are the
  distance from the centre and `reading` is not looked at.
  It folds away on a `Grow` when the control is null or `showing` is false.
- `AccessoryChoices` is a checked list for a `choice` (null draws nothing), `AccessoryCycle` one
  for a control holding several keys (it refuses to untick the last `atLeast` and says so in the
  tip). Both show the pick at once through a `HeldPick` with `oneAtATime`.
- `AccessoryDiscs` is a `choice` as a row of round discs for a section's card, with the control's
  refusal on a line under them. The page passes `glyphs` (`{KEY: glyph}`) and may pass
  `otherwise`, the glyph of a key the map lacks. `shown` is the pick on show, the held one while
  a call is out, for a row that folds with the mode. It is not drawn while `choice` is null.
- `AccessorySwitches` is a `Repeater` of switch rows from `rows` (`{control, title, note}`),
  each folding in or out on its own `Grow` with its key in `switches`, so a publish never makes
  the rows anew. The sentence is a note under the row, not its sub line.
- `AccessorySection` is a heading over a card; its children are the card's rows.
- An entry with no `battery` of its own shows the row's (`device.battery`, `device.charging`): a
  controller's level comes from the kernel, not from its extension. A `wired` row counts as connected.
- `AccessoryHeader` takes `pictureSize`, `pictureRoom` (the height it keeps, less than the size when
  the picture has empty edges) and `over`, drawn on the picture once its intro has ended.
- `AccessoryHeader` is the top of every main page: the product's picture (its intro plays when the page is
  opened from the device list), `AccessoryBattery`,
  and the link's notice with Try Again when the device couldn't be reached. Each is left out
  when it has nothing to show, and the header with them.
- `AccessoryBattery` is the line of `single` (headphones and speakers: one battery, named
  "Battery"), `left`, `right` and `case` percentages under the picture; it is not drawn when
  none is known (`known`).
- `AccessoryAbout` is the About section, one row per line of the entry's `about`.
- No word of a brand is here: the page passes its titles, notes, ends, glyphs and heading words
  in. The header's and About's own words are the same for every brand.
