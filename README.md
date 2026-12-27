# UnixNotis

![UnixNotis default control center](assets/images/DefaultConfig.png)

UnixNotis is a Wayland-first notification system with a D-Bus daemon, a control-center
panel, toast popups, shareable presets, and installer-managed startup.

## Documentation

Documentation lives in the GitHub Wiki (see the **Wiki** tab on the repository).

Clone the wiki locally if needed:

```sh
git clone https://github.com/locainin/UnixNotis.wiki.git
```

### Configuration and Styling

The installer creates a short, commented config. Run `noticenterctl config check` to
check it and print its location. These commands work without a running daemon or D-Bus session.

```sh
noticenterctl config example          # Print the starter in the terminal
noticenterctl config example --full   # Print the stock settings
noticenterctl config init             # Set up a new profile
noticenterctl config check            # Check edits with the runtime parser
```

The default file is `$XDG_CONFIG_HOME/unixnotis/config.toml`, falling back to
`$HOME/.config/unixnotis/config.toml`. For a separate profile, use
`noticenterctl config init --config ./profile/config.toml` and
`noticenterctl config check --config ./profile/config.toml`. Both commands prefer
`--config` over `UNIXNOTIS_CONFIG_PATH` and the default location. Add `--full` to
`init` for the expanded file. Neither form overwrites an existing file.

Only include settings that differ from the defaults. This complete example sets the
panel width to 420 logical pixels and its height to 85% of the available space.
It keeps 50 closed notifications and silences popups and sounds from one app.

```toml
[panel]
width = 420
height = 85

[panel.margin]
right = 12

[popups]
anchor = "bottom-right"
default_timeout_ms = 5000

[history]
max_entries = 50

[[rules]]
claimed_app = "Example"
no_popup = true
silent = true
```

Use the current TOML keys directly. There is no version field or automatic migration.
Remove `config_version` from existing files. For example, the clear button label is
`panel.clear_action.label`. Widget commands use explicit tables such as
`{ mode = "direct", program = "date", args = ["+%H:%M"] }`. Only use
`mode = "shell"` with a trusted `script` that needs shell syntax.

When creating `config.toml`, `config init` also installs missing stock stylesheets
and widget scripts. It leaves existing files alone. Use a different filename such
as `--config ./scratch.toml` to write just the TOML. A missing config, invalid TOML
or a warning such as an ignored key fails `config check`. Runtime adjustments such
as audio tool selection are informational.

Save `config.toml` to update the running daemon, panel and popups. Changes to
rules, sound and popup timing apply to new and replaced notifications. Live
notifications keep their actions and timers. Lowering `history.max_entries`
immediately removes the oldest archived entries. The per-sender active limit
takes effect on each sender’s next notification. The current Do Not Disturb
state survives edits. Logging and `general.dnd_default` are startup settings.

An invalid or missing file leaves the last accepted settings in use. Unknown
keys inside `[[rules]]` are errors because a misspelled filter could apply a
rule to every app. Omit all filters to intentionally match every notification.

Run `noticenterctl theme export-stock` to copy the five bundled stylesheets to a
new `stock-theme` directory beside the config. Point the corresponding `[theme]`
keys at the edited files, for example `base_css = "stock-theme/base.css"`.
Run `noticenterctl css-check` to validate the active stylesheets. It reads the same
TOML and prints configuration diagnostics to stderr, so there is no need to run
both commands to see them. Missing stylesheets and CSS errors fail this check.
Warnings alone leave the exit status at zero.

After you save a theme change, both UIs follow the new paths automatically.
The watcher tracks the active stylesheets, nested local imports and local files
referenced by `url(...)`. Each surface scans up to 64 MiB of stylesheets and tracks
up to 256 extra imports and 256 local URL targets.

