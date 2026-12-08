use crate::models::{PlayMode, SongRecord};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct QueueState {
    pub records: Vec<SongRecord>,
    pub current: Option<usize>,
    pub mode: PlayMode,
    pub source: String,
    shuffle_order: Vec<usize>,
    shuffle_pos: usize,
}

impl QueueState {
    pub fn new() -> Self {
        Self {
            records: Vec::new(),
            current: None,
            mode: PlayMode::Shuffle,
            source: String::new(),
            shuffle_order: Vec::new(),
            shuffle_pos: 0,
        }
    }

    pub fn replace(
        &mut self,
        records: Vec<SongRecord>,
        start_index: usize,
        mode: PlayMode,
        source: String,
    ) {
        self.records = records;
        self.current = if self.records.is_empty() {
            None
        } else {
            Some(start_index.min(self.records.len() - 1))
        };
        self.mode = mode;
        self.source = source;
        self.rebuild_shuffle(true);
    }

    pub fn append(&mut self, records: Vec<SongRecord>, start_id: i64, source: String) {
        let mut known: HashSet<i64> = self.records.iter().map(|record| record.id).collect();
        for record in records {
            if known.insert(record.id) {
                self.records.push(record);
            }
        }
        self.source = source;
        if self.records.is_empty() {
            self.current = None;
            return;
        }
        self.current = Some(
            self.records
                .iter()
                .position(|record| record.id == start_id)
                .unwrap_or(0),
        );
        self.rebuild_shuffle(true);
    }

    pub fn clear(&mut self) {
        self.records.clear();
        self.current = None;
        self.shuffle_order.clear();
        self.shuffle_pos = 0;
        self.source.clear();
    }

    pub fn set_mode(&mut self, mode: PlayMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.rebuild_shuffle(true);
    }

    pub fn current_record(&self) -> Option<&SongRecord> {
        self.current.and_then(|index| self.records.get(index))
    }

    pub fn next_manual(&mut self) -> Option<usize> {
        if self.records.is_empty() {
            self.current = None;
            return None;
        }
        if self.mode == PlayMode::Shuffle {
            if self.shuffle_order.len() != self.records.len() {
                self.rebuild_shuffle(true);
            }
            if self.shuffle_order.is_empty() {
                return None;
            }
            if self.shuffle_pos + 1 < self.shuffle_order.len() {
                self.shuffle_pos += 1;
            } else {
                self.rebuild_shuffle(false);
                self.shuffle_pos = 0;
            }
            self.current = self.shuffle_order.get(self.shuffle_pos).copied();
            return self.current;
        }
        let next = match self.current {
            Some(current) => (current + 1) % self.records.len(),
            None => 0,
        };
        self.current = Some(next);
        Some(next)
    }

    pub fn previous_manual(&mut self) -> Option<usize> {
        if self.records.is_empty() {
            self.current = None;
            return None;
        }
        if self.mode == PlayMode::Shuffle {
            if self.shuffle_order.len() != self.records.len() {
                self.rebuild_shuffle(true);
            }
            if self.shuffle_order.is_empty() {
                return None;
            }
            if self.shuffle_pos > 0 {
                self.shuffle_pos -= 1;
            } else {
                self.shuffle_pos = self.shuffle_order.len() - 1;
            }
            self.current = self.shuffle_order.get(self.shuffle_pos).copied();
            return self.current;
        }
        let previous = match self.current {
            Some(0) | None => self.records.len() - 1,
            Some(current) => current - 1,
        };
        self.current = Some(previous);
        Some(previous)
    }

    pub fn completion_next(&mut self) -> Option<usize> {
        if self.mode == PlayMode::Single {
            return self.current;
        }
        self.next_manual()
    }

    /// What [`completion_next`](Self::completion_next) would select, without
    /// mutating the queue. Used to preload the next track for gapless playback.
    pub fn peek_completion_next(&self) -> Option<usize> {
        if self.records.is_empty() {
            return None;
        }
        if self.mode == PlayMode::Single {
            return self.current;
        }
        if self.mode == PlayMode::Shuffle {
            if self.shuffle_order.len() != self.records.len() || self.shuffle_order.is_empty() {
                return None;
            }
            let position = if self.shuffle_pos + 1 < self.shuffle_order.len() {
                self.shuffle_pos + 1
            } else {
                0
            };
            return self.shuffle_order.get(position).copied();
        }
        Some(match self.current {
            Some(current) => (current + 1) % self.records.len(),
            None => 0,
        })
    }

