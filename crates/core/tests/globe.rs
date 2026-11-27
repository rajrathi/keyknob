use keyknob_core::action::Action;
use keyknob_core::globe::{plan_setup, plan_undo, state, Write, F16};
use keyknob_core::layer::Layer;

fn layer(i: u8) -> Layer {
    let h = if i == 0 { include_str!("fixtures/f75pro-layer0.hex") } else { include_str!("fixtures/f75pro-layer1.hex") };
    Layer::parse(i, &hex::decode(h.trim()).unwrap()).unwrap()
}

fn apply(l0: &mut Layer, l1: &mut Layer, writes: &[Write]) {
    for w in writes {
        let l = if w.layer == 0 { &mut *l0 } else { &mut *l1 };
        // no `force`: every intermediate state must keep an Fn key on each layer
        l.set(w.slot, w.action, false).unwrap_or_else(|e| panic!("{w:?}: {e}"));
    }
}

#[test]
fn globe_on_the_fn_key_moves_fn_first() {
    let (l0, l1) = (layer(0), layer(1));
    let w = plan_setup(&l0, &l1, 53, Some(59)).unwrap();
    assert_eq!(
        w,
        vec![
            Write { layer: 1, slot: 59, action: Action::Fn },
            Write { layer: 0, slot: 59, action: Action::Fn },
            Write { layer: 0, slot: 53, action: F16 },
            Write { layer: 1, slot: 53, action: F16 },
        ]
    );
    let (mut a, mut b) = (l0.clone(), l1.clone());
    apply(&mut a, &mut b, &w);
    let s = state(&a);
    assert_eq!(s.globe_slots, vec![53]);
    assert_eq!(s.fn_slots, vec![59]);
}

#[test]
fn globe_on_the_fn_key_needs_a_new_home_for_fn() {
    let e = plan_setup(&layer(0), &layer(1), 53, None).unwrap_err();
    assert!(e.to_string().contains("Fn"), "{e}");
    let e = plan_setup(&layer(0), &layer(1), 53, Some(53)).unwrap_err();
    assert!(e.to_string().contains("Fn"), "{e}");
}

#[test]
fn globe_on_caps_lock_leaves_fn_alone() {
    let w = plan_setup(&layer(0), &layer(1), 3, None).unwrap();
    assert_eq!(w, vec![Write { layer: 0, slot: 3, action: F16 }, Write { layer: 1, slot: 3, action: F16 }]);
    // a new Fn home is ignored when Fn isn't being replaced
    assert_eq!(plan_setup(&layer(0), &layer(1), 3, Some(59)).unwrap(), w);
}

#[test]
fn setup_is_idempotent() {
    let (mut a, mut b) = (layer(0), layer(1));
    let w = plan_setup(&a, &b, 53, Some(59)).unwrap();
    apply(&mut a, &mut b, &w);
    assert!(plan_setup(&a, &b, 53, Some(59)).unwrap().is_empty());
}

#[test]
fn only_offered_keys_can_be_globe() {
    assert!(plan_setup(&layer(0), &layer(1), 84, None).is_err(), "not the knob");
    assert!(plan_setup(&layer(0), &layer(1), 0, None).is_err(), "not Esc");
    assert!(plan_setup(&layer(0), &layer(1), 53, Some(84)).is_err(), "Fn can't go to the knob");
}

#[test]
fn undo_restores_the_factory_slots_in_a_safe_order() {
    let (f0, f1) = (layer(0), layer(1));
    let (mut a, mut b) = (f0.clone(), f1.clone());
    let w = plan_setup(&a, &b, 53, Some(59)).unwrap();
    apply(&mut a, &mut b, &w);
    let w = plan_undo(&a, &b, &f0, &f1);
    assert_eq!(w.first(), Some(&Write { layer: 0, slot: 53, action: Action::Fn }), "Fn comes back before it leaves 59");
    apply(&mut a, &mut b, &w);
    assert_eq!(a, f0);
    assert_eq!(b, f1);
    assert!(plan_undo(&a, &b, &f0, &f1).is_empty());
}

#[test]
fn undo_of_caps_globe() {
    let (f0, f1) = (layer(0), layer(1));
    let (mut a, mut b) = (f0.clone(), f1.clone());
    let w = plan_setup(&a, &b, 3, None).unwrap();
    apply(&mut a, &mut b, &w);
    let w = plan_undo(&a, &b, &f0, &f1);
    apply(&mut a, &mut b, &w);
    assert_eq!((a, b), (f0, f1));
}

#[test]
fn f16_is_hid_0x6b() {
    assert_eq!(F16.to_bytes(), [0, 0, 0, 0x6b]);
    assert_eq!(Action::parse("key:f16").unwrap(), F16);
}
