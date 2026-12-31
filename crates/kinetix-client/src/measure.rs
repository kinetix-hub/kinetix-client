// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

mod tour;

use std::hint::black_box;
use std::time::Instant;

use anyhow::{Result, anyhow};
use kinetix_render::Gpu;
use kinetix_ui::Value;

pub use tour::Tour;

use crate::arguments::Arguments;
use crate::stage::{self, Stage};

const ROUNDS: u32 = 300;

/// Writes how long each part takes and how much memory is in use.
pub fn run(arguments: &Arguments) -> Result<()> {
    println!("memory at the start: {}", memory());
    let start = Instant::now();
    let mut stage = Stage::open(arguments)?;
    let (width, height) = arguments.size;
    stage.set_view(width, height, arguments.scale);
    stage.update();
    stage.paint(|_, _, _| {});
    println!("open the two windows for the first time: {:.2} ms", start.elapsed().as_secs_f64() * 1000.0);
    println!("elements: {}, rectangles drawn: {}", stage.interface.element_count(), stage.list.len());
    println!("memory without graphics: {}, scripts: {} KB", memory(), stage.script_memory() / 1024);

    let root = arguments.root.clone();
    time("read and check every file", 20, |_| {
        stage::load(&root).map(drop).map_err(|_| anyhow!("mistakes in the files"))
    })?;
    time("nothing changed", ROUNDS, |_| {
        black_box(stage.update());
        Ok(())
    })?;
    time("one number changed", ROUNDS, |round| {
        stage.change("player.mana", Value::Number(f64::from(round)));
        stage.update();
        Ok(())
    })?;
    let mut place = 0.0;
    time("pointer goes from one element to another", ROUNDS, |_| {
        place = if place == 0.0 { 200.0 } else { 0.0 };
        stage.interface.pointer_moved(width as f32 / 2.0, height as f32 / 2.0 + place);
        stage.update();
        Ok(())
    })?;
    time("list what to draw", ROUNDS, |_| {
        stage.paint(|_, _, _| {});
        Ok(())
    })?;
    let (mut gpu, _) = Gpu::new(arguments.backends, arguments.card.as_deref(), None)?;
    gpu.snapshot(stage.frame(None), width, height)?;
    println!("memory with {}: {}", gpu.description(), memory());
    Ok(())
}

fn time(name: &str, rounds: u32, mut run: impl FnMut(u32) -> Result<()>) -> Result<()> {
    let mut times = Vec::new();
    for round in 0..rounds {
        let start = Instant::now();
        run(round)?;
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    println!("{name}: {}", summary(&mut times));
    Ok(())
}

/// The middle, the slow ones and the slowest of many times in milliseconds.
fn summary(times: &mut [f64]) -> String {
    times.sort_by(f64::total_cmp);
    let at = |share: f64| times.get((times.len() as f64 * share) as usize).copied().unwrap_or_default();
    let last = times.last().copied().unwrap_or_default();
    format!("{:.3} ms (99% under {:.3} ms, slowest {last:.3} ms)", at(0.5), at(0.99))
}

/// Memory only this program uses, which is what the system counts as private.
fn memory() -> String {
    memory_stats::memory_stats().map_or("unknown".into(), |stats| format!("{} MB", stats.virtual_mem >> 20))
}