For a complete example, see the [Charcoal / Lavender showcase](presets/showcase/README.md).
It includes a short [config](presets/showcase/config.toml), editable CSS, local
decorations, and a [ready-to-inspect bundle](presets/showcase.unixnotis).
Run `noticenterctl preset inspect presets/showcase.unixnotis` from the repository
root to see what it contains without changing your setup. A partial preset can
reuse stylesheets already in the destination profile. Both `preset import --dry-run`
and a real import check for missing layers before writing any files.

### Popup layouts and per-notification styling

This example puts progress beside the summary, cuts image clutter for downloads
and gives failed builds a separate CSS selector. Merge these settings into the
matching tables in `config.toml`. Each `[[rules]]` block is a separate rule.

```toml
[panel]
count_format = "{total} notifications"
filtered_count_format = "{matching} of {total}"

[widgets.volume]
id = "speakers"

[popups.layout]
rows = [["summary", "progress"], "body", "image"]

[[rules]]
category = "transfer"
style = "download"
image_placement = "hidden"
timestamp_visible = false
popup_timeout_ms = 2200

[[rules]]
summary = "build failed"
style = "build-failed"
title_lines = 2
body_lines = 6
transition = "slide_down"
transition_duration_ms = 200
```

Write a single part as a string and put parts that share a row in brackets.
For example, `rows = ["summary", "body"]` gives you a text-only banner.
Use `rows = [["image", "summary"], "body", "progress"]` to keep a small image
beside the title and give progress its own line.

Include `summary` once and place
`body`, `image` and `progress` at most once each. Omitted parts stay hidden.
Empty rows collapse when their data is missing. The progress bar reads an
integer `value` hint from 0 to 100. Identity, trust indicators, dismissal, reply
and action controls keep their own positions. With custom rows the image slot
sets the position. The `hidden` image setting still suppresses that slot.

A rule can set any of the presentation fields shown above. Later matches
override only the fields they set. Line limits are 1–12. Reduced motion takes
precedence over a rule's transition. Rule values follow the notification until
it closes or is replaced. The style also follows it into history.

**Banner time and action lifetime are independent.** `popup_timeout_ms` hides
the banner while keeping a live notification in the center. Zero disables
automatic banner hiding. A sender closing its notification or an actual
expiry still ends both. Use `expire_timeout_ms` only to change the notification's
expiry policy.

Add matching selectors to the appropriate stylesheets. A rule style applies to
both the popup and the corresponding center card.

```css
/* Append to popup.css */
.unixnotis-popup-card.unixnotis-rule-build-failed {
    border-left: 3px solid #ef798a;
}

.unixnotis-rule-download .unixnotis-popup-progress progress {
    background-color: #86cdad;
    background-image: none;
}

/* Append to panel.css */
.unixnotis-panel-card.unixnotis-rule-build-failed {
    border-left: 3px solid #ef798a;
}

/* widgets.css */
.unixnotis-widget-id-speakers {
    padding: 8px;
}
```

Use `id` on sliders, cards, toggles and stats to style one widget independently of
its position or `kind`. IDs must be unique across widgets, including disabled ones.
Widget IDs and rule styles accept 1–64 ASCII letters, digits, hyphens and underscores.
Multiple rules can share a style. The count templates accept up to 128 characters
of plain text. Save the files to see changes, then send a fresh notification to
exercise edited rules.

### Live headings and themes

The [Headland preset](presets/headland/README.md) uses an illustrated coast
that changes with local time and Do Not Disturb. To add a clock to another
theme, merge these settings into the existing panel table.

```toml
[panel]
clock = true
title = "%H:%M"
subtitle = "%A, %B %-d"
count_visible = false
fit_content = true
activity_strip = true
```

