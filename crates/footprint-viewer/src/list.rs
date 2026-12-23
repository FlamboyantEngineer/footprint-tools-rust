//! The packages to choose from, in the dock on the left.

use std::collections::BTreeSet;

use eframe::egui;
use footprint_tools::jedec;
use rusty_components::{
    DockPaneUi, SearchField, SelectionBehavior, SelectionMode, Size, Tree, TreeNode, TreeState,
};

use crate::{EXAMPLES, lab};

/// What the ids of groups start with in the tree, as no package's name does.
const GROUP: &str = "group:";

/// The list of packages.
pub(crate) struct List {
    /// Every outline instead of one package of each kind.
    pub outlines: bool,
    /// Only the packages with these words.
    pub filter: String,
    /// The package opened from it.
    pub open: Option<String>,
    /// Bring the open one into view.
    pub follow: bool,
    /// The groups that are folded.
    folded: BTreeSet<String>,
    /// The outlines with their descriptions.
    all: Vec<(String, String)>,
}

/// A package of the list: its title, what it opens, and what more to say about it.
pub(crate) struct Item<'a> {
    pub title: &'a str,
    pub what: &'a str,
    pub hint: &'a str,
}

/// What the reader asked of the list.
pub(crate) enum Asked {
    /// Open this one of it.
    Open(String),
    /// Open the package with the name in the search field.
    Name(String),
}

impl List {
    pub fn new() -> Self {
        Self {
            outlines: false,
            filter: String::new(),
            open: None,
            follow: false,
            folded: BTreeSet::new(),
            all: (jedec::all().into_iter())
                .map(|o| (o.id, o.description))
                .collect(),
        }
    }

    /// The packages to show, by group.
    pub fn items(&self) -> Vec<(&str, Vec<Item<'_>>)> {
        let words: Vec<String> = (self.filter.split_whitespace())
            .map(str::to_lowercase)
            .collect();
        let wanted = |group: &str, i: &Item| {
            let text = format!("{group} {} {} {}", i.title, i.what, i.hint).to_lowercase();
            words.iter().all(|w| text.contains(w))
        };
        let mut groups: Vec<(&str, Vec<Item>)> = Vec::new();
        if self.outlines {
            let all = self.all.iter().map(|(id, about)| Item {
                title: id,
                what: id,
                hint: about,
            });
            groups.push(("JEDEC and EIA outlines", all.collect()));
        } else {
            for (group, entries) in lab::KINDS {
                let all = entries.iter().map(|(title, what)| Item {
                    title,
                    what,
                    hint: if what.contains('=') { "" } else { what },
                });
                groups.push((group, all.collect()));
            }
            let examples = EXAMPLES.iter().map(|(title, _)| Item {
                title,
                what: title,
                hint: "",
            });
            groups.push(("Examples", examples.collect()));
        }
        for (group, items) in &mut groups {
            items.retain(|i| wanted(group, i));
        }
        groups.retain(|(_, items)| !items.is_empty());
        groups
    }

    /// The package `by` places from the open one, or the first.
    pub fn step(&self, by: isize) -> Option<String> {
        let groups = self.items();
        let all: Vec<&str> = (groups.iter())
            .flat_map(|(_, items)| items.iter().map(|i| i.what))
            .collect();
        let now = all.iter().position(|w| Some(*w) == self.open.as_deref());
        let next = match now {
            Some(i) => i.checked_add_signed(by)?,
            None => 0,
        };
        all.get(next).map(|w| (*w).to_owned())
    }

    /// Takes `what` as the open package and brings it into view.
    pub fn opened(&mut self, what: &str) {
        self.open = Some(what.to_owned());
        self.follow = true;
        let groups = self.items();
        let holds = |(_, items): &&(&str, Vec<Item>)| items.iter().any(|i| i.what == what);
        if let Some(group) = groups
            .iter()
            .find(holds)
            .map(|(g, _)| format!("{GROUP}{g}"))
        {
            self.folded.remove(&group);
        }
    }

    /// Shows the list in its pane.
    pub fn show(&mut self, mut pane: DockPaneUi<'_>) -> Option<Asked> {
        let outlines = pane.id() == "outlines";
        // An outline can be in both lists.
        self.follow |= self.outlines != outlines;
        self.outlines = outlines;
        let mut asked = None;
        pane.actions(|ui| {
            let search = SearchField::new("Filter the packages", &mut self.filter)
                .placeholder("Filter, or a name and Enter")
                .size(Size::Sm)
                .width(ui.available_width())
                .show(ui);
            asked = search.submitted.map(Asked::Name);
        });
        pane.content(|ui| {
            if let Some(what) = self.tree(ui) {
                asked = Some(Asked::Open(what));
            }
        });
        asked
    }

    /// The tree of packages; the one chosen in it.
    fn tree(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let groups = self.items();
        let ids: Vec<String> = groups.iter().map(|(g, _)| format!("{GROUP}{g}")).collect();
        let nodes: Vec<TreeNode> = (groups.iter().zip(&ids))
            .map(|((group, items), id)| {
                let node = |i: &Item| TreeNode::new(i.what, i.title);
                TreeNode::new(id, *group)
                    .meta(items.len().to_string())
                    .children(items.iter().map(node).collect())
            })
            .collect();
        // A filter unfolds what it finds.
        let filtered = !self.filter.trim().is_empty();
        let unfolded = |id: &&String| filtered || !self.folded.contains(*id);
        let mut state = TreeState {
            expanded: ids.iter().filter(unfolded).cloned().collect(),
            selected: self.open.iter().cloned().collect(),
        };
        let mut tree = Tree::new(("packages", self.outlines), "Packages")
            .selection_mode(SelectionMode::Single)
            .selection_behavior(SelectionBehavior::Replace)
            .size(Size::Sm)
            .empty_text("Nothing here has these words. Enter looks them up as a name.");
        if std::mem::take(&mut self.follow)
            && let Some(open) = &self.open
        {
            tree = tree.reveal(open, false);
        }
        let shown = tree.show(ui, &nodes, &mut state, |_, _| {});
        if shown.expanded_changed && !filtered {
            for id in ids {
                if state.expanded.contains(&id) {
                    self.folded.remove(&id);
                } else {
                    self.folded.insert(id);
                }
            }
        }
        let chosen = state.selected.into_iter().next();
        chosen.filter(|w| shown.selection_changed && !w.starts_with(GROUP))
    }
}
