//! The Dress up panel: the open definition by body part, as Unit Maker's dress-up wardrobe has it. A row of the kinds the definition's
//! slots hold (by their parts' files, else their names: [`kind_of_slot`]); a kind shows what its slot wears now (a click shows one,
//! Nothing takes it off in the preview) and every part of that kind in the game, whatever slot holds it (or only what slots of this name
//! hold), as big pictures: a click tries one on, Keep writes it (the slot Inspector's [`UnitTool::trial_bar`]). Surprise me draws another
//! soldier.
//!
//! It builds on the slot pins and the wardrobe: the Structure panel and the Inspector stay as they are, and picking a kind selects its slot
//! there.

use wce_editor::editor::Editor;
use wce_editor::gui::{self, v2};
use wce_editor::{icons, theme};
use wce_formats::variant_mesh::{Alternative, Node, NodePath, Slot, VariantMesh, VariantMeshFile};
use wce_render::unit_assembly::SlotPin;

use super::{Action, UnitTool, document, file_name, thumbs};
use crate::document::VmdDocument;
use crate::wardrobe::{Kind, Part, family, kind_of_slot, pretty};
use wce_foundation::math::Float3;

/// ImGui's `ColorEditFlags_NoInputs`: the colour as a swatch alone.
const COLOR_SWATCH: i32 = 1 << 5;

/// The pictures' size, pixels: bigger than the Inspector's, as the panel is for looking.
const BIG: f32 = 128.0;

/// The slots of the open file that hold a kind of part, at any depth, in the file's order, with their kinds.
pub(super) fn dress_slots(file: &VariantMeshFile) -> Vec<(NodePath, Kind)> {
    fn walk(mesh: &VariantMesh, at: &[usize], out: &mut Vec<(NodePath, Kind)>) {
        for (i, slot) in mesh.slots.iter().enumerate() {
            let path: NodePath = at.iter().copied().chain([i]).collect();
            if let Some(kind) = kind_of_slot(slot) {
                out.push((path.clone(), kind));
            }

            for (j, a) in slot.alternatives.iter().enumerate() {
                if let Alternative::Mesh(m) = a {
                    let inner: NodePath = path.iter().copied().chain([j]).collect();
                    walk(m, &inner, out);
                }
            }
        }
    }

    let mut out = vec![];
    walk(&file.root, &[], &mut out);
    // A mount's definition (some slot holds a mount's part): its armour is the horse's, whatever the slot's name says.
    if out.iter().any(|(_, k)| k.is_mount()) {
        for (_, k) in &mut out {
            if *k == Kind::Body {
                *k = Kind::HorseArmour;
            }
        }
    }

    out
}

/// The families of a slot's parts (`man`, `horse`...), from a node of the tree.
fn slot_family(node: Node<'_>) -> Option<String> {
    let Node::Slot(slot) = node else { return None };
    slot.alternatives.iter().find_map(|a| family(super::tried_file(a)))
}

/// A part's picture: its model's, or its definition's.
pub(super) fn part_thing(part: &Part) -> thumbs::Thing {
    match part.alternative {
        Alternative::Mesh(_) => thumbs::Thing::Model(part.file.clone()),
        Alternative::Reference { .. } => thumbs::Thing::Definition(part.file.clone()),
    }
}

/// The card that takes a slot's part off: true when clicked.
fn nothing_card(selected: bool, uid: &str) -> bool {
    let line = gui::text_line_height_with_spacing();
    let at = gui::cursor_screen_pos();
    let clicked = gui::selectable_sized(&format!("##nothing{uid}"), selected, 0, v2(BIG, BIG + line));
    let dl = gui::window_draw_list();
    let (pmin, pmax) = (v2(at.x + 2.0, at.y + 2.0), v2(at.x + BIG - 2.0, at.y + BIG - 2.0));
    dl.rect_filled(pmin, pmax, theme::u32(theme::mix(theme::palette_background(), theme::text(), 0.07)), 4.0);
    let size = gui::calc_text_size(icons::BAN);
    dl.text(v2(at.x + (BIG - size.x) * 0.5, at.y + (BIG - size.y) * 0.5), theme::u32(theme::dim()), icons::BAN);
    if selected {
        dl.rect(pmin, pmax, theme::u32(theme::palette().highlight), 4.0, 2.0);
    }

    dl.text(v2(at.x + 2.0, at.y + BIG), theme::u32(theme::text()), "Nothing");
    if gui::is_item_hovered() {
        gui::set_tooltip("Take it off in the preview (the file keeps the slot's parts).");
    }

    clicked
}

