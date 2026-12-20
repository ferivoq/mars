# mars-share-picker

xdg-desktop-portal-hyprland's share picker: the choice itself is asked by mars-core (`share.pick`,
INTERFACE 3.5d; modules/share/CONTEXT.md for what xdph gives and takes). Installed in
`lib/mars/libexec`; xdph is pointed at it by `xdph.conf.in` and its unit's drop-in.

- The lists come in the environment: `XDPH_WINDOW_SHARING_LIST` (`HANDLE[HC>]CLASS[HT>]TITLE[HE>]ADDRESS[HA>]`,
  ADDRESS decimal) and `XDPH_OUTPUT_SHARING_LIST` (`LENGTH:NAME:X:Y:W:H;`, the name counted in
  bytes since it may hold the separators). xdph blanks `'"$\`` and every `]` after a `>` in
  classes and titles, so the marks can't appear inside them.
- xdph reads stdout only after the picker exits, and takes the text after the first
  `[SELECTION]` up to the line's end.
- A pick not answered within 2 minutes is taken as dismissed: the helper exits, which withdraws
  core's sheet (its reply's caller is gone), and xdph is never held by a wedged core. It can't
  tell a slow person from a wedged core, so it never falls back to the stock picker then: that
  would put a second picker over a sheet still up.
