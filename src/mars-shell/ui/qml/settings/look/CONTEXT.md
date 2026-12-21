# Theme

- A pick applies to the whole system at once through core's trial (`theme.try`,
  `wallpaper.try`, `wallpaper.strength`/`follow` with `try: true`); `theme.trying` is on while a
  tried choice is in effect, and the Save bar shows then. Save is `settings.save`; Cancel and
  Escape are `settings.revert`. Closing the window needs nothing: core reverts when the
  process exits. Going to another page reverts too (`SettingsApp.open`): the rest of the shell
  shows only what is saved, and another page's own trial would share the one Save bar.
- Automatic switching uses the same Save and Cancel as the other Theme choices. Day starts
  and Night starts share Night Light's half-hour menus (`ScheduleTimeRow`), including a saved
  time between half hours. Sunrise to Sunset uses Night Light's place even when its service
  is off. A manual scheme pick lasts until the next switch, which waits for any trial to end.
- Profiles lists `theme.profiles` only when opened and after saving, importing or deleting.
  A profile is a snapshot of the saved look. Trying one returns to Theme for the same
  comparison, Save and Cancel as a scheme pick. While trying, another profile can't be
  saved or tried. Export includes the picture and refers to fonts and pointer themes by
  name so the other machine can use its own installed copies. The schedule stays local.
- A scheme's `accents` replace the usual eight swatches when present. An older choice can
  still match by colour when its role has no dot of its own (Catppuccin's `accent_dim`
  and `accent_alt` are both Blue). The saved role stays intact when the UI shows that dot.
  The terminal preview uses the rendered `terminal_*` colours on each side of the comparison
  because the scheme's own ANSI colours don't include the chosen accent.
- The preview stays pinned at the top (about `previewShare` of the window) while the schemes and
  wallpapers scroll under it. It is the shell's own parts on a scene the size of this window's
  output: the wallpaper file, an editor, terminal and inbox window laid out as a desk,
  `BarFace`, and `MediaCard`, `WifiCard` or a toast `NoteCard` hung where the
  live panel hangs (centred under its bar module, as `Popover.hang`; toasts at the top corner on the logo's side, as `Toasts`).
  They read `Theme` and live topics, so they look as the shell does; the scene is disabled, so
  nothing in it reaches a module or sends a command. A card's topics are followed only while
  its panel shows in the preview.
- The compare: while a choice is tried, the "Saved" side is the same scene drawn live in the
  saved look (`SavedLook`, src/design/CONTEXT.md) from `theme.saved` and `wallpaper.saved`, same
  View, Panel and camera, so both sides line up through every reframing. Its engine lives only
  while the preview is on screen (another page drops it; ~60 MB while drawn). A try is sent at once.
- The desk's windows tile as Hyprland would: gaps and border from `hyprGapsIn`, `hyprGapsOut`,
  `hyprBorder`, `hyprRounding`. The gaps follow the `windows` topic's `spacing` (Hyprland's own
  values, so Settings > Windows reaches the preview); the other two are looknfeel.lua's values.
- Layout: the preview sits flush with the column's left edge with the title and the View and
  Panel lists beside it; when the window is too narrow for two lists beside it, the title, the
  switches and then the preview stack, still on the column's left edge. Each of View and Panel is
  one `ListOrSegmented`: a list beside the preview, a `Segmented` strip when stacked. The title is the page's own (`title`, `glyph` from the section list), drawn by
  the preview section since the page is `titled: false`.
- Wallpaper rows live in a ListModel that each page is appended to (cleared on a tab or
  collection change); a JS array model would remake every tile per page, which stalled the
  coast and made it leap. A row holds the picture's URL and row; its tile reads the thumbnail
  from the grid's `CoreReplies` by URL, so a reply rebinds tiles and never remakes a row. Thumbnails are
  `wallpaper.thumb` files (sent only the picture's URL; core finds its sha and decides where
  the thumbnail comes from), asked for by each
  tile's `AskWhenNear` once it comes within
  `wallpaperSeenAhead` of view (design/calls/CONTEXT.md: retries, reconnect, a lost file);
  the page asks for more through ScrollBox's `reach`/`endReached`. A catalog lost to
  `disconnected` is not shown as an error, and on reconnect the catalogs are fetched again.
  Core deletes a thumbnail unused for 7 days, or the least recently used past 10 MB, while
  Settings keeps its path: that is the lost file a tile asks for once more.
