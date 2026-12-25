# places

The world's cities, states and countries with their time zones, for Settings > Date & Language
(the region module) and the installer's time zone page. One list, so a city found in one is found
in the other.

- `tables/*.tsv` are written by `tables/generate` from GeoNames (CC BY 4.0, credited in
  NOTICE.md and under the city search in Settings). Never edit them by hand: a former or common
  name GeoNames lacks (Bombay, Saigon) goes in `tables/other-names.toml`. `generate` fails when
  a name there belongs to no city in the list.
- A city is in the list with 100,000 people or more, or as the biggest one of a country or time
  zone that has none so big. Rows are most people first, and every search keeps that order
  within equally close matches.
- A city's zone is left out when it is the zone most people of its state use, which is what
  keeps the four tables under 250 KB in the binary.
- `Tables::read` parses the text each time it is called (a few milliseconds) and is about 1 MB
  once read. Callers keep it only while something shows it.
- A zone's `codes` are its abbreviations when `generate` ran and half a year away (so IST, and
  both CET and CEST), plus the ones people type anyway from `other-names.toml` (ET).
- A place on a map is compared in degrees, not kilometres: `city_near` answers a click on a flat
  map, where the picture's distances are what the person sees.
