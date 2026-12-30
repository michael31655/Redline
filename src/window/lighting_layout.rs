use super::{appearance, tile_visible};
use crate::hardware::aura::Layout;

pub(super) type Scope = [bool; 7];

#[derive(Default)]
pub(super) struct LightingLayout {
    pub board: Option<Layout>,
    pub pad: Option<crate::hardware::firefly::Layout>,
    pub mouse: Option<&'static crate::devices::MouseModel>,
}

impl LightingLayout {
    #[cfg(test)]
    pub fn fixture(board: Option<Layout>) -> Self {
        Self {
            board,
            pad: Some(crate::hardware::firefly::fixture()),
            mouse: Some(crate::devices::mouse_model().unwrap()),
        }
    }

    pub fn labels(&self, slot: usize) -> Option<(&str, &str)> {
        let name = match slot {
            2 => self.mouse?.name.as_str(),
            3 => self.pad.as_ref()?.name.as_str(),
            _ => {
                let zone = self
                    .board
                    .as_ref()?
                    .zones
                    .iter()
                    .find(|zone| zone.slot == slot)?;
                return Some((&zone.caption, &zone.picker));
            }
        };
        Some((name, name))
    }

    pub fn scope(&self, page: usize) -> Scope {
        std::array::from_fn(|slot| tile_visible(page, slot) && self.labels(slot).is_some())
    }

    pub fn heading(&self) -> Option<(&str, i32)> {
        let board = self.board.as_ref()?;
        if !board.zones.iter().any(|zone| zone.slot != 0) {
            return None;
        }
        Some((
            &board.group,
            if self.labels(0).is_some() { 348 } else { 187 },
        ))
    }

    pub fn tile(&self, slot: usize) -> Option<LightingTile> {
        self.labels(slot)?;
        if slot < 4 {
            return Some(LightingTile::at(None));
        }
        let headers = self
            .board
            .as_ref()?
            .zones
            .iter()
            .filter(|zone| zone.slot != 0);
        let count = headers.clone().count() as i32;
        let column = headers.clone().position(|zone| zone.slot == slot)? as i32;
        let x = 247 + (3 - count) * 121 + column * 242;
        Some(LightingTile::at(Some((x, self.heading()?.1 + 55))))
    }
}

pub(super) struct LightingTile {
    pub card: [i32; 4],
    pub name: [i32; 4],
    pub preview: [i32; 4],
    pub status: [i32; 4],
}

impl LightingTile {
    fn at(header: Option<(i32, i32)>) -> Self {
        if let Some((x, y)) = header {
            Self {
                card: [x, y, 229, 150],
                name: [x + 18, y + 14, 193, 27],
                status: [x + 18, y + 45, 193, 28],
                preview: appearance::color_rect(x + (229 - appearance::COLOR_WIDTH) / 2, y + 86),
            }
        } else {
            let (x, y) = (247, 187);
            Self {
                card: [x, y, 713, 129],
                name: [x + 72, y + 28, 399, 30],
                status: [x + 72, y + 67, 290, 30],
                preview: appearance::color_rect(x + 548, y + 41),
            }
        }
    }
}

#[test]
fn lighting_controls_stay_inside_aligned_cards_at_compact_scales() {
    let layout = LightingLayout::fixture(Some(crate::hardware::aura::fixture(&[0, 4, 5, 6])));
    for scale in 50..=100 {
        let bounds = |design| {
            let [x, y, width, height] = super::panels::scale::control_bounds(
                appearance::rect(design), super::panels::SIDEBAR_WIDTH, scale,
            );
            [x, y, x + width, y + height]
        };
        let check_swatch = |design| {
            let [x, y, right, bottom] = bounds(design);
            assert_eq!([right - x, bottom - y], [(140 * scale + 50) / 100, (46 * scale + 50) / 100]);
        };
        for (x, y) in [(640, 472), (640, 243), (740, 358)] {
            check_swatch(appearance::color_rect(x, y));
        }
        for index in [0, 2, 3, 4, 5, 6] {
            let tile = layout.tile(index).unwrap();
            check_swatch(tile.preview);
            let [left, top, right, bottom] = bounds(tile.card);
            let mut prior: Vec<[i32; 4]> = Vec::new();
            for rect in [tile.name, tile.status, tile.preview] {
                let [x, y, r, b] = bounds(rect);
                assert!(x > left && r < right && y > top && b < bottom);
                for &[x0, y0, r0, b0] in &prior {
                    assert!(x >= r0 || y >= b0 || x0 >= r || y0 >= b);
                }
                prior.push([x, y, r, b]);
            }
        }
    }
    let logo = layout.tile(0).unwrap();
    assert_eq!(logo.card, layout.tile(2).unwrap().card);
    assert_eq!(logo.preview, layout.tile(3).unwrap().preview);
    assert_eq!(
        logo.card[0] + logo.card[2],
        layout.tile(6).unwrap().card[0] + 229
    );
}

#[test]
fn reordered_and_absent_zones_keep_their_original_profile_slots() {
    use super::LIGHTING;
    use crate::hardware::aura::fixture;
    let two = LightingLayout::fixture(Some(fixture(&[6, 4])));
    assert_eq!(
        two.scope(LIGHTING),
        [false, false, false, false, true, false, true]
    );
    assert_eq!(two.tile(6).unwrap().card, [368, 242, 229, 150]);
    assert_eq!(two.tile(4).unwrap().card, [610, 242, 229, 150]);
    assert!(two.tile(0).is_none() && two.tile(5).is_none());
    let logo = LightingLayout::fixture(Some(fixture(&[0])));
    assert_eq!(logo.heading(), None);
    assert_eq!(logo.tile(0).unwrap().card, [247, 187, 713, 129]);
    let missing = LightingLayout::fixture(None);
    assert_eq!(missing.scope(LIGHTING), [false; 7]);
    assert!(missing.tile(2).is_some() && missing.tile(3).is_some());
}
