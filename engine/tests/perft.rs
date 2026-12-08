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

#[test]
#[ignore = "slow; run with: cargo test --release -p makhos-engine --test perft -- --ignored"]
fn deep_perft_matches_published_counts() {
    let position = Position::start();
    let expected = [
        (7u32, 1_820_189u64),
        (8, 14_533_014),
        (9, 114_530_830),
    ];

    for (depth, expected_nodes) in expected {
        let nodes = perft(&position, depth);
        assert_eq!(nodes, expected_nodes, "perft({depth}) mismatch");
        eprintln!("perft({depth}) = {nodes}");
    }
}
