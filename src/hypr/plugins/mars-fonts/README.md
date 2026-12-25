# mars-fonts

The text Hyprland draws itself (its notifications, group titles, the error bar, the launch cards of
`mars-hyprskeleton`) follows the installed fonts when they change.

Hyprland reads the list of installed fonts once and keeps it. When a font file changes later (a new
text font in Settings, a font update), that text comes out as boxes until the next login. GTK apps
have the same problem solved for them: GNOME's settings daemon watches the font folders and tells them
to read the list again. This is that part for Hyprland.

## How it works

A thread sleeps on the font and fontconfig folders (inotify). 0.3 s after the last change it reads the
list again, and the main thread puts the new list in place for all of Hyprland's text.

- cairo knows a font file by its path and keeps it open, so it would draw a file replaced under its
  own name with the old one's shapes. In the new list each file's path is therefore spelled in a way
  only that version of the file has: `/fonts//.//./a.ttf` opens the same file as `/fonts/a.ttf`.
- fontconfig keeps what it found in a folder until the folder's date changes, in whole seconds. So the
  folders inotify named are scanned again whatever their date (`font_list.cpp`, tests: `make test`).
  A reload of the plugin scans every folder again, as nothing watched them in between.
- Pango keeps its fonts per thread, and Hyprland draws some text on a worker thread. That one gets a
  job that makes it use the new list too, and the old list lives until that job has run.
- Text first drawn before the new list is in place can still be boxes. A notification is drawn again
  every frame and rights itself; the error bar, a group title or a card keeps them until its text is
  next drawn.

It hooks nothing and has no options.

## Cost

Nothing runs until a font folder changes. The new list takes about 3 MB for 1000 fonts, from the first
change on.
