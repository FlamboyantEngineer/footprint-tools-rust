//! The packages to choose from, in the dock on the left.

use std::collections::BTreeSet;

use eframe::egui;
use footprint_tools::jedec::catalog::{self, Entry};
use rusty_components::{
    DockPaneUi, SearchField, SelectionBehavior, SelectionMode, Size, Tree, TreeNode, TreeState,
};

use crate::EXAMPLES;

/// What the ids of groups and of types with outlines start with in the tree, as no package's name
/// does.
const GROUP: &str = "group:";
const TYPE: &str = "type:";

/// The list of packages.
pub(crate) struct List {
    /// Only the packages with these words.
    pub filter: String,
    /// The package opened from it.
    pub open: Option<String>,
    /// Bring the open one into view.
    pub follow: bool,
    /// The groups and types that are unfolded.
    unfolded: BTreeSet<String>,
    all: Vec<Group>,
}

/// A package of the list.
#[derive(Debug)]
struct Package {
    /// Empty for a type that is one package.
    title: String,
    /// What it opens: a name, a spec in TOML or the title of an example.
    what: String,
    /// The ids of the outlines that it also stands for.
    also: Vec<String>,
    /// All that its words are looked for in, in lower case.
    words: String,
}

impl Package {
    fn new(title: &str, what: &str, also: Vec<String>, about: &str) -> Self {
        Self {
            words: format!("{title} {what} {} {about}", also.join(" ")).to_lowercase(),
            title: title.to_owned(),
            what: what.to_owned(),
            also,
        }
    }

    fn of(entry: &Entry) -> Self {
        let about: Vec<&str> = entry.outlines().map(|o| o.description.as_str()).collect();
        let also = entry.also.iter().map(|o| o.id.clone()).collect();
        Self::new(&entry.title, entry.source.text(), also, &about.join(" "))
    }

    /// Whether it opens this, or stands for it.
    fn is(&self, what: &str) -> bool {
        self.what == what || self.also.iter().any(|id| id == what)
    }
}

/// Packages of related types.
#[derive(Debug)]
struct Group {
    title: &'static str,
    kinds: Vec<Type>,
}

/// A type of package.
#[derive(Debug)]
struct Type {
    title: &'static str,
    /// What finds all of its packages, in lower case.
    words: String,
    /// Whether it is a package itself instead of having outlines.
    single: bool,
    packages: Vec<Package>,
}

impl Group {
    fn id(&self) -> String {
        format!("{GROUP}{}", self.title)
    }

    /// The id of the row of one of its types.
    fn id_of(&self, kind: &Type) -> String {
        format!("{TYPE}{}/{}", self.title, kind.title)
    }
}

/// The packages of a type that a filter leaves.
type Rows<'a> = (&'a Type, Vec<&'a Package>);