- With `clock = true`, the title and subtitle accept [Jiff strftime formats](https://docs.rs/jiff/latest/jiff/fmt/strtime/).
  The panel also supports `%+` for a full timestamp and `%v` for a short date.
  `%f` prints nine fractional digits and `%Z` shows the numeric UTC offset.
  Use `%-I:%M %p` for 12-hour time and `%%` for a percent sign. A clock refreshes
  at minute boundaries, or once per second for formats that show seconds.
  It runs only while the panel is open. Static headings stay literal by default.
- The clock adds one class to `.unixnotis-panel` based on the local hour.
  The classes are `.unixnotis-morning` from 06:00, `.unixnotis-afternoon` from
  12:00, `.unixnotis-evening` from 18:00 and `.unixnotis-night` from 22:00.
  The independent `.unixnotis-dnd` class follows the daemon's confirmed state.
- Set `actions_in_header = true` to place the buttons beside the heading.
  The default puts them on their own row. This choice is independent of panel
  width and the activity graph.
- `fit_content` lets the panel shrink with a short feed. `activity_strip` adds
  a clickable histogram above the feed. Select a bar to filter arrivals by
  time, then click it again to reset. Text search works within the selected range.
- With `fit_content = true`, `feed_min_height` reserves 148 logical pixels by
  default, capped by the available height. Relay uses 48 for a compact inbox.

### Mixed widget rows

The [Relay preset](presets/relay/README.md) uses independent rows above the
feed. Add `rows` inside the existing `[widgets]` table to try this with the
stock controls.

```toml
[widgets]
rows = [
    [{ group = "mixer", span = 2, rows = [["volume"], ["brightness"]] }, "stat.battery"],
    ["stat.cpu", { widget = "stat.ram", span = 2 }],
    ["media"],
]
```

The mixer takes two thirds of the first row. Its sliders stack vertically.
Each row divides its own width into equal columns. A plain name takes one
column. Spans must be positive and total at most 12 per row.

- Move a section with `"media"`, `"sliders"`, `"toggles"`, `"stats"` or
  `"cards"`. Move one slider with `"volume"` or `"brightness"`.
- Address individual items by their enabled, unique kind, such as
  `"toggle.wifi"`, `"stat.cpu"` or `"card.notes"`. A numeric suffix such as
  `"stat.2"` means the second configured item, counting disabled entries.
  The item at that position must be enabled.
- Place each control at most once. A whole section and one of its children
  overlap. Unplaced controls follow the custom rows in `panel.widget_order`.
  Remove `rows` or use `rows = []` to return to the normal grids.
- Nest up to three groups. Use 1 to 48 ASCII letters, digits, hyphens or
  underscores in a group name. The names `row` and `group` are reserved.
  The example creates `.unixnotis-layout-mixer`.
  All rows expose `.unixnotis-layout-row` and groups expose `.unixnotis-layout-group`.
  Use `grid_spacing` between cells and `section_spacing` between rows.
- Set `meter = true` on a stat to add a `.unixnotis-stat-meter` progress bar.
  It follows percentages such as `42%` and readings such as `8/16 GB`.
  Other text still displays with the meter hidden.

### State selectors

The panel can combine several classes. For example, to light the volume
segments only while the selected player is playing, add this to your widget CSS.

```css
.unixnotis-media-playing .unixnotis-quick-slider-volume .unixnotis-quick-slider-segment.active {
  background: #c2f869;
}
```

| Class on `.unixnotis-panel` | When it applies |
| --- | --- |
| `.unixnotis-media-playing`, `.unixnotis-media-paused` | The selected player is playing or paused. Both clear when stopped or absent. |
| `.unixnotis-panel-empty` | No active or historical notification matches the current search and time filter. |
| `.unixnotis-has-critical` | At least one matching notification is critical, including inside a collapsed group. |
| `.unixnotis-focused` | Keyboard focus is inside the panel. |
| `.unixnotis-charging`, `.unixnotis-on-battery` | An enabled `builtin:battery` stat reports charging or discharging. Full, idle, missing or conflicting directions leave both off. |

Power state updates on battery samples, including when the panel opens.
It follows the slow refresh interval and the existing backoff for stable
readings. No extra polling process is started.

### Notification layouts

For a compact list with a search box and individual cards, merge these keys into
the matching sections of your config. The panel and popups pick up edits on reload.

```toml
[panel]
widgets_collapsed = true
count_visible = false
search_visible = true
reveal_duration_ms = 120
cards_label = "Schedule"
notification_thumbnails_visible = true

[panel.notification_layout]
grouping = "flat"
row_spacing = 4
text_spacing = 3
image_spacing = 10
avatar_size = 36
thumbnail_size = 72

[widgets]
grid_spacing = 4
section_spacing = 6
slider_spacing = 8

[popups]
transition = "slide_up"
transition_duration_ms = 140
avatar_size = 32
thumbnail_size = 40
text_spacing = 1
image_spacing = 6
timestamp_visible = false
```

- **Grouping** defaults to `"collapsed"`. Use `"expanded"` to open each app's
  group initially. Both modes let you toggle individual groups. In `"flat"` mode
  each card shows its own app identity, with live notifications before history.
- **Space inside a card** is configured separately under `[popups]` and
  `[panel.notification_layout]`. Set `text_spacing` between message rows
  (default 2) and `image_spacing` between the lead visual and the message
  (default 8). Both accept 0–32 logical pixels. In popups the lead visual is
  the conversation avatar. Horizontal groups in `rows` have their own gap.
- **Space between panel cards** defaults to 8 logical pixels. Set `row_spacing` from 0 to 32.
  In grouped layouts, `stack_layers` controls how many cards peek out behind a
  collapsed group. The default is 2. Set it to 0 to hide the effect.
- **Panel images** default to 56 logical pixels. Set `avatar_size` from 16 to 96
  and `thumbnail_size` from 16 to 192 under `[panel.notification_layout]`.
  In `[panel]`, `notification_avatars_visible` defaults to true and
  `notification_thumbnails_visible` defaults to false.
- **Widget grids** use `grid_spacing` for the horizontal and vertical gaps between
  toggles, stats and cards. It defaults to 8 logical pixels and accepts 0 to 64.
  Adjust `toggle_columns`, `stat_columns` and `card_columns` independently.
- **Widget sections** use 6 pixels between sections and sliders in the default
  compact layout. Setting `density = "comfortable"` uses 8 and 10 respectively.
  Override either gap independently with `section_spacing` or `slider_spacing` from 0 to 64.
  Leave `panel.cards_label` empty to hide the card heading.
- **Polling** can be turned off separately for sliders (`widgets.refresh_interval_ms`)
  and toggles, stats and cards (`widgets.refresh_interval_slow_ms`). Set the
  interval to 0 to keep the initial read on open, watch events and calendar
  changes without periodic command runs. If a watcher exits, its widget falls
  back to polling when that interval is enabled.
- **Slider icons** can run a command on click. Set `toggle_cmd` under
  `[widgets.brightness]` or `[widgets.volume]` to choose the command.
- **Panel controls** start with quick settings and the count visible. Manual
  choices for quick settings and groups survive unrelated config edits. Closing
  the panel clears text and time filters and restores `search_visible`.
- **Motion** uses `reveal_duration_ms` for search and quick settings and
  `transition_duration_ms` for popups and inline replies. Both accept 0–5000 ms.
  Popup transitions include `"fade"` (the default), `"slide_up"`, `"slide_down"`,
  `"slide_left"`, `"slide_right"` and `"none"`. Set `reduced_motion = true` under
  `[panel]` to disable transitions in both surfaces.
- **Popup thumbnails** default to 64 logical pixels. Set `thumbnail_size` to
  16–192 in `[popups]`. Use `image_placement = "hidden"` to hide content images.
- **Popup avatars** default to 46 logical pixels. Set `avatar_size` from 16 to 96,
  or use 0 to hide the conversation avatar. App identity and warnings stay visible.

[More documentation in the wiki](https://github.com/locainin/UnixNotis/wiki)

## Features

- Freedesktop.org notification daemon with rules, sound, DND, and optional history.
- Persistent and timed DND state across daemon restarts.
- KDE-compatible inline replies in the control-center panel for live notifications that advertise reply support.
- Control-center panel with widgets, notification list, and media controls.
- Closed notifications leave the panel by default; hiding a normal popup keeps its live app actions available.
- Toast popup UI with configurable timeouts and styling.
- D-Bus inhibit API for programmatic popup suppression.
- MPRIS media integration with playback controls.
- Live reload of notification rules, sound, history limits, panel and popup settings, and CSS.
- CLI control via `noticenterctl`.
- Structured health diagnostics through `noticenterctl doctor`.
- Installer-managed startup through `systemd --user`, `dinit --user`, user runit, or user s6-rc.
- Preset export/import tooling for sharing config, theme, scripts, and assets.

## Requirements

- Wayland session.
- GTK4 + gtk4-layer-shell (pkg-config: `gtk4-layer-shell-0`).
- D-Bus session bus.
- A supported user service manager for installer-managed startup.
  - Default: `systemd --user`.
  - Alternatives: `dinit --user`, user runit, or user s6-rc.
- Rust toolchain for source builds.
- `curl` for the installer's best-effort update check.

## Quick start

![Installer CLI](assets/images/InstallerCLI.png)

Download the current release tarball from
[GitHub Releases](https://github.com/locainin/UnixNotis/releases), extract it, then run:

```sh
./unixnotis-installer
```

Release archives include the installer and the bundled runtime binaries, so they do not require a
Rust toolchain on the target system.

Source checkouts can still run the installer directly:

```sh
git clone https://github.com/locainin/UnixNotis
cd UnixNotis
cargo run --release -p unixnotis-installer
```

Non-systemd setups can choose a backend explicitly:

```sh
cargo run --release -p unixnotis-installer -- --service-manager dinit
cargo run --release -p unixnotis-installer -- --service-manager runit
cargo run --release -p unixnotis-installer -- --service-manager s6
```

The installer builds the release binaries, installs them under `$HOME/.local/bin`, writes the
default config/theme files, syncs the live Wayland session environment, and enables the selected
user service.

When launched from a downloaded release, the installer verifies the bundled binaries and then copies
them into `$HOME/.local/bin` instead of building from source. The TUI shows the installed version and
reports when a newer GitHub release is available.

Maintainers can build a local release archive using the workspace version.

```sh
pkgid="$(cargo pkgid --locked -p unixnotis-installer)"
scripts/package-release.sh "v${pkgid##*#}"
```

## Development

Start with [the shared configuration module](crates/unixnotis-core/src/config).
`schema.rs` checks keys, `io/load.rs` reads files, `runtime/` applies runtime limits,
and `template.rs` generates both starter and expanded files. The
[CLI commands](crates/noticenterctl/src/config.rs) and
[installer](crates/unixnotis-installer/src/actions/config/provision.rs) use these same defaults.
The panel and popups share [UI startup](crates/unixnotis-ui/src/startup.rs).

```sh
cargo test --workspace
cargo clippy --all-targets --all-features -- \
  -D warnings \
  -W clippy::pedantic \
  -W clippy::nursery \
  -W clippy::undocumented_unsafe_blocks \
  -W clippy::multiple_unsafe_ops_per_block \
  -W clippy::mem_forget \
  -W clippy::cast_ptr_alignment \
  -W clippy::transmute_ptr_to_ptr \
  -W clippy::fn_to_numeric_cast_any \
  -W clippy::as_pointer_underscore \
  -W clippy::lossy_float_literal
```

## Contributing

Want to help improve UnixNotis?

Please View Our [CONTRIBUTING.md](CONTRIBUTING.md) For Contribution Guidelines and Expectations.

## License

MIT. See `LICENSE`.
