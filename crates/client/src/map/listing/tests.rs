use super::*;
use crate::map::{
    Content,
    state::{
        PinEdit,
        tests::{map, pin},
    },
};

#[test]
fn a_shared_route_stays_in_the_pack_group_during_original_comparison() {
    use crate::map::state::{PackFile, PackInfo, PackShare, tests::id};
    use model::{Frame, Point};
    let mut source = map();
    let at = Point { x: 0.5, y: 0.5 };
    source.frame = Some(Frame { axes: [0, 2, 1], origin: at, scale: (1., -1.) });
    let mut author = Saved::default();
    let category = author.add_category("Camp".into(), 0);
    let group = author.add_group("Tents".into(), Link::Own(category.to_string()), None, None);
    for name in ["First", "Second"] {
        author.add_pin(Point { x: 0.7, y: 0.5 }, None, name.into(), Some(Link::Own(group.to_string())));
    }
    let export = author.export(&id("bay"), "Bay", PackInfo::default(), PackShare { progress: false, views: false });
    let pack = PackFile::new(Default::default(), export.json, None, |_| None).unwrap();
    let mut saved = Saved::default();
    saved.add_pack(&source, &pack, false).unwrap();
    let pins = saved.packs()[0].pins();
    let first = Place::Mine(pins[0].id.clone());
    let next = Place::Mine(pins[1].id.clone());
    saved.add_pin(at, None, "Closer but unrelated".into(), None);
    saved.set_original(true);
    assert!(first.set_found(&source, &mut saved, true));
    let saved = Rc::new(saved);
    let layers = Rc::new(Layers::new(&source, &saved));
    let link = first.locate(&source, &saved, &layers).unwrap().group_id(&saved, &layers);
    let search = Search::default();
    let listing = search.listing(&source, &saved, &layers, false);
    assert_eq!(listing.next_unfound([0.; 3], link.as_ref(), Some(&first)), Some(next));
    assert_eq!(listing.counts().places.len(), 1);
}

#[test]
fn screens_share_only_the_loaded_maps_text_and_only_after_a_search() {
    let mut source = map();
    source.categories[0].shown = true;
    let mut gate = pin("a");
    gate.name = "Gate".into();
    gate.description = "South".into();
    source.pins.push(gate);
    let source = Rc::new(source);
    let mut saved = Rc::new(Saved::default());
    let camp = Rc::make_mut(&mut saved).add_pin(source.pins[0].at, None, "Camp".into(), None);
    let layers = Rc::new(Layers::new(&source, &saved));
    let mut desktop = Search::default();
    let content = Content::with(source.clone(), saved.clone(), desktop.haystacks().clone());
    let mut phone = Search::own(View::first(&source));
    phone.install(content.haystacks().clone());
    assert_eq!(phone.listing(&source, &saved, &layers, false).counts().places.len(), 2);
    assert!(!desktop.haystacks().made());

    phone.set_query(" SOUTH ", &saved, &layers);
    assert_eq!(phone.listing(&source, &saved, &layers, false).counts().places, [Place::Map(0)]);
    assert!(desktop.haystacks().made());
    assert!(!phone.named(&Place::Map(0), &source, &saved));
    desktop.set_query("gate", &saved, &layers);
    assert!(desktop.named(&Place::Map(0), &source, &saved));
    let words = desktop.haystacks().get(&source);
    Rc::make_mut(&mut saved).edit_pin(&camp, PinEdit::Description("South".into()));
    phone.recount(&saved, &layers);
    let next = phone.listing(&source, &saved, &layers, false);
    assert!(std::ptr::eq(words, next.haystacks));
    assert_eq!(next.counts().places, [Place::Map(0), Place::Mine(camp)]);
    assert_eq!(&*desktop.listing(&source, &saved, &layers, false).members().places, &[Place::Map(0)]);

    desktop.unload();
    assert_eq!(desktop.query(), "gate");
    assert!(!desktop.haystacks().made());
    let mut other = map();
    other.pins.push(pin("b"));
    assert!(!desktop.named(&Place::Map(0), &other, &saved));
    assert!(!Rc::ptr_eq(desktop.haystacks(), phone.haystacks()));
}
