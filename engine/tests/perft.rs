use makhos_engine::{perft, Position};

#[test]
fn start_position_perft_matches_published_counts() {
    let position = Position::start();
    let expected = [7u64, 49, 392, 3_136, 26_592, 218_695];

    for (index, expected_nodes) in expected.iter().enumerate() {
        let depth = (index + 1) as u32;
        assert_eq!(
            perft(&position, depth),
            *expected_nodes,
            "perft({depth}) mismatch"
        );
    }
}
