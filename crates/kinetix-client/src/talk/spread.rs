// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Keeps the texts over the map from covering each other, as the official client does: the ones that meet go away from
//! each other little by little, never farther than half of their own size.

use kinetix_render::Rect;

/// More than it ever takes, as a text is at most as wide as the map.
const MOST_STEPS: u32 = 2_000;

struct Room {
    x: (f32, f32),
    y: (f32, f32),
}

/// Moves the texts, `step` pixels at a time, without leaving the map.
pub fn spread(texts: &mut [Rect], map: Rect, step: f32) {
    let rooms: Vec<Room> = texts
        .iter_mut()
        .map(|text| {
            let within = |at: f32, first: f32, last: f32| at.min(last).max(first);
            let (right, bottom) = (map.right() - text.width, map.bottom() - text.height);
            let across = |far: f32| within(text.x + far * text.width / 2.0, map.x, right);
            let down = |far: f32| within(text.y + far * text.height / 2.0, map.y, bottom);
            let room = Room { x: (across(-1.0), across(1.0)), y: (down(-1.0), down(1.0)) };
            (text.x, text.y) = (within(text.x, map.x, right), within(text.y, map.y, bottom));
            room
        })
        .collect();
    let mut before = f32::INFINITY;
    let mut pushes = vec![(0.0_f32, 0.0_f32); texts.len()];
    for _ in 0..MOST_STEPS {
        pushes.fill((0.0, 0.0));
        let covered = push(texts, &mut pushes);
        for ((text, room), (across, down)) in texts.iter_mut().zip(&rooms).zip(&pushes) {
            text.x = moved(text.x, *across, step, room.x);
            text.y = moved(text.y, *down, step, room.y);
        }
        if covered >= before || covered == 0.0 {
            return;
        }
        before = covered;
    }
}

fn moved(at: f32, push: f32, step: f32, (first, last): (f32, f32)) -> f32 {
    if push < 0.0 {
        first.max(at - step)
    } else if push > 0.0 {
        last.min(at + step)
    } else {
        at
    }
}

/// Says to which side each text has to go. Returns how much is covered, which counts more the closer the texts are.
fn push(texts: &[Rect], pushes: &mut [(f32, f32)]) -> f32 {
    let mut covered = 0.0;
    for (number, one) in texts.iter().enumerate() {
        for (other_number, other) in texts.iter().enumerate().skip(number + 1) {
            let width = one.right().min(other.right()) - one.x.max(other.x);
            let height = one.bottom().min(other.bottom()) - one.y.max(other.y);
            if width <= 0.0 || height <= 0.0 {
                continue;
            }
            let across = (one.x + one.width / 2.0) - (other.x + other.width / 2.0);
            let down = (one.y + one.height / 2.0) - (other.y + other.height / 2.0);
            covered += width * height * 0.5_f32.powf(across.hypot(down) / one.width.hypot(one.height) - 1.0);
            // In the very same place, the first goes up and to the left.
            let is_same = across == 0.0 && down == 0.0;
            let side = |away: f32| {
                if is_same {
                    -1.0
                } else if away == 0.0 {
                    0.0
                } else {
                    away.signum()
                }
            };
            let away = (side(across) * width, side(down) * height);
            for (which, sign) in [(number, 1.0), (other_number, -1.0)] {
                if let Some(push) = pushes.get_mut(which) {
                    *push = (push.0 + sign * away.0, push.1 + sign * away.1);
                }
            }
        }
    }
    covered
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: Rect = Rect::new(0.0, 0.0, 480.0, 352.0);

    fn after(mut texts: Vec<Rect>) -> Vec<Rect> {
        spread(&mut texts, MAP, 1.0);
        texts
    }

    #[test]
    fn two_texts_of_the_same_place_part_evenly() {
        // As in a picture of the official client: two lines and one line that end at the same height.
        let texts = after(vec![Rect::new(100.0, 74.0, 120.0, 26.0), Rect::new(130.0, 87.0, 60.0, 13.0)]);
        assert_eq!(texts, [Rect::new(100.0, 67.0, 120.0, 26.0), Rect::new(130.0, 93.5, 60.0, 13.0)]);
    }

    #[test]
    fn what_does_not_meet_stays() {
        let texts = vec![Rect::new(10.0, 10.0, 50.0, 13.0), Rect::new(10.0, 23.0, 50.0, 13.0)];
        assert_eq!(after(texts.clone()), texts);
    }

    #[test]
    fn nothing_leaves_the_map_or_goes_far() {
        let many = vec![Rect::new(-20.0, -5.0, 100.0, 26.0); 40];
        for text in after(many) {
            assert!((0.0..=30.0).contains(&text.x) && (0.0..=8.0).contains(&text.y), "{text:?}");
        }
        assert_eq!(after(vec![Rect::new(0.0, 0.0, 900.0, 13.0)])[0].x, 0.0);
    }
}
