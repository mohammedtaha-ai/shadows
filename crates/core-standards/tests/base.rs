use core_standards::Standards;

#[test]
fn every_may_use_points_at_a_known_layer() {
    let b = Standards::base();
    for kind in &b.parts {
        for layer in &kind.layers {
            for reference in &layer.may_use {
                let target = reference.part_kind.as_deref().unwrap_or(kind.name.as_str());
                let other = b
                    .parts
                    .iter()
                    .find(|p| p.name == target)
                    .unwrap_or_else(|| panic!("{} names unknown kind {target}", layer.id));
                assert!(
                    other.layers.iter().any(|l| l.id == reference.layer),
                    "{} names unknown layer {target}.{}",
                    layer.id,
                    reference.layer
                );
            }
        }
    }
}
