//! My map's groups and categories as a pin's card or the sidebar makes, changes and deletes them, and the group a new pin
//! goes to. A change lands on the map (and the pin) it was asked for (`Target`), or nowhere once the board no longer
//! holds it.

use client::map::state::{IconRef, Link, PinEdit, Saved, pack_of};
use gpui_kit::Context;

use super::{Board, BoardEvent, Target};

/// Where a group of the user's goes: a category that takes one, or a new category of this name and color.
pub enum Home {
    In(Link),
    New(String, u32),
}

/// A group of the user's as its editor leaves it.
pub struct GroupEdit {
    pub name: String,
    pub home: Home,
    /// `None`: its category's.
    pub color: Option<u32>,
    pub icon: Option<IconRef>,
}

impl Board {
    /// Puts the pin in `group` (`None`: MY PINS); a new pin goes there next.
    pub fn regroup(&mut self, target: &Target, group: Option<Link>, cx: &mut Context<Self>) {
        let Some(id) = target.id().filter(|_| self.holds(target)) else { return };
        if group.as_ref().is_some_and(|group| group.pack().is_some()) {
            return;
        }
        let saved = self.content_mut(cx);
        saved.edit_pin(&id, PinEdit::Group(group.clone()));
        saved.view_mut().last_group = group;
        self.changed(cx);
    }

    /// A group of the user's, with `target`'s pin in it when it names one.
    pub fn add_group(&mut self, target: &Target, edit: GroupEdit, cx: &mut Context<Self>) {
        if !self.holds(target) {
            return;
        }
        let saved = self.content_mut(cx);
        let (category, color) = home(saved, edit.home, edit.color);
        let id = saved.add_group(edit.name, category, color, edit.icon);
        match target.id() {
            Some(_) => self.regroup(target, Some(Link::Own(id.to_string())), cx),
            None => self.changed(cx),
        }
    }

    /// My map's group `id` as its editor left it.
    pub fn edit_group(&mut self, target: &Target, id: &str, edit: GroupEdit, cx: &mut Context<Self>) {
        if !self.holds(target) || pack_of(id).is_some() {
            return;
        }
        let saved = self.content_mut(cx);
        let (category, color) = home(saved, edit.home, edit.color);
        saved.edit_group(id, edit.name, category, color, edit.icon);
        self.changed(cx);
    }

    /// Its pins stay, of no group.
    pub fn delete_group(&mut self, target: &Target, id: &str, cx: &mut Context<Self>) {
        if self.holds(target) && pack_of(id).is_none() {
            self.content_mut(cx).delete_group(id);
            self.changed(cx);
        }
    }

    pub fn add_category(&mut self, target: &Target, name: String, color: u32, cx: &mut Context<Self>) {
        if self.holds(target) {
            self.content_mut(cx).add_category(name, color);
            self.changed(cx);
        }
    }

    pub fn edit_category(&mut self, target: &Target, id: &str, name: String, color: u32, cx: &mut Context<Self>) {
        if self.holds(target) && pack_of(id).is_none() {
            self.content_mut(cx).edit_category(id, name, color);
            self.changed(cx);
        }
    }

    /// With its groups; their pins stay, of no group.
    pub fn delete_category(&mut self, target: &Target, id: &str, cx: &mut Context<Self>) {
        if self.holds(target) && pack_of(id).is_none() {
            self.content_mut(cx).delete_category(id);
            self.changed(cx);
        }
    }

    /// The open group's, else the one a pin last went to while it is there.
    pub(super) fn new_pin_group(&self) -> Option<Link> {
        let open = self.scope().map(|at| self.layers.group(at).id.clone()).filter(|group| group.pack().is_none());
        open.or_else(|| self.saved.view().last_group.clone().filter(|group| self.layers.at(group).is_some()))
    }

    /// After a change of the groups or their pins.
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.recount();
        self.save(cx);
        cx.emit(BoardEvent::Filtered);
        cx.notify();
    }
}

/// The group's category, made when new, and its color: a new category has it, and its group follows it.
fn home(saved: &mut Saved, home: Home, color: Option<u32>) -> (Link, Option<u32>) {
    match home {
        Home::In(category) => (category, color),
        Home::New(name, color) => (Link::Own(saved.add_category(name, color).to_string()), None),
    }
}
