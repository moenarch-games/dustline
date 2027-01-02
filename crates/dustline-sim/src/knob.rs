//! Throwaway, never merged: numbers turned from outside to see what each is worth. Each match is
//! played on one thread, and the numbers hold for that thread.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::clan::{Clan, Ways};
use crate::rival::Bent;

thread_local! {
    static ALL: RefCell<HashMap<String, f32>> = RefCell::new(HashMap::new());
    static WAYS: Cell<Option<&'static [Ways]>> = const { Cell::new(None) };
    static BENTS: Cell<Option<&'static [Bent]>> = const { Cell::new(None) };
}

/// `a:1,b.c:2` from now on, on this thread.
pub fn set(to: &str) {
    let pairs = to.split([',', ';']).filter(|s| !s.is_empty());
    let all = pairs.map(|pair| {
        let (name, value) = pair.split_once(':').expect("name:value");
        (name.to_owned(), value.parse().expect("a number"))
    });
    ALL.set(all.collect());
    WAYS.set(Some(Box::leak(Clan::ALL.map(Clan::turned_ways).into())));
    BENTS.set(Some(Box::leak(Clan::ALL.map(Bent::turned).into())));
}

#[must_use]
pub fn knob(name: &str, usual: f32) -> f32 {
    ALL.with_borrow(|all| all.get(name).copied().unwrap_or(usual))
}

#[must_use]
pub fn on(name: &str) -> bool {
    knob(name, 0.0) > 0.5
}

pub(crate) fn ways(clan: Clan) -> &'static Ways {
    WAYS.get()
        .map_or_else(|| clan.plain_ways(), |all| &all[clan as usize])
}

pub(crate) fn bent(clan: Clan) -> &'static Bent {
    BENTS
        .get()
        .map_or_else(|| Bent::of(clan), |all| &all[clan as usize])
}
