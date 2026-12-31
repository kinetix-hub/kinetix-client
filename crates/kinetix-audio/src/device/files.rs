// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The short sounds are kept in the memory for a while, because they come again and again.

use std::collections::VecDeque;
use std::sync::Arc;

use kinetix_assets::Sounds;

use super::ogg::{Ogg, Sample};

/// Of all of them, in bytes.
const MOST_KEPT: usize = 16 * 1024 * 1024;
/// A sound that is longer than this, in samples, is read while it plays, whatever the list says.
const LONGEST: usize = 48_000 * 15;

pub struct Short {
    pub samples: Box<[Sample]>,
    pub rate: u32,
}

impl Short {
    fn size(&self) -> usize {
        size_of_val(&*self.samples)
    }
}

pub enum Source {
    Short(Arc<Short>),
    Long(Ogg),
}

/// The last used are at the end.
#[derive(Default)]
pub struct Files {
    kept: VecDeque<(u32, Arc<Short>)>,
}

impl Files {
    pub fn open(&mut self, sounds: &Sounds, id: u32) -> Result<Source, String> {
        if let Some(at) = self.kept.iter().position(|(kept, _)| *kept == id)
            && let Some(kept) = self.kept.remove(at)
        {
            let short = kept.1.clone();
            self.kept.push_back(kept);
            return Ok(Source::Short(short));
        }
        let (path, is_long) = sounds.file(id).ok_or("the files of the game do not have it")?;
        let mut file = Ogg::open(&path)?;
        if is_long {
            return Ok(Source::Long(file));
        }
        let mut samples = Vec::new();
        while file.read(&mut samples)? {
            if samples.len() > LONGEST {
                file.rewind()?;
                return Ok(Source::Long(file));
            }
        }
        if samples.is_empty() {
            return Err("it is empty".into());
        }
        let short = Arc::new(Short { samples: samples.into(), rate: file.rate });
        self.kept.push_back((id, short.clone()));
        while self.kept.iter().map(|(_, short)| short.size()).sum::<usize>() > MOST_KEPT && self.kept.len() > 1 {
            self.kept.pop_front();
        }
        Ok(Source::Short(short))
    }
}
