# TODO

Known issues and follow-ups not yet scheduled. Product and scope decisions go in
[docs/decisions.md](docs/decisions.md).

## Raw input

- **Uncompressed NEFs from Z-series mirrorless cameras don't open: fixed upstream, bump
  `lightcraft-raw`.** Found 2026-12-14 with the Z 7 samples on raw.pixls.us
  (`1-Nikon-Z7-RAW-14bit-uncompressed-L.NEF`, `4-Nikon-Z7-RAW-12bit-uncompressed-L.NEF`).
  Z bodies tag uncompressed, row-padded packed data with the Nikon *compressed* code (TIFF
  compression 34713) and no linearization table (maker note `0x96`); our pinned
  `lightcraft-raw` (rev `d999e38`, reviewed 2026-10-20) refuses them. LightCraft fixed
  this in PR #671 ("decode table-less Nikon 34713 NEFs stored as packed 12/14-bit data",
  merged 2026-10-22, commit `758f2e2f`, released in v0.12.0; tested on Z 6, Z 6II, Z 7,
  Z 7II, Z fc, D850 and others); see their issue #769. No new issue needed.
  - Bump the four `lightcraft-*` revs in `Cargo.toml` to a release at or after v0.12.0
    (v0.23.0 is current), re-run the raw tests, and re-check every NEF variant in the
    README table, including the Z f lossless files (the rev bump also brings two months
    of other decoder changes; check renders of the built-in styles).
  - Then remove the Z-uncompressed hint in `fd_raw::unsupported_hint`, update the README
    table, and add a regression test with a Z uncompressed sample.
  - Also open upstream: #3865 "Nikon Z7 II NEF RAW files looks solarized"; worth checking
    after the bump if a Z 7II sample is available.

- **Nikon High Efficiency (HE / HE★) NEFs** are refused: a JPEG XS-based codec with no
  public specification. Known gap; revisit if a specification or clean-room description
  appears.

- Uncompressed 12-bit DSLR files, and Z 6 / Z 8 / Z 9 / Z f lossy files, were not tested.
  The D850 14-bit uncompressed and Z 7 lossy files were.

## Pictorial process

- **Pictorial research: record full sources.** `docs/research/pictorialist-presets.md`
  cites the supplied research by site only (ub.uni-heidelberg.de, gutenberg, chestofbooks,
  nga, …). Record each URL and retrieval date, check each claim against it, and source the
  facts still tagged [unsourced] (Käsebier, White, Kühn, Emerson, *The Pond—Moonlight*).

- **Pictorial: local hand work.** The research describes most manipulation as local, by
  area: a sky or wall lightened in gum, glycerine brought out on chosen areas, bromoil's
  sketch technique. The workings place marks by tone and paper only. Doing it by area
  needs a mask or brush tool in the app (design 0005 §5).

- **Pictorial: also not modelled** (design 0005 §5): gum redevelopment after drying,
  local second coats, soft-focus aperture and diffusion positions, hand-worked negatives
  (pencil and dye defining forms, retouched skies), Demachy's running combined with
  brushing in one print.