/// Lays cards out across the panel, left to right, a new line when the next doesn't fit.
struct Flow {
    avail: f32,
    used: f32,
}

impl Flow {
    fn new() -> Self {
        Self { avail: gui::content_region_avail().x, used: 0.0 }
    }

    /// Before an item `width` wide.
    fn place(&mut self, width: f32) {
        let spacing = gui::item_spacing().x;
        if self.used > 0.0 && self.used + spacing + width <= self.avail {
            gui::same_line();
            self.used += spacing + width;
        } else {
            self.used = width;
        }
    }
}

/// The slot whose alternatives are the definition's sets: the first, from the root, with two or more alternatives that are all groups of
/// slots (meshes without a model). Its path and the groups' elements.
pub(super) fn set_slot(file: &VariantMeshFile) -> Option<(NodePath, Vec<usize>)> {
    fn walk(mesh: &VariantMesh, at: &[usize]) -> Option<(NodePath, Vec<usize>)> {
        for (i, slot) in mesh.slots.iter().enumerate() {
            let path: NodePath = at.iter().copied().chain([i]).collect();
            let groups: Vec<usize> = slot
                .alternatives
                .iter()
                .filter_map(|a| match a {
                    Alternative::Mesh(m) if m.model.as_deref().is_none_or(|m| m.trim().is_empty()) && !m.slots.is_empty() => {
                        Some(m.element)
                    }
                    _ => None,
                })
                .collect();
            if groups.len() >= 2 && groups.len() == slot.alternatives.len() {
                return Some((path, groups));
            }

            for (j, a) in slot.alternatives.iter().enumerate() {
                if let Alternative::Mesh(m) = a {
                    let inner: NodePath = path.iter().copied().chain([j]).collect();
                    if let Some(found) = walk(m, &inner) {
                        return Some(found);
                    }
                }
            }
        }

        None
    }

    walk(&file.root, &[])
}

/// The slot holding a definition's one group of body slots (`base` with its group): where a second set goes.
fn group_slot(file: &VariantMeshFile) -> Option<(NodePath, usize)> {
    let slots = dress_slots(file);
    let first = slots.first()?.0.clone();
    // The body slots' group is the alternative just above them; its slot is above that.
    (first.len() >= 3).then(|| first[..first.len() - 2].to_vec()).and_then(|slot| match file.node(&slot) {
        Some(Node::Slot(s)) if s.alternatives.len() == 1 => match &s.alternatives[0] {
            Alternative::Mesh(m) if m.model.as_deref().is_none_or(|m| m.trim().is_empty()) => Some((slot, m.element)),
            _ => None,
        },
        _ => None,
    })
}

impl UnitTool {
    /// The set shown, copied as a new set (one undo entry) and shown.
    pub(super) fn copy_set(&mut self, e: &mut Editor, set_path: &NodePath, group: usize) {
        let Some(d) = document(e) else { return };
        match d.structural(&crate::document::Structural::Duplicate, group) {
            Ok(Some(new)) => {
                let tree = d.tree();
                if let Some(at) = tree.path_of(new) {
                    // Pins name places, and the sets after the copy moved.
                    self.pins.slots.retain(|p, _| !p.starts_with(set_path) || p.len() == set_path.len());
                    self.pins.slots.insert(set_path.clone(), SlotPin::Alternative(at.last().copied().unwrap_or_default()));
                    self.dress_slot = None;
                }
            }

            Ok(None) => {}
            Err(error) => e.status(&error, true),
        }
    }