/// The packages that a filter leaves, in their types and groups.
fn wanted<'a>(all: &'a [Group], filter: &str) -> Vec<(&'a Group, Vec<Rows<'a>>)> {
    let filter = filter.to_lowercase();
    let words: Vec<&str> = filter.split_whitespace().collect();
    let mut groups = Vec::with_capacity(all.len());
    for group in all {
        let mut kinds = Vec::with_capacity(group.kinds.len());
        for kind in &group.kinds {
            let found = |p: &&Package| {
                let mut words = words.iter();
                words.all(|w| kind.words.contains(w) || p.words.contains(w))
            };
            let packages: Vec<&Package> = kind.packages.iter().filter(found).collect();
            if !packages.is_empty() {
                kinds.push((kind, packages));
            }
        }
        if !kinds.is_empty() {
            groups.push((group, kinds));
        }
    }
    groups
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
        let mut all: Vec<Group> = (catalog::groups().iter())
            .map(|group| Group {
                title: group.name,
                kinds: (group.types.iter())
                    .map(|t| Type {
                        title: t.name,
                        words: format!("{} {} {}", group.name, t.name, t.words).to_lowercase(),
                        single: matches!(&t.packages[..], [only] if only.title.is_empty()),
                        packages: t.packages.iter().map(Package::of).collect(),
                    })
                    .collect(),
            })
            .collect();
        let examples = "Examples";
        let example = |(title, _): &(&'static str, &str)| Type {
            title,
            words: format!("{examples} {title} ").to_lowercase(),
            single: true,
            packages: vec![Package::new(title, title, Vec::new(), "")],
        };
        all.push(Group {
            title: examples,
            kinds: EXAMPLES.iter().map(example).collect(),
        });
        Self {
            filter: String::new(),
            open: None,
            follow: false,
            unfolded: all.iter().map(Group::id).collect(),
            all,
        }
    }

    /// The packages that the filter leaves, from the top.
    fn rows(&self) -> impl Iterator<Item = &Package> {
        let groups = wanted(&self.all, &self.filter).into_iter();
        groups.flat_map(|(_, kinds)| kinds).flat_map(|(_, p)| p)
    }

    /// What the packages of the list open, from the top.
    pub fn items(&self) -> Vec<String> {
        self.rows().map(|p| p.what.clone()).collect()
    }

    /// The package `by` places from the open one, or the first.
    pub fn step(&self, by: isize) -> Option<String> {
        let all: Vec<&str> = self.rows().map(|p| p.what.as_str()).collect();
        let now = all.iter().position(|w| Some(*w) == self.open.as_deref());
        let next = match now {
            Some(i) => i.checked_add_signed(by)?,
            None => 0,
        };
        all.get(next).map(|w| (*w).to_owned())
    }

    /// Takes `what` as the open package and brings it into view.
    pub fn opened(&mut self, what: &str) {
        // The row that stands for it, where it has none of its own.
        let rows = (self.all.iter().flat_map(|g| &g.kinds)).flat_map(|k| &k.packages);
        let row = rows.into_iter().find(|p| p.is(what));
        self.open = Some(row.map_or(what, |p| &p.what).to_owned());
        self.follow = true;
        for group in &self.all {
            for kind in &group.kinds {
                if kind.packages.iter().any(|p| p.is(what)) {
                    self.unfolded.insert(group.id());
                    self.unfolded.insert(group.id_of(kind));
                }
            }
        }
    }

    /// Shows the list in its pane.
    pub fn show(&mut self, mut pane: DockPaneUi<'_>) -> Option<Asked> {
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
        let groups = wanted(&self.all, &self.filter);
        let mut branches = Vec::new();
        let mut nodes = Vec::new();
        for (group, kinds) in &groups {
            let mut rows = Vec::new();
            for (kind, packages) in kinds {
                if let (true, [only]) = (kind.single, packages.as_slice()) {
                    rows.push(TreeNode::new(&only.what, kind.title));
                    continue;
                }
                let id = group.id_of(kind);
                let outlines = packages.iter().map(|p| TreeNode::new(&p.what, &p.title));
                let row = TreeNode::new(&id, kind.title)
                    .meta(packages.len().to_string())
                    .children(outlines.collect());
                rows.push(row);
                branches.push(id);
            }
            nodes.push(TreeNode::new(group.id(), group.title).children(rows));
            branches.push(group.id());
        }
        // A filter unfolds what it finds.
        let filtered = !self.filter.trim().is_empty();
        let unfolded = |id: &&String| filtered || self.unfolded.contains(*id);
        let mut state = TreeState {
            expanded: branches.iter().filter(unfolded).cloned().collect(),
            selected: self.open.iter().cloned().collect(),
        };
        let mut tree = Tree::new("packages", "Packages")
            .selection_mode(SelectionMode::Single)
            .selection_behavior(SelectionBehavior::Replace)
            .size(Size::Sm)
            .empty_text("Nothing here has these words. Enter looks them up as a name.");
        if std::mem::take(&mut self.follow)
            && let Some(open) = &self.open
        {
            // Rows out of sight are left out otherwise, and then there is none to scroll to.
            tree = tree.reveal(open, false).virtualized(Some(false));
        }
        let shown = tree.show(ui, &nodes, &mut state, |_, _| {});
        if shown.expanded_changed && !filtered {
            self.unfolded = state.expanded.iter().cloned().collect();
        }
        let chosen = (state.selected.into_iter().next()).filter(|_| shown.selection_changed)?;
        if !chosen.starts_with(GROUP) && !chosen.starts_with(TYPE) {
            return Some(chosen);
        }
        // A click anywhere on the row of a group or type does the same as on its arrow.
        if !filtered && !self.unfolded.remove(&chosen) {
            self.unfolded.insert(chosen);
        }
        ui.ctx().request_repaint();
        None
    }
}
