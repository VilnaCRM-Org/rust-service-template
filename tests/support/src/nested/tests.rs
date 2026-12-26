use super::*;

#[test]
fn every_layer_adds_its_arrays() {
    assert_eq!(raw_value_bomb(0), "1");
    assert_eq!(raw_value_bomb(2).matches('[').count(), 252);
}