    /// A definition with one group of body slots gets a second, a copy of it: Set 1 and Set 2. False when it has no such group.
    pub(super) fn make_sets(&mut self, e: &mut Editor, tree: &VariantMeshFile) -> bool {
        let Some((slot, group)) = group_slot(tree) else {
            e.status("this definition's body slots are not in a group of their own: no sets to make", true);
            return false;
        };
        self.copy_set(e, &slot, group);
        true
    }

    /// The colours (tints) of the part the slot shows (the one clicked, or its only one): change, add, remove, show. A part from another
    /// definition has its colours there: a button opens it on the same unit.
    fn draw_colours(&mut self, e: &mut Editor, path: &NodePath, slot: &Slot, pin: Option<SlotPin>, actions: &mut Vec<Action>) {
        let k = match pin {
            Some(SlotPin::Alternative(k)) => k,
            _ if slot.alternatives.len() == 1 => 0,
            _ => {
                if !slot.alternatives.is_empty() {
                    gui::text_disabled("Click a part above to change its colours.");
                }

                return;
            }
        };
        let Some(alternative) = slot.alternatives.get(k) else { return };
        let mesh = match alternative {
            Alternative::Mesh(m) if m.model.is_some() => m,
            Alternative::Reference { definition, .. } => {
                gui::text_disabled(&format!("Colours: in the file of {}.", pretty(definition)));
                gui::same_line();
                if gui::small_button("Open it##dress_colours") {
                    actions.push(Action::OpenOn(wce_vfs::normalize(definition), self.unit.clone(), self.faction.clone()));
                }

                return;
            }

            Alternative::Mesh(_) => return,
        };
        let mut at = path.clone();
        at.push(k);
        let Some(d) = document(e) else { return };
        gui::text_disabled(&format!("Colours of {}:", mesh.model.as_deref().map(pretty).unwrap_or_default()));
        let mut remove = None;
        for (t, tint) in mesh.tints.iter().enumerate() {
            gui::same_line();
            gui::push_id_int(t as i32);
            let mut rgb = [tint.red, tint.green, tint.blue];
            // A swatch: a click opens the picker.
            if gui::color_edit3("##dress_tint", &mut rgb, COLOR_SWATCH) {
                for (c, name) in ["red", "green", "blue"].iter().enumerate() {
                    d.set_value(tint.element, name, &super::number(rgb[c]), super::gesture(tint.element, "rgb"));
                }
            }

            if gui::is_item_deactivated_after_edit() {
                d.break_merge();
            }

            if gui::begin_popup_context_item("##dress_tint_menu") {
                let shown = self.pins.tints.get(&at) == Some(&t);
                if gui::menu_item(if shown { "Let the soldiers pick" } else { "Every soldier wears this one" }, None, shown, true) {
                    if shown {
                        self.pins.tints.remove(&at);
                    } else {
                        self.pins.tints.insert(at.clone(), t);
                    }
                }

                if gui::menu_item("Remove this colour", None, false, true) {
                    remove = Some(tint.element);
                }

                gui::end_popup();
            }

            if gui::is_item_hovered() {
                gui::set_tooltip("Click to change it; right-click for more. With several colours, each soldier wears one of them.");
            }

            gui::pop_id();
        }

        if let Some(t) = remove {
            let _ = d.structural(&crate::document::Structural::Remove, t);
            self.pins.tints.remove(&at);
        }

        gui::same_line();
        if gui::small_button(&format!("{} Colour##dress_add_tint", icons::PLUS)) {
            let _ = d.structural(&crate::document::Structural::AddTint, mesh.element);
        }

        if gui::is_item_hovered() {
            gui::set_tooltip("Another colour for this part (white to start): each soldier wears one of its colours.");
        }
    }

