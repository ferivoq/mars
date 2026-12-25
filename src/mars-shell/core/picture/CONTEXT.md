# mars-picture

Decodes, resizes and encodes stills for core's picture children (`mars-recolour`,
`mars-depth`) and the thumbnail job (`mars-wallpaper-thumbs`). Every picture comes from the web
or a wallpaper folder, so none of it is trusted.

## Orientation

A phone saves a photo as its sensor saw it and notes in EXIF how to turn it. `Picture::decoded`
leaves it as stored, because the wallpaper, its depth map and its thumbnail are all shown
unturned and have to line up. Whoever saves a copy for people to look at turns it
(`Orientation::of`, `Picture::turned`): the copy has no EXIF left to say so.

## Pixel cap

A few hundred bytes of PNG or JPEG can describe a picture of tens of gigabytes: the PNG decoder
sizes its output from IHDR alone (its `Limits` cover only line buffers), and zune-jpeg allows
65535×65535. `Picture::decoded` reads the header first (PNG's IHDR through `read_info`, JPEG's
SOF through `decode_headers`) and refuses more than `MOST_PIXELS` (16384×8192, about 134 MP)
with `TooManyPixels` before allocating anything. That fits a 16K wallpaper (15360×8640) and a
16K×8K panorama, and keeps the thumbnail job's eight decodes at once to a few GB.