- The tabs are Made for <scheme>, Favourites, Recoloured, Your pictures, each only where it
  applies. Until the user picks a tab, the page opens on the tab holding the picture in effect,
  checked in this order: the scheme's Default shown, or no picture picked → Made for; a `file:`
  origin → Your pictures; a picture made for the scheme (a favourite row's `made_for`, else found
  in the scheme's catalogs, which are fetched for this whatever the tab; while they load, Made
  for) → Made for; a favourite of the scheme → Favourites; any other → Recoloured. In that tab
  the picture in effect is the first tile (before Default, unless Default is it): a reordering of
  the list, nothing fetched. Both are held from the user's first act in the section (a pick, a
  tab, a heart, a file), so a pick never moves a tile or the tab; another scheme lets go of the
  hold and of a picked tab, unless it is Your pictures, so the page follows the new picture.
- Wallpaper effects (the first row, its value what is on) opens a subpage (`WallpaperEffectsPage`):
  a preview of the bare desktop (`PreviewScreen` with `windows: false`: wallpaper, bar, and the
  dock while `dock.shown`, its slab drawn with input off) beside the controls (above them when the window is too narrow for
  `Tokens.effectsControlsLeast`), Darken and Blur sliders 0..100 marked Off and Strong (`wallpaper.effects`, sent once a
  slider rests, saved at once, not tried; the preview follows the drag) and Parallax, which is
  the Depth effects feature (`activity.feature {id: "depth"}`; on unless `depth.model` is `off`).
- Your pictures are core's kept copies (`wallpaper.yours`, newest first): an Add picture tile
  (the portal's chooser or a drop, then the editor), then one tile per copy, recoloured as
  `recolours.other` says at the picture's own `strength`, with × on hover or focus, and beside it,
  while `recolours.other` is on, a tune mark (or the Menu key) that opens the editor for that
  picture at its strength, or Delete (`wallpaper.yours_remove`, one call
  per picture at a time through the page's `run`; core answers one already gone as done). A tap tries it by `path`, which
  core reuses without a new copy and moves to the front of `yours`. No heart: a favourite is a URL.
  The tiles are rows of a ListModel changed by path, not refilled: while the section is held
  their order stays (a new copy enters first), so a pick or a removal moves no other tile; let go,
  they take core's order. A tile decodes its file only while the tab is shown, once it has come
  within `wallpaperSeenAhead` of view (`NearView`).
- The scheme's default wallpaper is the "Default" tile, first under "Made for" (the tab shows
  for a scheme that ships one even with no collections). It reads the `wallpaper` topic's
  `shipped` (drawn only when its `scheme` is the page's), its thumbnail is `wallpaper.thumb
  {scheme}`, and a pick sends `wallpaper.try {shipped: true}`; selected is `shipped.shown`, or
  the picture in effect having its `origin` (the collection's copy, picked elsewhere). The
  collection's copy of it is left out of this tab, so the picture shows once. It is
  its own tile before the Repeater, not a row, so a topic change never refills the grid. No heart:
  a favourite is a URL.
- Favourites are kept by core per scheme as picture URLs only. A toggle shows at once and is
  undone if core refuses; core publishes the list before it replies, so the reply ends the
  override either way.
- A catalog tile's download mark, left of the heart on hover, sends `wallpaper.save {url}`: a
  spinner while core saves, a check once it has (taps then do nothing), for as long as the
  page lives.
- What is made for which scheme, and whether a pick is recoloured, are core's: each picture row
  carries `origin` and `made_for`, a tile shows recoloured as the `wallpaper` topic's
  `recolours` says for its kind, and a pick sends only the picture (core decides the recolour).
  The colours the preview and the tiles are recoloured to are the `theme` topic's `palette`.
- Every failed call shows its message in one line pinned under the preview, so it is in view
  wherever the pick was made; a core without a command answers `unknown`, which shows too.
- There is no current-wallpaper card: the preview shows it. Follow stays as saved.
  Strength is the placed picture's: only the Your pictures editor has a slider, and a tile or a scheme
  pick sends none, so core places a web picture at its default and one of yours at its own. That
  default is the `wallpaper` topic's `default_strength`: web tiles draw at it, and a new picture's
  slider starts at it.