    /// A slot for a kind of part, beside the definition's other body slots (in `base`'s group, as units have them), named and hung from
    /// the attach point the game's slots of that kind most have ([`crate::wardrobe::Wardrobe::usual_slot`]); one undo entry. It is shown
    /// at once, empty, its wardrobe below.
    pub(super) fn add_body_part(&mut self, e: &mut Editor, tree: &VariantMeshFile, slots: &[(NodePath, Kind)], kind: Kind) {
        let Some((name, point)) = self.wardrobe.as_ref().and_then(|w| w.usual_slot(kind)) else {
            e.status(&format!("the game's definitions have no {} slot to copy", kind.label().to_lowercase()), true);
            return;
        };

        let parent: NodePath = slots.first().map(|(p, _)| p[..p.len() - 1].to_vec()).unwrap_or_default();
        let mesh = match tree.node(&parent) {
            Some(Node::Mesh(m)) if !parent.is_empty() => m.element,
            _ => tree.root.element,
        };
        let Some(d) = document(e) else { return };
        match d.structural(&crate::document::Structural::AddSlot(name.clone()), mesh) {
            Ok(Some(new)) => {
                if let Some(point) = &point {
                    d.set_value(new, "attach_point", point, 0);
                    d.join_last(2, &format!("Add slot {name}"));
                }

                let path = d.tree().path_of(new);
                self.dress_kind = Some(kind);
                self.dress_slot.clone_from(&path);
                self.selected = path;
            }

            Ok(None) => {}
            Err(error) => e.status(&error, true),
        }
    }

