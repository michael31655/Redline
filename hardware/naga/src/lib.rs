#[path = "../../backend.rs"]
mod backend;
export_role!(b"mouse___");
mod art;
mod button_map;
mod model;
mod protocol;
mod wire;
export_backend!(protocol::dispatch);

#[cfg(test)]
mod tests {
    use super::{model::*, wire::*};
    #[test]
    fn offline_plans_reject_wrong_lengths_before_any_session() {
        for op in MODEL..=CHECK_PAIR {
            assert!(super::protocol::dispatch(op, &[], &mut []).is_err());
            assert!(super::protocol::dispatch(op, &[0; 8], &mut [0; 1]).is_err());
        }
        let input = [3, 1, 32, 3, 0, 0, 32, 3, 0, 0, 0, 0];
        let mut stages = [0x99; 38];
        assert!(plan(PACK_STAGES, &input, &mut stages).is_err());
        assert_eq!(stages, [0x99; 38]);
        let mut pair = [0x99; 40];
        for invalid in [[0, 3], [3, 3], [3, 1], [0x40, 0x57]] {
            assert!(plan(DPI_PAIR, &invalid, &mut pair).is_err());
            assert_eq!(pair, [0x99; 40]);
        }
    }

    #[test]
    fn every_assignable_button_matches_the_planner_and_descriptor() {
        let mut data = [0; MODEL_BYTES];
        let len = plan(MODEL, &[], &mut data).unwrap();
        assert!(len <= data.len());
        for id in 0..=255u8 {
            let offered = data[24 + usize::from(id / 8)] & (1 << (id % 8)) != 0;
            assert_eq!(offered, naga_assignable(id));
            for key in 0..=MAX_MARKERS {
                let mut binding = [0; 20];
                let result = plan(MARKER, &[id, key], &mut binding);
                assert_eq!(result.is_ok(), offered && key < MAX_MARKERS);
                if result.is_ok() {
                    assert_eq!(binding[1], id);
                    assert_eq!(binding[11], id);
                    let mut backup = [0; 22];
                    backup[..2].copy_from_slice(&[id, key]);
                    backup[2..].copy_from_slice(&binding);
                    plan(CHECK_REPLACEMENT, &backup, &mut []).unwrap();
                }
            }
        }
    }
}
