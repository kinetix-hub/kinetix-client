// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::time::Duration;

use crate::sheet::{self, Sheet, Sprite};
use crate::{AssetError, Catalog};

const MOST_WORKERS: usize = 4;
/// Sheets each worker can have waiting. What does not fit is asked again in the next frame.
const WAITING_SHEETS: usize = 64;
/// Sprites ready that nobody has taken yet. Workers wait when it is full.
const READY_SPRITES: usize = 256;
/// Open sheets of each worker, 0.6 MB each. Sprites seen together are usually in the same sheets.
const OPEN_SHEETS: usize = 12;
/// Without work for this long, the open sheets are closed.
const REST: Duration = Duration::from_secs(2);

/// Sprites wanted from one sheet.
struct Job {
    sheet: usize,
    sprites: Vec<u32>,
}

pub struct Loaded {
    pub id: u32,
    pub sprite: Result<Sprite, AssetError>,
}

/// Opens sprites in other threads, so that the screen never waits for the disk.
pub struct SpriteLoader {
    catalog: Arc<Catalog>,
    /// One queue for each worker. The same sheet always goes to the same one, so it is opened once.
    workers: Vec<SyncSender<Job>>,
    ready: Receiver<Loaded>,
    asked: HashSet<u32>,
}

impl SpriteLoader {
    pub fn start(catalog: Catalog) -> std::io::Result<Self> {
        let threads = std::thread::available_parallelism().map_or(1, |threads| threads.get() / 2);
        Self::with_workers(Arc::new(catalog), threads.clamp(1, MOST_WORKERS))
    }

    /// Another one for the same files, for who needs few sprites and must not take the ones of this.
    pub fn beside(&self) -> std::io::Result<Self> {
        Self::with_workers(self.catalog.clone(), 1)
    }

    fn with_workers(catalog: Arc<Catalog>, count: usize) -> std::io::Result<Self> {
        let (send, ready) = sync_channel(READY_SPRITES);
        let mut workers = Vec::new();
        for number in 0..count {
            let (queue, jobs) = sync_channel(WAITING_SHEETS);
            let (catalog, send) = (catalog.clone(), send.clone());
            std::thread::Builder::new()
                .name(format!("sprites {number}"))
                .spawn(move || work(&catalog, &jobs, &send))?;
            workers.push(queue);
        }
        Ok(Self { catalog, workers, ready, asked: HashSet::new() })
    }

    /// Width and height of a sprite, known without opening it.
    pub fn size_of(&self, sprite: u32) -> Option<(u32, u32)> {
        self.catalog.sheet(self.catalog.sheet_of(sprite)?).map(|sheet| sheet.size)
    }

    /// Asks for sprites, leaving the list empty. Asking again for what is on its way does nothing.
    pub fn ask(&mut self, sprites: &mut Vec<u32>) {
        sprites.retain(|id| !self.asked.contains(id));
        sprites.sort_unstable();
        sprites.dedup();
        let sheet_of = |id: &u32| self.catalog.sheet_of(*id);
        for together in sprites.chunk_by(|left, right| sheet_of(left) == sheet_of(right)) {
            // Without a sheet, any worker answers with the error.
            let sheet = together.first().and_then(sheet_of).unwrap_or(usize::MAX);
            let Some(worker) = self.workers.get(sheet % self.workers.len()) else { continue };
            match worker.try_send(Job { sheet, sprites: together.to_vec() }) {
                Ok(()) => self.asked.extend(together),
                Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {}
            }
        }
        sprites.clear();
    }

    /// The next sprite that is ready. One that failed is not asked again.
    pub fn take(&mut self) -> Option<Loaded> {
        let loaded = self.ready.try_recv().ok()?;
        if loaded.sprite.is_ok() {
            self.asked.remove(&loaded.id);
        }
        Some(loaded)
    }
}

fn work(catalog: &Catalog, jobs: &Receiver<Job>, ready: &SyncSender<Loaded>) {
    let mut open: VecDeque<(usize, Sheet)> = VecDeque::new();
    let mut file = Vec::new();
    loop {
        let job = match jobs.recv_timeout(REST) {
            Ok(job) => job,
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                open.clear();
                file = Vec::new();
                match jobs.recv() {
                    Ok(job) => job,
                    Err(_) => return,
                }
            }
        };
        let failure = prepare(catalog, job.sheet, &mut open, &mut file).err();
        for id in job.sprites {
            let sprite = match &failure {
                Some((path, reason)) => Err(AssetError::File { path: path.clone(), reason: reason.clone() }),
                None => catalog
                    .sheet(job.sheet)
                    .zip(open.front())
                    .and_then(|(place, (_, sheet))| sheet.sprite(id.checked_sub(place.first)?, place.size))
                    .ok_or(AssetError::NoSprite(id)),
            };
            if ready.send(Loaded { id, sprite }).is_err() {
                return;
            }
        }
    }
}

/// Leaves the sheet open and in front. A sheet that does not exist is not a failure of a file.
fn prepare(
    catalog: &Catalog,
    index: usize,
    open: &mut VecDeque<(usize, Sheet)>,
    file: &mut Vec<u8>,
) -> Result<(), (std::path::PathBuf, String)> {
    let Some(place) = catalog.sheet(index) else {
        return Ok(());
    };
    let known = open.iter().position(|(other, _)| *other == index);
    if let Some(sheet) = known.and_then(|known| open.remove(known)) {
        open.push_front(sheet);
        return Ok(());
    }
    let path = catalog.folder.join(&*place.file);
    let sheet = sheet::read_file(&path, file).map_err(|error| error.to_string()).and_then(|()| Sheet::read(file));
    let sheet = sheet.map_err(|reason| (path, reason))?;
    open.truncate(OPEN_SHEETS - 1);
    open.push_front((index, sheet));
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn sprites_arrive_and_the_ones_that_fail_say_why() {
        let folder = std::env::temp_dir().join(format!("kinetix-sprites-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("good"), sheet::tests::file()).unwrap();
        std::fs::write(folder.join("bad"), b"nothing").unwrap();
        let catalog = r#"[{"type":"appearances","file":"a"},
            {"type":"sprite","file":"good","spritetype":3,"firstspriteid":100,"lastspriteid":135},
            {"type":"sprite","file":"bad","spritetype":0,"firstspriteid":200,"lastspriteid":343}]"#;
        std::fs::write(folder.join("catalog-content.json"), catalog).unwrap();
        let mut loader = SpriteLoader::start(Catalog::open(&folder).unwrap()).unwrap();
        let mut wanted = vec![107, 200, 100, 107, 5];
        loader.ask(&mut wanted);
        assert!(wanted.is_empty());
        loader.ask(&mut vec![107, 200, 5]);

        let mut arrived = Vec::new();
        let start = Instant::now();
        while arrived.len() < 4 && start.elapsed() < Duration::from_secs(10) {
            match loader.take() {
                Some(loaded) => arrived.push((loaded.id, loaded.sprite.map(|sprite| sprite.pixels[1]).ok())),
                None => std::thread::sleep(Duration::from_millis(1)),
            }
        }
        arrived.sort_unstable();
        assert_eq!(arrived, [(5, None), (100, Some(0)), (107, Some(64)), (200, None)]);
        // What failed is not tried in every frame.
        loader.ask(&mut vec![200, 5]);
        std::thread::sleep(Duration::from_millis(50));
        assert!(loader.take().is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