    pub(super) fn draw_dress(&mut self, e: &mut Editor) -> Vec<Action> {
        let mut actions = vec![];
        if !gui::begin("Dress up", None, 0) {
            gui::end();
            return actions;
        }

        // The panels: the 3D view closed (its tab's X) leaves Dress up nothing to show on; Arrange puts them all back.
        if !e.panels.viewport {
            gui::text_colored(theme::warning(), &format!("{} The 3D view is closed.", icons::TRIANGLE_ALERT));
            gui::same_line();
            if gui::small_button("Show the 3D view##dress_viewport") {
                e.panels.viewport = true;
            }
        }

        if gui::small_button(&format!("{} Arrange panels##dress_layout", icons::LAYOUT_PANEL_TOP)) {
            e.panels.viewport = true;
            e.reset_layout();
        }

        if gui::is_item_hovered() {
            gui::set_tooltip("Put the panels back as the Unit tool has them: the 3D view, Dress up beside it (View > Reset layout).");
        }

        let Some(tree) = document(e).map(VmdDocument::tree) else {
            gui::separator();
            gui::text_wrapped(
                "Pick a unit in the Units list (bottom left: type a name in its filter, then click the unit), or a file in Unit files. Then pick a body part here and click pictures to try them on.",
            );
            gui::end();
            return actions;
        };

        // The camera: the whole figure, the head, the back (a rider's higher, from further).
        let mounted = self.models.first().is_some_and(|m| m.mount.is_some());
        let units = e.scene.game_units.max(1e-3);
        for (label, yaw, dist, height) in [
            ("Whole", std::f32::consts::PI + 0.6, if mounted { 6.5 } else { 4.5 }, if mounted { 1.5 } else { 1.0 }),
            ("Head", std::f32::consts::PI + 0.3, 1.3, if mounted { 2.4 } else { 1.65 }),
            ("Back", 0.6, if mounted { 6.5 } else { 4.5 }, if mounted { 1.5 } else { 1.0 }),
        ] {
            gui::same_line();
            if gui::small_button(&format!("{label}##dress_view")) {
                e.viewport.controller().set_orbit(yaw, 0.15, dist / units, Float3::new(0.0, height / units, 0.0));
            }

            if gui::is_item_hovered() {
                gui::set_tooltip("The camera on the soldier. Right-drag turns it, the wheel zooms.");
            }
        }

        // The faction whose colours the soldiers wear (the Preview panel's Faction: its row of unit_variants too, when it has one).
        if let Some(c) = self.catalog.clone() {
            let mut factions: Vec<String> = c.colours.keys().cloned().collect();
            factions.sort();
            let faction = self.faction.clone();
            gui::text_disabled("Faction colours:");
            gui::same_line();
            gui::set_next_item_width(260.0);
            if let Some(f) =
                self.combo("##dress_faction", "Whose colours the soldiers wear, as the Preview panel's Faction.", &faction, &factions)
            {
                let path = document(e).map(|d| d.source().vfs_path.clone()).unwrap_or_default();
                let unit = self.unit.clone();
                self.set_preview(e, &path, unit, f);
            }
        }

        gui::text_disabled("Pick a body part, then click a picture to try it on. Keep it, or Put back.");

        // A mounted unit: its soldier or its mount, each its own definition, opened on the same unit (asked about first when the open one has
        // unsaved changes, as any opening is).
        let (own, mount) = self.unit_files();
        if let Some(mount) = mount {
            let open = document(e).map(|d| d.source().vfs_path.clone()).unwrap_or_default();
            let on_mount = open == mount;
            let soldier = format!("{} Soldier", icons::USER);
            if gui::selectable_sized(&format!("{soldier}##dress_who"), !on_mount, 0, v2(gui::calc_text_size(&soldier).x + 20.0, 26.0))
                && on_mount
                && let Some(own) = own
            {
                actions.push(Action::OpenOn(own, self.unit.clone(), self.faction.clone()));
            }

            gui::same_line();
            if gui::selectable_sized("Horse##dress_who", on_mount, 0, v2(gui::calc_text_size("Horse").x + 20.0, 26.0)) && !on_mount {
                actions.push(Action::OpenOn(mount.clone(), self.unit.clone(), self.faction.clone()));
            }

            if gui::is_item_hovered() {
                gui::set_tooltip(&format!("Dress the unit's mount: its body, armour, saddle and bridle ({}).", file_name(&mount)));
            }

            gui::separator();
        }

        let mut slots = dress_slots(&tree);

        // Sets (outfits): a slot whose alternatives are groups of slots (`base` with a set of clothes in each) shows one of them; the body
        // parts are that set's. A set is chosen as a pin of that slot, as the Inspector's alternatives are.
        if let Some((set_path, groups)) = set_slot(&tree) {
            let set = match self.pins.slots.get(&set_path) {
                Some(SlotPin::Alternative(k)) => (*k).min(groups.len() - 1),
                _ => 0,
            };
            self.pins.slots.insert(set_path.clone(), SlotPin::Alternative(set));
            let depth = set_path.len();
            slots.retain(|(p, _)| !(p.starts_with(&set_path) && p.len() > depth && p[depth] != set));
            gui::text_disabled("Set:");
            for k in 0..groups.len() {
                gui::same_line();
                if gui::selectable_sized(&format!("Set {}##dress_set", k + 1), k == set, 0, v2(52.0, 22.0)) {
                    self.pins.slots.insert(set_path.clone(), SlotPin::Alternative(k));
                    self.dress_slot = None;
                }
            }

            if gui::is_item_hovered() {
                gui::set_tooltip("The outfits of this definition: soldiers wear one of them each. Dress the one shown.");
            }

            gui::same_line();
            if gui::small_button(&format!("{} New set##dress_set", icons::PLUS)) {
                self.copy_set(e, &set_path, groups[set]);
                gui::end();
                return actions;
            }

            if gui::is_item_hovered() {
                gui::set_tooltip("A copy of the set shown, as a new outfit: soldiers wear one set or the other.");
            }
        } else if gui::small_button(&format!("{} New set##dress_set", icons::PLUS)) && self.make_sets(e, &tree) {
            gui::end();
            return actions;
        } else if gui::is_item_hovered() {
            gui::set_tooltip("A second outfit: the definition's clothes become Set 1, and Set 2 starts as a copy of them.");
        }

        if slots.is_empty() {
            gui::text_wrapped("This definition has no slots for clothes, armour or weapons (a part's own file, or a ship).");
            gui::end();
            return actions;
        }

        // The body parts the definition has, as buttons across the panel.
        let kinds: Vec<Kind> = Kind::ALL.iter().copied().filter(|k| slots.iter().any(|(_, s)| s == k)).collect();
        let kind = self.dress_kind.filter(|k| kinds.contains(k)).unwrap_or(kinds[0]);
        let mut flow = Flow::new();
        for k in &kinds {
            let label = k.label();
            let width = gui::calc_text_size(label).x + 20.0;
            flow.place(width);
            if gui::selectable_sized(&format!("{label}##dress_kind"), *k == kind, 0, v2(width, 26.0)) {
                self.dress_kind = Some(*k);
                self.dress_slot = None;
                if let Some((p, _)) = slots.iter().find(|(_, s)| s == k) {
                    actions.push(Action::Select(Some(p.clone())));
                }
            }
        }

        let surprise = format!("{} Surprise me", icons::SPARKLES);
        flow.place(gui::button_width(&surprise));
        if gui::button(&surprise) {
            // Another soldier of the definition: a seed from the clock, the slots' own picks (what was tried on stays).
            let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos());
            self.seed = u64::from(nanos % 100_000) + 1;
            self.pins.slots.clear();
        }

