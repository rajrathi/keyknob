use keyknob_knob::action::KnobAction;
use keyknob_knob::hub::*;
use keyknob_knob::rules::{KnobConfig, KnobEvent};
use keyknob_knob::runner::{Output, Runner};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

const KEY_A: u16 = 30;
fn dev(path: &str, name: &str, vid: u16, pid: u16, keys: &[u16]) -> DevInfo {
    DevInfo { path: path.into(), name: name.into(), vendor: vid, product: pid, keys: keys.to_vec() }
}
fn consumer() -> DevInfo {
    dev("/dev/input/event30", "BY Tech Gaming Keyboard Consumer Control", 0x258a, 0x010c, &[KEY_VOLUMEUP, KEY_VOLUMEDOWN, KEY_MUTE, 164])
}
fn keyboard() -> DevInfo {
    dev("/dev/input/event28", "BY Tech Gaming Keyboard", 0x258a, 0x010c, &[KEY_A, 29, 42, KEY_F15])
}

#[test]
fn picks_consumer_to_grab_and_keyboards_to_listen() {
    assert_eq!(role(&consumer()), Role::Grab);
    assert_eq!(role(&keyboard()), Role::Listen);
    assert_eq!(role(&dev("/x", "Logitech", 0x046d, 0xc548, &[KEY_VOLUMEUP])), Role::Ignore);
    assert_eq!(role(&dev("/x", "Keyknob passthrough", 0x258a, 0x010c, &[KEY_VOLUMEUP])), Role::Ignore);
    assert_eq!(role(&dev("/x", "Compx 2.4G Wireless Receiver Consumer Control", 0x3554, 0xfa09, &[KEY_VOLUMEUP])), Role::Grab);
    assert_eq!(role(&dev("/x", "mouse", 0x258a, 0x010c, &[272, 273])), Role::Ignore);
}

#[test]
fn never_grabs_a_node_with_letter_keys() {
    let both = dev("/x", "combined", 0x258a, 0x010c, &[KEY_A, KEY_VOLUMEUP]);
    assert_ne!(role(&both), Role::Grab);
}

#[test]
fn backend_reattaches_after_unplug() {
    let scan = vec![consumer(), keyboard()];
    let mut attached = HashSet::new();
    let first = plan_attach(&scan, &attached);
    assert_eq!(first.len(), 2);
    for (d, _) in &first {
        attached.insert(d.path.clone());
    }
    assert!(plan_attach(&scan, &attached).is_empty(), "nothing new while attached");
    attached.remove("/dev/input/event30"); // reader thread saw ENODEV
    let again = plan_attach(&scan, &attached);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].1, Role::Grab);
}

#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<Vec<RawEvent>>>>);
impl Sink for Shared {
    fn emit(&mut self, evs: &[RawEvent]) {
        self.0.borrow_mut().push(evs.to_vec());
    }
}
#[derive(Default)]
struct Rec(Vec<(KnobAction, KnobEvent)>);
impl Output for Rec {
    fn run(&mut self, a: &KnobAction, ev: KnobEvent) {
        self.0.push((a.clone(), ev));
    }
}
fn key(code: u16, value: i32) -> RawEvent {
    RawEvent { kind: EV_KEY, code, value }
}
fn frame(code: u16, value: i32) -> Vec<RawEvent> {
    vec![RawEvent { kind: EV_MSC, code: 4, value: 0xe9 }, key(code, value), RawEvent { kind: EV_SYN, code: 0, value: 0 }]
}
fn scroll_hub() -> (Hub<Rec>, Shared) {
    let mut cfg = KnobConfig::default();
    cfg.rules[0].right = Some(KnobAction::parse("scroll:down").unwrap());
    let mut hub = Hub::new(Runner::new(cfg), Rec::default());
    let sink = Shared::default();
    hub.attach_grabbed("/c", Box::new(sink.clone()));
    (hub, sink)
}

#[test]
fn swallowed_turns_are_not_re_emitted_but_passed_ones_are() {
    let (mut hub, sink) = scroll_hub();
    hub.on_frame("/c", Role::Grab, &frame(KEY_VOLUMEUP, 1));
    hub.on_frame("/c", Role::Grab, &frame(KEY_VOLUMEUP, 0));
    assert!(sink.0.borrow().is_empty(), "press and release both swallowed");
    assert_eq!(hub.output().0, vec![(KnobAction::Scroll { dx: 0, dy: -1 }, KnobEvent::Right)]);

    hub.on_frame("/c", Role::Grab, &frame(KEY_VOLUMEDOWN, 1));
    hub.on_frame("/c", Role::Grab, &frame(KEY_VOLUMEDOWN, 0));
    let got = sink.0.borrow();
    assert_eq!(got.len(), 2, "native left turn passes: press + release");
    assert_eq!(got[0], vec![key(KEY_VOLUMEDOWN, 1)], "MSC and SYN are not copied (emit adds SYN)");
    assert_eq!(got[1], vec![key(KEY_VOLUMEDOWN, 0)]);
}

#[test]
fn other_media_keys_pass_through_unchanged() {
    let (mut hub, sink) = scroll_hub();
    hub.on_frame("/c", Role::Grab, &frame(KEY_MUTE, 1));
    hub.on_frame("/c", Role::Grab, &frame(164, 1));
    assert_eq!(sink.0.borrow().as_slice(), &[vec![key(KEY_MUTE, 1)], vec![key(164, 1)]]);
    assert!(hub.output().0.is_empty());
}

#[test]
fn f15_on_the_keyboard_is_the_knob_press_and_mods_are_tracked() {
    let mut cfg = KnobConfig::default();
    cfg.rules[0].press = Some(KnobAction::parse("media:play").unwrap());
    cfg.rules.push(keyknob_knob::rules::Rule {
        app: "*".into(),
        mods: keyknob_knob::rules::Mods { ctrl: true, ..Default::default() },
        left: Some(KnobAction::Native),
        right: Some(KnobAction::Native),
        press: Some(KnobAction::parse("nothing").unwrap()),
    });
    let mut hub = Hub::new(Runner::new(cfg), Rec::default());
    hub.on_frame("/k", Role::Listen, &[key(KEY_F15, 1)]);
    hub.on_frame("/k", Role::Listen, &[key(KEY_F15, 0)]);
    hub.on_frame("/k", Role::Listen, &[key(29, 1)]); // left ctrl down
    hub.on_frame("/k", Role::Listen, &[key(KEY_F15, 1)]);
    hub.on_frame("/k", Role::Listen, &[key(29, 0)]);
    hub.on_frame("/k", Role::Listen, &[key(KEY_A, 1)]); // ordinary typing is ignored
    assert_eq!(
        hub.output().0,
        vec![(KnobAction::parse("media:play").unwrap(), KnobEvent::Press), (KnobAction::Nothing, KnobEvent::Press)]
    );
}

#[test]
fn detach_forgets_the_sink() {
    let (mut hub, sink) = scroll_hub();
    hub.detach("/c");
    hub.on_frame("/c", Role::Grab, &frame(KEY_VOLUMEDOWN, 1));
    assert!(sink.0.borrow().is_empty());
}
