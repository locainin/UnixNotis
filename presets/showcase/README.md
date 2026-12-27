# Charcoal / Lavender showcase

The [portable bundle](../showcase.unixnotis) pairs a right-hand panel with
top-left popups. Both use charcoal backgrounds, lavender and rose accents,
and warm colors for critical notifications. The panel keeps search visible
and shows media controls when a player is available.

The [config](config.toml) sets `history.max_entries = 0`. A popup timing out
leaves its notification in the panel. Dismissal, withdrawal by the app, or
an explicit expiration removes it. The rule for app names containing
`Showcase ·` sends demo messages directly to the panel.

## Customize

- Edit `palette.css` for the shell, notification, popup, text, and accent colors
- Edit `showcase-panel.css` for panel spacing, typography, and empty-state styling
- Edit `showcase-popup.css` for popup spacing, decoration artwork, and card styling
- Edit `config.toml` for placement, section order, labels, metadata, media layout,
  and the reserved `theme.notification_decoration` heights
- Replace `assets/cat-ears.svg` or `assets/cat-whiskers.svg` with your own SVGs.
  Keep those filenames so the build script and both stylesheets pick them up.

Set `top_height` and `bottom_height` under `[theme.notification_decoration]` to
reserve space for the artwork. The CSS controls the size and position inside
each slot. Set a height to zero to hide that decoration.

The preset replaces the active configuration. Omitted fields use stock defaults.
For a smaller edit, copy only the settings you want into your current config.
For example, `[panel.notification_layout]` places images above the message, while
`[popups]` limits the visible action buttons to one and puts the rest in the
overflow menu.

## Build and apply

The build script combines the files here with the stock styles and night-light
helpers. Run these commands at the repository root with a fresh output path.
The script refuses to overwrite an existing bundle.

```sh
cargo build --release --locked -p noticenterctl
ctl=target/release/noticenterctl
NOTICENTERCTL="$ctl" bash scripts/build-showcase.sh showcase-custom.unixnotis
"$ctl" preset inspect showcase-custom.unixnotis
"$ctl" preset import showcase-custom.unixnotis --dry-run --allow-exec
```

The stock widget commands and helpers require `--allow-exec`. Review the bundle
before granting that permission to a modified copy. The dry run leaves your
files untouched.

To keep a copy of your current setup and apply the new one, run the following
in the same shell. Import backs up replaced files and reloads the running
surfaces.

```sh
"$ctl" preset export before-showcase.unixnotis
"$ctl" preset import showcase-custom.unixnotis --allow-exec
"$ctl" open-panel
```

Restore that copy with `"$ctl" preset import before-showcase.unixnotis --allow-exec`.

Notification contents and running application state are not part of a theme preset.