        if gui::is_item_hovered() {
            gui::set_tooltip("Another soldier: each slot picks again (a new seed).");
        }

        // The body parts the definition has no slot for (a man's or a mount's, as it is): a slot added as the game's units have it.
        let mount = kinds.iter().any(|k| k.is_mount());
        let missing: Vec<Kind> =
            Kind::ALL.iter().copied().filter(|k| *k != Kind::Other && k.is_mount() == mount && !kinds.contains(k)).collect();
        let mut add = None;
        if !missing.is_empty() {
            let label = format!("{} Add", icons::PLUS);
            flow.place(gui::button_width(&label));
            if gui::button(&label) {
                gui::open_popup("##dress_add");
            }

            if gui::is_item_hovered() {
                gui::set_tooltip("A body part this one has no slot for: a new slot, named and hung as the game's units have it.");
            }

            if gui::begin_popup("##dress_add") {
                for k in &missing {
                    if gui::selectable(k.label(), false, 0) {
                        add = Some(*k);
                    }
                }

                gui::end_popup();
            }
        }

        if let Some(k) = add {
            self.add_body_part(e, &tree, &slots, k);
            gui::end();
            return actions;
        }

        // The kind's slot; several of one kind (a torso and an armour slot) are picked between.
        let mine: Vec<&NodePath> = slots.iter().filter(|(_, k)| *k == kind).map(|(p, _)| p).collect();
        let path = self.dress_slot.clone().filter(|p| mine.contains(&p)).unwrap_or_else(|| mine[0].clone());
        if mine.len() > 1 {
            gui::text_disabled("Slot:");
            for p in &mine {
                let Some(Node::Slot(s)) = tree.node(p) else { continue };
                gui::same_line();
                if gui::radio_button(&format!("{}##dress_slot{p:?}", s.name), **p == path) {
                    self.dress_slot = Some((*p).clone());
                    actions.push(Action::Select(Some((*p).clone())));
                }
            }
        }

        let Some(Node::Slot(slot)) = tree.node(&path) else {
            gui::end();
            return actions;
        };

        // What the slot wears now: a click shows one, again lets the seed pick; Nothing takes it off.
        gui::separator_text(&format!("Now wearing ({})", slot.name));
        let pin = self.pins.slots.get(&path).copied();
        let mut flow = Flow::new();
        flow.place(BIG);
        if nothing_card(pin == Some(SlotPin::Off), "dress") {
            if pin == Some(SlotPin::Off) {
                self.pins.slots.remove(&path);
            } else {
                self.pins.slots.insert(path.clone(), SlotPin::Off);
            }
        }