    /// Move the queue cursor to `index`, keeping the shuffle cursor coherent
    /// when the index was chosen by a previous `peek_completion_next` call.
    pub fn commit_index(&mut self, index: usize) {
        if index >= self.records.len() {
            return;
        }
        if self.mode == PlayMode::Shuffle {
            if let Some(position) = self.shuffle_order.iter().position(|value| *value == index) {
                if position > self.shuffle_pos {
                    self.shuffle_pos = position;
                } else {
                    // The previous order wrapped; start a fresh shuffle and
                    // rotate it so the preloaded track remains the one that
                    // actually started playing.
                    let mut order: Vec<usize> = (0..self.records.len()).collect();
                    order = shuffled(order);
                    if let Some(position) = order.iter().position(|value| *value == index) {
                        order.rotate_left(position);
                    }
                    self.shuffle_order = order;
                    self.shuffle_pos = 0;
                }
                self.current = Some(index);
                return;
            }
            self.rebuild_shuffle(true);
        }
        self.current = Some(index);
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.records.len() {
            return false;
        }
        let was_current = self.current == Some(index);
        self.records.remove(index);
        if self.records.is_empty() {
            self.current = None;
            self.shuffle_order.clear();
            self.shuffle_pos = 0;
            return true;
        }
        self.current = match self.current {
            Some(current) if current > index => Some(current - 1),
            Some(_current) if was_current => Some(index.min(self.records.len() - 1)),
            other => other,
        };
        self.rebuild_shuffle(true);
        true
    }

    fn rebuild_shuffle(&mut self, pin_current: bool) {
        self.shuffle_order = (0..self.records.len()).collect();
        let order = std::mem::take(&mut self.shuffle_order);
        self.shuffle_order = shuffled(order);
        if pin_current {
            if let Some(current) = self.current {
                if let Some(position) = self
                    .shuffle_order
                    .iter()
                    .position(|value| *value == current)
                {
                    self.shuffle_order.swap(0, position);
                }
            }
        }
        self.shuffle_pos = 0;
    }
}

fn shuffled(mut values: Vec<usize>) -> Vec<usize> {
    if values.len() < 2 {
        return values;
    }
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    for index in (1..values.len()).rev() {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let swap_with = (seed as usize) % (index + 1);
        values.swap(index, swap_with);
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: i64) -> SongRecord {
        SongRecord {
            id,
            uri: format!("song-{id}.mp3"),
            title: format!("Song {id}"),
            artist: "Artist".to_string(),
            album: String::new(),
            duration_ms: 1000,
            favorite: false,
            play_count: 0,
        }
    }

    #[test]
    fn sequence_wraps() {
        let mut queue = QueueState::new();
        queue.replace(
            vec![record(1), record(2)],
            0,
            PlayMode::Sequence,
            "test".into(),
        );
        assert_eq!(queue.completion_next(), Some(1));
        assert_eq!(queue.completion_next(), Some(0));
        assert_eq!(queue.previous_manual(), Some(1));
    }

    #[test]
    fn single_loop_repeats_current() {
        let mut queue = QueueState::new();
        queue.replace(
            vec![record(1), record(2)],
            1,
            PlayMode::Single,
            "test".into(),
        );
        assert_eq!(queue.completion_next(), Some(1));
        assert_eq!(queue.current, Some(1));
    }

    #[test]
    fn append_deduplicates_and_keeps_start() {
        let mut queue = QueueState::new();
        queue.replace(vec![record(1)], 0, PlayMode::Sequence, "first".into());
        queue.append(vec![record(1), record(2), record(3)], 2, "second".into());
        assert_eq!(queue.records.len(), 3);
        assert_eq!(queue.current, Some(1));
        assert_eq!(queue.source, "second");
    }

    #[test]
    fn removing_before_current_keeps_current_song() {
        let mut queue = QueueState::new();
        queue.replace(
            vec![record(1), record(2), record(3)],
            1,
            PlayMode::Sequence,
            "test".into(),
        );
        assert!(queue.remove(0));
        assert_eq!(queue.current, Some(0));
        assert_eq!(queue.current_record().map(|record| record.id), Some(2));
    }

    #[test]
    fn peek_does_not_advance_the_queue() {
        let mut queue = QueueState::new();
        queue.replace(
            vec![record(1), record(2), record(3)],
            0,
            PlayMode::Sequence,
            "test".into(),
        );
        assert_eq!(queue.peek_completion_next(), Some(1));
        assert_eq!(queue.current, Some(0));
        queue.commit_index(1);
        assert_eq!(queue.current, Some(1));
        assert_eq!(queue.peek_completion_next(), Some(2));
    }

    #[test]
    fn gapless_commit_matches_peek_in_shuffle() {
        let mut queue = QueueState::new();
        queue.replace(
            vec![record(1), record(2), record(3), record(4)],
            0,
            PlayMode::Shuffle,
            "test".into(),
        );
        let next = queue.peek_completion_next().expect("peek");
        queue.commit_index(next);
        assert_eq!(queue.current, Some(next));
        assert_eq!(
            queue.current_record().map(|record| record.id),
            Some(next as i64 + 1)
        );
    }
}
