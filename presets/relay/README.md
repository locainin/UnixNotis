# Relay

![Relay with a live clock, paired sliders, battery level and CPU and memory meters](preview.png)

[Relay](../Relay.unixnotis) puts the volume and brightness controls next to
battery status. Select **Mixer** to fold the controls away. Click the speaker
to toggle mute. The segments follow changes from the slider or another app.

**Quiet** switches the panel to charcoal and lilac and silences notifications.
Right-click it for a 25-minute timer, a 90-minute timer or an overnight break.
The inbox marker turns red when the current search includes a critical alert.

The player takes a full row only when a source is available. Playback turns
the transport and volume accents green. Pause turns the volume accent amber.
With Quiet active, the volume accent stays lilac.

## Try it

Run from the repository root. The archive contains a TOML file and five GTK
stylesheets. The [config](config.toml) uses built-in CPU, memory and battery
readings. The sliders use the system audio backend and `brightnessctl`.
Inspect the commands before importing.

```sh
noticenterctl css-check --config presets/relay/config.toml
noticenterctl preset inspect presets/Relay.unixnotis
noticenterctl preset import presets/Relay.unixnotis --dry-run
```

The importer can ask for command approval in an interactive terminal.
Omitting `--dry-run` installs the preset over the active config.

## Adjust the controls

- For a desktop without a battery, remove the battery stat and its reference
  in the first row. The mixer expands to fill the row.
- For two side-by-side sliders, replace the first row with
  `["volume", "brightness"]`. Move `"stat.battery"` to the second row.
- To add an existing card or toggle, give it a unique `kind` and use
  `"card.notes"` or `"toggle.mic"` in a row. The [layout guide](../../README.md#mixed-widget-rows)
  explains how to nest controls and use column spans.
- Edit [base.css](base.css) for colors, [widgets.css](widgets.css) for the
  controls and [panel.css](panel.css) for the inbox. The [player](media.css)
  and [popup](popup.css) have their own sheets.
