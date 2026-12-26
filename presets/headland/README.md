# Headland

[Headland](../Headland.unixnotis) puts a clock over an illustrated coast. The sky
follows local time. **Quiet** turns on Do Not Disturb and lights the beacon.
Right-click it for a 25-minute or 90-minute focus session, or press Shift+F10
with the button focused. **Controls** folds the system readings and media player.

The panel grows with the feed. Each notification has its own row. Click a bar
in **Arrivals** to filter by time, then use **Search** to narrow the results.
Click the bar again or choose **All times** to reset the time filter.

## Try it

Run these checks at the repository root with the current UnixNotis build.
The first two read the editable source. The last two review the packaged preset.

```sh
noticenterctl config check --config presets/headland/config.toml
noticenterctl css-check --config presets/headland/config.toml
noticenterctl preset inspect presets/Headland.unixnotis
noticenterctl preset import presets/Headland.unixnotis --dry-run
```

After reviewing the changes, omit `--dry-run` to replace the active configuration.
The importer reviews command references, including the built-in system readings
and the defaults for disabled sliders. The bundle contains no scripts.

## Make it yours

- In [config.toml](config.toml), try `title = "%-I:%M %p"` for a 12-hour clock
  or `subtitle = "%a · %d %b"` for a short date. Use `%%` for a literal percent.
- Edit [panel.css](panel.css) to adjust the backgrounds. The same transparent
  [coast](assets/coast.svg) sits over each sky. At night a separate
  [beam](assets/beam.svg) shines across the water. Preset import converts
  referenced SVGs into validated PNGs. Use the source files here to edit the art.
- Change the palette in [base.css](base.css). The [media](media.css),
  [widget](widgets.css), and [popup](popup.css) sheets share those colors.
- Remove the battery entry in `widgets.stats` and set `stat_columns = 2`
  for a desktop without a battery.
