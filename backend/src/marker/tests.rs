use super::{Account, Marker};

#[test]
fn misses_turn_red_after_three_and_stay_mixed_until_an_hour_after_the_last_miss() {
    let mut account = Account::default();
    let model = "gpt-6.3-astra";
    account.record(model, Marker::Present, 1);
    assert_eq!(account.status(1), "ok");
    for now in [2, 3] {
        account.record(model, Marker::Missing, now);
        assert_eq!(account.status(now), "mixed");
    }
    account.record(model, Marker::Missing, 4);
    assert_eq!(account.status(4), "missing");
    assert_eq!(account.status(3_600_005), "missing");
    account.record(model, Marker::Present, 5);
    assert_eq!(account.status(3_600_004), "mixed");
    assert_eq!(account.status(3_600_005), "ok");
}

#[test]
fn a_present_marker_resets_the_streak_but_only_a_gap_over_an_hour_restarts_the_incident() {
    let mut account = Account::default();
    let model = "gpt-6.2-sol";
    account.record(model, Marker::Missing, 10);
    account.record(model, Marker::Present, 20);
    account.record(model, Marker::Missing, 3_600_010);
    assert_eq!(account.miss_streak, 1);
    assert_eq!(account.missing_since_ms, Some(10));
    account.record(model, Marker::Missing, 7_200_011);
    assert_eq!(account.missing_since_ms, Some(7_200_011));
}