        for (k, a) in slot.alternatives.iter().enumerate() {
            let mut at = path.clone();
            at.push(k);
            flow.place(BIG);
            let label = match a {
                Alternative::Mesh(m) => m.model.as_deref().map_or_else(
                    || "(group)".to_owned(),
                    |f| {
                        format!(
                            "{}
{f}",
                            pretty(f)
                        )
                    },
                ),
                Alternative::Reference { definition, .. } => format!(
                    "{}
{definition}",
                    pretty(definition)
                ),
            };
            let shown = pin == Some(SlotPin::Alternative(k));
            if self.cell_sized(e, &thumbs::Thing::Alternative(at), &label, shown, &format!("dress_alt{k}"), BIG).0 {
                if shown {
                    self.pins.slots.remove(&path);
                } else {
                    self.pins.slots.insert(path.clone(), SlotPin::Alternative(k));
                }
            }
        }

        self.draw_colours(e, &path, slot, pin, &mut actions);
        self.trial_bar(e, &path, slot.element);

        // Every part of the kind in the game, or only what slots of this name hold.
        gui::separator_text(&format!("Try on: {} from the whole game", kind.label().to_lowercase()));
        let Some(wardrobe) = self.wardrobe.clone() else {
            gui::text_disabled("Reading the game's definitions...");
            gui::end();
            return actions;
        };

        gui::checkbox(&format!("Only what '{}' slots hold", slot.name), &mut self.dress_only_slot);
        if gui::is_item_hovered() {
            gui::set_tooltip("Off: every part of this kind, whatever slot holds it in the game.");
        }

        gui::same_line();
        let filter = self.combo_filters.entry("dress#filter".to_owned()).or_default();
        gui::set_next_item_width(-1.0);
        gui::input_text("##dress_filter", Some("filter: words in any order"), filter, 128, 0);
        let words: Vec<String> = filter.split_whitespace().map(str::to_lowercase).collect();
        let all: Vec<(&Part, usize)> = if self.dress_only_slot {
            // Of the kind still: a mount's `armour` slot shares its name with the men's.
            wardrobe.parts(&slot.name).iter().filter(|p| p.kind == kind).map(|p| (p, p.count)).collect()
        } else {
            wardrobe.of_kind(kind)
        };
        // Parts for the same body: a horse's for a horse, a man's for a man (an elephant's tower is no horse's), as the slot's own parts
        // are, else as the open definition's other parts.
        let families: Vec<String> = {
            let own: Vec<String> = slot.alternatives.iter().filter_map(|a| family(super::tried_file(a))).collect();
            if own.is_empty() { slots.iter().filter_map(|(p, _)| tree.node(p)).filter_map(slot_family).collect() } else { own }
        };
        let all: Vec<(&Part, usize)> =
            all.into_iter().filter(|(p, _)| families.is_empty() || family(&p.file).is_none_or(|f| families.contains(&f))).collect();
        let shown: Vec<(&Part, usize)> =
            all.iter().copied().filter(|(p, _)| wce_editor::pickers::matches(&format!("{} {}", p.file, pretty(&p.file)), &words)).collect();
        gui::text_disabled(&format!("{} of {}, most worn first.", shown.len(), all.len()));
        let tried = self.pins.tries.get(&path).map(|a| wce_vfs::normalize(super::tried_file(a)));
        let cells: Vec<(thumbs::Thing, String, bool)> = shown
            .iter()
            .map(|(p, n)| {
                let worn = if *n == 1 { "worn in 1 look".to_owned() } else { format!("worn in {n} looks") };
                (
                    part_thing(p),
                    format!(
                        "{}
{worn}
{}",
                        pretty(&p.file),
                        p.file
                    ),
                    tried.as_deref() == Some(p.file.as_str()),
                )
            })
            .collect();
        if let Some(i) = self.grid_sized(e, &cells, "dress", BIG) {
            if tried.as_deref() == Some(shown[i].0.file.as_str()) {
                self.put_back(&path);
            } else {
                self.try_on(&path, shown[i].0);
            }
        }

        gui::end();
        actions
    }
}
