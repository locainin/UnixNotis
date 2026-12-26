use crate::media::MediaInfo;

#[derive(Default)]
pub(super) struct MediaSelection {
    // The live player snapshot mirrors the latest media runtime update
    pub(super) players: Vec<MediaInfo>,
    // The card only needs one active slot at a time
    current_index: usize,
}

impl MediaSelection {
    pub(super) fn set_players(&mut self, players: Vec<MediaInfo>) {
        // Resolve the old selection while both lists are available, without cloning bus names
        self.current_index = self
            .current()
            .and_then(|old| {
                players
                    .iter()
                    .position(|player| player.bus_name == old.bus_name)
            })
            .unwrap_or(0);
        self.players = players;
    }

    pub(super) fn current(&self) -> Option<&MediaInfo> {
        // Out of range indexes simply mean there is no active player
        self.players.get(self.current_index)
    }

    pub(super) fn current_bus(&self) -> Option<String> {
        // The bus name is the stable key used to carry selection across refreshes
        self.current().map(|info| info.bus_name.clone())
    }

    pub(super) const fn next(&mut self) {
        if self.players.len() <= 1 {
            // Single-player snapshots do not need a moving cursor
            return;
        }
        // Wraparound keeps the carousel controls simple
        self.current_index = (self.current_index + 1) % self.players.len();
    }

    pub(super) const fn prev(&mut self) {
        if self.players.len() <= 1 {
            // Single-player snapshots do not need a moving cursor
            return;
        }
        if self.current_index == 0 {
            // Reverse navigation wraps to the last card
            self.current_index = self.players.len() - 1;
        } else {
            self.current_index -= 1;
        }
    }

    pub(super) const fn has_multiple(&self) -> bool {
        // The nav buttons and counter badge both key off this one check
        self.players.len() > 1
    }

    pub(super) const fn position(&self) -> (usize, usize) {
        if self.players.is_empty() {
            return (0, 0);
        }
        // The UI shows one-based positions because that reads better in the pill
        (self.current_index + 1, self.players.len())
    }
}

#[cfg(test)]
#[path = "tests/selection.rs"]
mod tests;
