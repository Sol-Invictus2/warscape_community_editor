//! The wardrobe: per slot name, every part the game's definitions put in a slot of that name (a model, or a definition a slot references),
//! with how many of their slots hold it and the kind of thing it is, so a slot's parts can be tried on from what the whole game wears.
//!
//! Learnt from the same read of every definition as [`crate::slot_kinds`]. A part is its file: the first alternative found with it is the
//! one worn when it is tried on and written when it is kept (its tints, decals and own slots with it), as that definition has it. A mesh
//! without a model (a group of slots) is not a part.
//!
//! The kind comes from the part's file name and folder (the slot names don't tell: 1212AD's horses keep their bodies in `top_crests`).
//! Words in the names, not any one mod's conventions: unknown names are `Other`.

use std::collections::HashMap;

use wce_formats::variant_mesh::{Alternative, Slot, VariantMesh, VariantMeshFile};
use wce_vfs::normalize;

/// What a part is, by its file's name and folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Helmet,
    NeckFace,
    Head,
    Body,
    Coat,
    Shoulders,
    Arms,
    Belt,
    Legs,
    Boots,
    Cloak,
    Quiver,
    Weapon,
    Shield,

    /// A mount's: its body, its armour (barding), its saddle, its bridle, reins and harness.
    Horse,
    HorseArmour,
    Saddle,
    Bridle,
    Other,
}

impl Kind {
    pub const ALL: [Kind; 19] = [
        Kind::Helmet,
        Kind::NeckFace,
        Kind::Head,
        Kind::Body,
        Kind::Coat,
        Kind::Shoulders,
        Kind::Arms,
        Kind::Belt,
        Kind::Legs,
        Kind::Boots,
        Kind::Cloak,
        Kind::Quiver,
        Kind::Weapon,
        Kind::Shield,
        Kind::Horse,
        Kind::HorseArmour,
        Kind::Saddle,
        Kind::Bridle,
        Kind::Other,
    ];

    /// The slot name a new slot of the kind gets when none of the game's says the kind ([`kind_of_slot_name`] reads it back as the kind).
    pub fn slot_name(self) -> &'static str {
        match self {
            Kind::Helmet => "helmets",
            Kind::NeckFace => "neck",
            Kind::Head => "skin",
            Kind::Body => "torso",
            Kind::Coat => "clothing",
            Kind::Shoulders => "shoulders",
            Kind::Arms => "vambraces",
            Kind::Belt => "belts",
            Kind::Legs => "greaves",
            Kind::Boots => "shoes",
            Kind::Cloak => "cloaks",
            Kind::Quiver => "quivers",
            Kind::Weapon => "weapon_1",
            Kind::Shield => "shield",
            Kind::Horse => "bodyparts",
            Kind::HorseArmour => "barding",
            Kind::Saddle => "saddle",
            Kind::Bridle => "bridle",
            Kind::Other => "props",
        }
    }

    /// A mount's part.
    pub fn is_mount(self) -> bool {
        matches!(self, Kind::Horse | Kind::HorseArmour | Kind::Saddle | Kind::Bridle)
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Helmet => "Helmets",
            Kind::NeckFace => "Neck & face",
            Kind::Head => "Heads & hair",
            Kind::Body => "Body armour",
            Kind::Coat => "Clothes",
            Kind::Shoulders => "Shoulders",
            Kind::Arms => "Arms & hands",
            Kind::Belt => "Belts",
            Kind::Legs => "Legs",
            Kind::Boots => "Boots",
            Kind::Cloak => "Cloaks",
            Kind::Quiver => "Quivers & cases",
            Kind::Weapon => "Weapons",
            Kind::Shield => "Shields",
            Kind::Horse => "Horse",
            Kind::HorseArmour => "Horse armour",
            Kind::Saddle => "Saddles",
            Kind::Bridle => "Bridles & reins",
            Kind::Other => "Other",
        }
    }
}

/// Whether `name` has one of `words` in it.
fn has(name: &str, words: &[&str]) -> bool {
    words.iter().any(|w| name.contains(w))
}

/// The kind of a part, by its path: the folders say weapons, shields and heads; the file name the rest.
pub fn kind_of(path: &str) -> Kind {
    let p = normalize(path);
    let (folder, file) = p.rsplit_once('/').unwrap_or(("", p.as_str()));
    let folders: Vec<&str> = folder.split('/').collect();
    let in_folder = |words: &[&str]| folders.iter().any(|f| words.contains(f));
    // A folder whose name has the word (`hair_beards`, `generic_simple_cloak_01`).
    let folder_has = |words: &[&str]| folders.iter().any(|f| words.iter().any(|w| f.contains(w)));
    let name = file.rsplit_once('.').map_or(file, |(n, _)| n);
    // A mount's parts are under its folder (`_variantmodels/horse/armour/...`): their folders' words mean the horse's, not a man's.
    if in_folder(&["horse", "horses", "camel", "camels", "elephant", "elephants", "mounts"]) {
        return horse_kind(&folders, name);
    }

    if in_folder(&["shields", "shield"]) || has(name, &["shield", "pavise", "buckler"]) {
        return Kind::Shield;
    }

    if has(name, &["quiver", "bow_case", "bowcase", "kolchan", "saadak", "goryt"]) {
        return Kind::Quiver;
    }

    if in_folder(&["weapons", "weapon", "_weapons"])
        || has(
            name,
            &["sword", "spear", "axe", "mace", "lance", "javelin", "dagger", "bow", "arrow", "club", "pike", "flail", "hammer", "sling"],
        )
    {
        return Kind::Weapon;
    }

    if in_folder(&["skin", "heads", "head"])
        || folder_has(&["hair", "beard"])
        || has(name, &["beard", "hair", "moustache", "_head", "head_", "face_"])
    {
        return Kind::Head;
    }

    if let Some(kind) = kind_of_folders(&folders, true) {
        return kind;
    }

    if has(name, &["belt", "sash", "buckle", "girdle"]) {
        Kind::Belt
    } else if has(name, &["boot", "shoe", "sandal"]) {
        Kind::Boots
    } else if has(name, &["shoulder", "pauldron", "spaulder"]) {
        Kind::Shoulders
    } else if has(name, &["aventail", "ventail", "coif", "mask", "neck", "camail", "veil", "hood", "gorget", "throat", "visor"]) {
        Kind::NeckFace
    } else if in_folder(&["helmets", "helmet"])
        || has(name, &["helm", "_hat", "hat_", "_cap_", "cap_", "turban", "plume", "crest"])
        || name.ends_with("_cap")
    {
        Kind::Helmet
    } else if has(name, &["cloak", "cape", "mantle", "pelt", "fur_"]) {
        Kind::Cloak
    } else if has(name, &["torso", "lamellar", "laminar", "mail", "hauberk", "cuirass", "brigandine", "scale", "plate", "armour", "armor"])
        && !has(name, &["legs", "trouser", "greave"])
    {
        Kind::Body
    } else if has(name, &["trouser", "legs", "leg_", "greave", "chausse", "gaiter", "thigh", "knee", "shin", "skirt"]) {
        Kind::Legs
    } else if has(name, &["vambrace", "bracer", "glove", "gauntlet", "mitten", "hand", "forearm", "arm_", "arms"]) {
        Kind::Arms
    } else if has(name, &["tunic", "kaftan", "caftan", "robe", "coat", "cloth", "shirt", "gambeson", "padded", "dress", "jacket", "deel"]) {
        Kind::Coat
    } else {
        // The file's name doesn't tell: its folders may (`clothing/cha_frankish_tunics`).
        kind_of_folders(&folders, false).unwrap_or(Kind::Other)
    }
}

/// The kind of a mount's part, by its folders and name.
fn horse_kind(folders: &[&str], name: &str) -> Kind {
    let says = |words: &[&str]| folders.iter().any(|f| words.iter().any(|w| f.contains(w))) || has(name, words);
    if says(&["saddle"]) {
        Kind::Saddle
    } else if says(&["bridle", "rein", "harness", "halter", "bit_"]) {
        Kind::Bridle
    } else if says(&["armour", "armor", "barding", "caparison", "lamellar", "scale", "mail", "chanfron", "crinet"]) {
        Kind::HorseArmour
    } else if says(&["bodypart", "body", "horse_", "_horse", "camel", "elephant", "mane", "tail"]) {
        Kind::Horse
    } else {
        Kind::Other
    }
}

/// The kind the folders of a part say, nearest folder first. `strong`: only folders that hold one kind and nothing else (`bracers`, `boots`,
/// `cloaks`), which outweigh the file's name; else also the ones that mostly do (`clothing`, `armour`, which hold aventails too).
fn kind_of_folders(folders: &[&str], strong: bool) -> Option<Kind> {
    for f in folders.iter().rev() {
        let kind = match *f {
            "trousers" | "greaves" => Kind::Legs,
            "boots" | "shoes" | "feet" => Kind::Boots,
            "cloak" | "cloaks" | "capes" => Kind::Cloak,
            "shoulders" => Kind::Shoulders,
            "bracers" | "gloves" | "vambraces" => Kind::Arms,
            "belts" => Kind::Belt,
            "quivers" => Kind::Quiver,
            "clothing" | "clothes" | "tunics" | "tunic" | "robes" if !strong => Kind::Coat,
            "armour" | "armor" | "torso" | "body_armour" if !strong => Kind::Body,
            "legs" if !strong => Kind::Legs,
            "arms" | "hands" if !strong => Kind::Arms,
            _ => continue,
        };
        return Some(kind);
    }

    None
}

/// A model the game shows far away only (`british_horse_a_lod1`, a model in a `lods` folder): not a part to dress with.
pub fn is_low_detail(path: &str) -> bool {
    let p = normalize(path);
    let (folder, file) = p.rsplit_once('/').unwrap_or(("", p.as_str()));
    folder.split('/').any(|f| f == "lods" || f == "lod") || file.contains("_lod")
}

/// What a part is for, by its folder under `_variantmodels/`: `man`, `horse`, `elephant`, `camel`... (`None`: not under it).
pub fn family(path: &str) -> Option<String> {
    let p = normalize(path);
    let mut folders = p.split('/');
    folders.find(|f| *f == "_variantmodels")?;
    folders.next().filter(|f| !f.contains('.')).map(str::to_owned)
}

/// A part's name to read: its file's, without the extension and the generic `att_` prefix, words for underscores
/// (`att_lamellar_iron_full.variantmeshdefinition` is "Lamellar iron full").
pub fn pretty(path: &str) -> String {
    let p = normalize(path);
    let file = p.rsplit_once('/').map_or(p.as_str(), |(_, f)| f);
    let stem = file.split_once('.').map_or(file, |(s, _)| s);
    let stem = stem.strip_prefix("att_").unwrap_or(stem);
    let words = stem.replace('_', " ");
    let mut chars = words.trim().chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// One part a slot name holds somewhere in the game.
#[derive(Clone, Debug)]
pub struct Part {
    /// The model or definition, normalized.
    pub file: String,

    /// The alternative as the first definition found with it has it: what is worn when it is tried on.
    pub alternative: Alternative,

    /// That alternative's element as its definition's text: what keeping it writes.
    pub raw: String,

    /// How many slots of the name hold it, over every definition.
    pub count: usize,
    pub kind: Kind,
}

/// The kind a slot holds: its name's when the name says one ([`kind_of_slot_name`]: `clothing` holds clothes, even an outfit whose
/// file says trousers), else its alternatives' files' (the most of them); `None` for a slot nothing tells of (`base`, a group's slot).
pub fn kind_of_slot(slot: &Slot) -> Option<Kind> {
    let mut counts: HashMap<Kind, usize> = HashMap::new();
    for a in &slot.alternatives {
        let file = match a {
            Alternative::Mesh(m) => m.model.as_deref().map(str::trim).filter(|m| !m.is_empty()),
            Alternative::Reference { definition, .. } => Some(definition.trim()).filter(|d| !d.is_empty()),
        };
        if let Some(file) = file {
            *counts.entry(kind_of(file)).or_default() += 1;
        }
    }

    let by_files = counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0))).map(|(k, _)| k);
    // A mount's slots borrow a man's names (1212AD keeps horse bodies in `top_crests`): its parts' files tell.
    if by_files.is_some_and(Kind::is_mount) {
        return by_files;
    }

    match kind_of_slot_name(&slot.name) {
        Some(named) if named != Kind::Other => Some(named),
        named => by_files.or(named),
    }
}

/// The kind slots named so usually hold, for a slot with nothing in it yet (the names the game's definitions use most; any case).
pub fn kind_of_slot_name(name: &str) -> Option<Kind> {
    let n = name.to_lowercase();
    Some(match n.as_str() {
        "helmets" | "helmet" | "helmet_bowl" | "top_crests" | "side_crests" | "crests" | "hats" => Kind::Helmet,
        "neck" | "visors" | "coifs" | "headwraps" | "cheeks" | "cheekplates" | "face" | "throat" | "aventails" | "masks" => Kind::NeckFace,
        "skin" | "hair" | "beards" | "heads" | "head" | "faces" => Kind::Head,
        "torso" | "armour" | "full_armour" | "chest" | "body_armour" => Kind::Body,
        "underarmour" | "tunics" | "tunic" | "clothing" | "clothes" | "robes" => Kind::Coat,
        "shoulders" | "upper_arms" => Kind::Shoulders,
        "lower_arms" | "vambraces" | "bracers" | "elbow" | "hands" | "arms" | "gloves" => Kind::Arms,
        "abdomen" | "waist" | "belt" | "belts" => Kind::Belt,
        "trousers" | "skirt" | "thighs" | "knees" | "shins" | "greaves" | "legs" => Kind::Legs,
        "foot" | "feet" | "shoes" | "boots" => Kind::Boots,
        "cloaks" | "cloak" | "capes" => Kind::Cloak,
        "quivers" | "quiver" => Kind::Quiver,
        "shield" | "shields" => Kind::Shield,
        "weapon_1" | "weapon_2" | "weapon_3" | "weapon_4" | "weapons" => Kind::Weapon,
        "props" | "accessories" | "misc" => Kind::Other,
        "bodyparts" => Kind::Horse,
        "barding" | "bardings" => Kind::HorseArmour,
        "saddle" | "saddles" => Kind::Saddle,
        "bridle" | "bridles" | "reins" | "harness" => Kind::Bridle,
        _ => return None,
    })
}

/// A part of a kind, over every slot name: where it is in [`Wardrobe`] and how many slots hold it in all.
#[derive(Clone, Debug)]
struct KindEntry {
    slot: String,
    index: usize,
    count: usize,
}

/// Every slot name's parts, most worn first once [`Wardrobe::finish`]ed.
#[derive(Clone, Debug, Default)]
pub struct Wardrobe {
    slots: HashMap<String, Vec<Part>>,
    index: HashMap<(String, String), usize>,

    /// Per kind, every part of it whatever slot holds it, once each (as the slot name that holds it most has it), most worn first.
    kinds: HashMap<Kind, Vec<KindEntry>>,

    /// How many slots of each name hold each kind ([`kind_of_slot`]), and hang from each attach point (`""`: none): what a new slot of a
    /// kind is named and hung from.
    names_of_kind: HashMap<Kind, HashMap<String, usize>>,
    points: HashMap<String, HashMap<String, usize>>,
}

impl Wardrobe {
    /// Adds a definition's parts.
    pub fn add(&mut self, file: &VariantMeshFile) {
        self.mesh(file, &file.root);
    }

    fn mesh(&mut self, file: &VariantMeshFile, mesh: &VariantMesh) {
        for slot in &mesh.slots {
            let name = slot.name.to_lowercase();
            if let Some(kind) = kind_of_slot(slot) {
                *self.names_of_kind.entry(kind).or_default().entry(name.clone()).or_default() += 1;
            }

            let point = slot.attach_point.as_deref().map(str::trim).unwrap_or_default().to_owned();
            *self.points.entry(name.clone()).or_default().entry(point).or_default() += 1;
            for a in &slot.alternatives {
                let (element, path) = match a {
                    Alternative::Mesh(m) => (m.element, m.model.as_deref().map(str::trim).filter(|m| !m.is_empty())),
                    Alternative::Reference { element, definition } => (*element, Some(definition.trim()).filter(|d| !d.is_empty())),
                };

                if let Some(path) = path.filter(|p| !is_low_detail(p)) {
                    let key = (name.clone(), normalize(path));
                    if let Some(&k) = self.index.get(&key) {
                        if let Some(part) = self.slots.get_mut(&name).and_then(|parts| parts.get_mut(k)) {
                            part.count += 1;
                        }
                    } else if let Some(e) = file.doc.elements().get(element) {
                        let raw = String::from_utf8_lossy(&file.doc.text_of_range(e.start_off, e.end_off)).into_owned();
                        let parts = self.slots.entry(name.clone()).or_default();
                        self.index.insert(key.clone(), parts.len());
                        parts.push(Part { kind: kind_of(&key.1), file: key.1, alternative: a.clone(), raw, count: 1 });
                    }
                }

                if let Alternative::Mesh(m) = a {
                    self.mesh(file, m);
                }
            }
        }
    }

    /// Sorts every slot name's parts, most worn first, then by name, and lists them by kind. The index goes: nothing more is added.
    pub fn finish(&mut self) {
        for parts in self.slots.values_mut() {
            parts.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.file.cmp(&b.file)));
        }

        self.index = HashMap::new();

        // By kind: a file once, as the slot name holding it most has it, with every slot name's count.
        let mut files: HashMap<String, KindEntry> = HashMap::new();
        let mut names: Vec<&String> = self.slots.keys().collect();
        names.sort();
        for name in names {
            for (k, p) in self.slots[name].iter().enumerate() {
                let entry = files.entry(p.file.clone()).or_insert(KindEntry { slot: name.clone(), index: k, count: 0 });
                if p.count > self.slots[&entry.slot][entry.index].count {
                    (entry.slot, entry.index) = (name.clone(), k);
                }

                entry.count += p.count;
            }
        }

        let mut kinds: HashMap<Kind, Vec<KindEntry>> = HashMap::new();
        for entry in files.into_values() {
            kinds.entry(self.slots[&entry.slot][entry.index].kind).or_default().push(entry);
        }

        for list in kinds.values_mut() {
            list.sort_by(|a, b| {
                b.count.cmp(&a.count).then_with(|| self.slots[&a.slot][a.index].file.cmp(&self.slots[&b.slot][b.index].file))
            });
        }

        self.kinds = kinds;
    }

    /// The parts slots named so hold (any case), most worn first.
    pub fn parts(&self, slot: &str) -> &[Part] {
        self.slots.get(&slot.to_lowercase()).map_or(&[], Vec::as_slice)
    }

    /// Every part of a kind, whatever slot holds it, most worn first, with how many slots hold it in all.
    pub fn of_kind(&self, kind: Kind) -> Vec<(&Part, usize)> {
        self.kinds.get(&kind).map_or_else(Vec::new, |list| list.iter().map(|e| (&self.slots[&e.slot][e.index], e.count)).collect())
    }

    /// The slot name the game's definitions most give a kind (`cloaks`, `weapon_1`), and the attach point slots of that name most hang
    /// from (`None`: none, skinned to the body): a new slot for the kind, as the game's are.
    pub fn usual_slot(&self, kind: Kind) -> Option<(String, Option<String>)> {
        let names = self.names_of_kind.get(&kind)?;
        // A name that says the kind first, so the new, empty slot is that kind too ([`kind_of_slot_name`]).
        let best = |say: bool| {
            names
                .iter()
                .filter(|(n, _)| !say || kind_of_slot_name(n) == Some(kind))
                .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
                .map(|(n, _)| n.clone())
        };
        // None says it (the game keeps quivers in `props`): the kind's own name, hung as the slots that hold it most are.
        let (name, from) = match best(true) {
            Some(name) => (name.clone(), name),
            None => (kind.slot_name().to_owned(), best(false)?),
        };
        let point = self
            .points
            .get(&from)
            .and_then(|p| p.iter().max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0))))
            .map(|(p, _)| p.clone())
            .filter(|p| !p.is_empty());
        Some((name, point))
    }

    /// A part by its file (normalized), from any slot name: the one the most slots hold it in.
    pub fn by_file(&self, file: &str) -> Option<&Part> {
        self.slots.values().flatten().filter(|p| p.file == file).max_by_key(|p| p.count)
    }
}

#[cfg(test)]
mod tests {
    use wce_formats::variant_mesh::{Alternative, VariantMeshFile};

    use super::{Kind, Wardrobe, kind_of, kind_of_slot};

    #[test]
    fn a_slot_is_the_kind_of_what_it_holds_or_of_its_name() {
        let f = parse(
            r#"<VARIANT_MESH><SLOT name="props"><VARIANT_MESH model="m/helmets/a.rigid_model_v2"/><VARIANT_MESH_REFERENCE definition="m/helmets/b.variantmeshdefinition"/><VARIANT_MESH model="m/props/x.rigid_model_v2"/></SLOT>
               <SLOT name="Cloaks"/><SLOT name="base"><VARIANT_MESH/></SLOT><SLOT name="weapon_2"><VARIANT_MESH model="m/x/thing.rigid_model_v2"/></SLOT>
               <SLOT name="clothing"><VARIANT_MESH model="m/clothing/tunic_and_trousers.rigid_model_v2"/></SLOT><SLOT name="accessories"/></VARIANT_MESH>"#,
        );
        let horse = parse(
            r#"<VARIANT_MESH><SLOT name="top_crests"><VARIANT_MESH model="v/_variantmodels/horse/bodyparts/h.rigid_model_v2"/></SLOT></VARIANT_MESH>"#,
        );
        assert_eq!(kind_of_slot(&horse.root.slots[0]), Some(Kind::Horse), "a mount's slot by its parts, whatever its name");
        let kinds: Vec<Option<Kind>> = f.root.slots.iter().map(kind_of_slot).collect();
        assert_eq!(
            kinds,
            [Some(Kind::Helmet), Some(Kind::Cloak), None, Some(Kind::Weapon), Some(Kind::Coat), Some(Kind::Other)],
            "a name that says it first, else the files"
        );
    }

    #[test]
    fn parts_by_kind_whatever_slot_holds_them() {
        let mut w = Wardrobe::default();
        w.add(&parse(
            r#"<VARIANT_MESH><SLOT name="helmets"><VARIANT_MESH model="m/helmets/a.rigid_model_v2"/><VARIANT_MESH model="m/helmets/b.rigid_model_v2"/></SLOT>
               <SLOT name="top_crests"><VARIANT_MESH model="m/helmets/b.rigid_model_v2"/><VARIANT_MESH model="m/helmets/b.rigid_model_v2"/></SLOT>
               <SLOT name="cloak"><VARIANT_MESH model="m/cloaks/c.rigid_model_v2"/></SLOT></VARIANT_MESH>"#,
        ));
        w.finish();
        let helmets: Vec<(&str, usize)> = w.of_kind(Kind::Helmet).iter().map(|(p, n)| (p.file.as_str(), *n)).collect();
        assert_eq!(helmets, [("m/helmets/b.rigid_model_v2", 3), ("m/helmets/a.rigid_model_v2", 1)], "once each, every slot's count");
        assert_eq!(w.by_file("m/helmets/b.rigid_model_v2").map(|p| p.count), Some(2), "as the slot holding it most has it");
        assert_eq!(w.of_kind(Kind::Cloak).len(), 1);
        assert_eq!(w.usual_slot(Kind::Cloak), Some(("cloak".to_owned(), None)));
        assert_eq!(w.usual_slot(Kind::Helmet).map(|(n, _)| n), Some("helmets".to_owned()), "the name most slots of the kind have");
        for k in Kind::ALL {
            assert!(k == Kind::HorseArmour || super::kind_of_slot_name(k.slot_name()) == Some(k), "{k:?}'s own slot name reads back");
        }
        assert!(w.of_kind(Kind::Boots).is_empty());
    }

    fn parse(text: &str) -> VariantMeshFile {
        VariantMeshFile::parse(text.as_bytes().to_vec()).expect("parses")
    }

    #[test]
    fn names_families_and_far_away_models() {
        assert_eq!(
            super::pretty("VariantMeshes/_VariantModels/horse/armour/att_lamellar_iron_full.VariantMeshDefinition"),
            "Lamellar iron full"
        );
        assert_eq!(super::pretty("x/rom_greaves_1.rigid_model_v2"), "Rom greaves 1");
        assert_eq!(super::family("variantmeshes/_variantmodels/horse/bodyparts/a.rigid_model_v2").as_deref(), Some("horse"));
        assert_eq!(super::family("variantmeshes/variantmeshdefinitions/a.variantmeshdefinition"), None);
        assert!(super::is_low_detail("v/_variantmodels/horse/bodyparts/british_horse_a_lod1.rigid_model_v2"));
        assert!(!super::is_low_detail("v/_variantmodels/horse/bodyparts/default_horse_a.rigid_model_v2"));
    }

    #[test]
    fn kinds_from_names_and_folders() {
        for (path, kind) in [
            ("VariantMeshes/_VariantModels/man/helmets/att_ger_helmet_01.rigid_model_v2", Kind::Helmet),
            ("variantmeshes/_variantmodels/man/armour/sal_ltd_new_lamellar_2.rigid_model_v2", Kind::Body),
            ("variantmeshes/_variantmodels/man/armour/mail_aventail_3.rigid_model_v2", Kind::NeckFace),
            ("variantmeshes/_variantmodels/man/shields/round_01.rigid_model_v2", Kind::Shield),
            ("variantmeshes/_variantmodels/man/weapons/celtic_axe_02.rigid_model_v2", Kind::Weapon),
            ("variantmeshes/_variantmodels/man/skin/att_roman_01_cut_2.rigid_model_v2", Kind::Head),
            ("variantmeshes/_variantmodels/man/props/steppe_quiver_01.rigid_model_v2", Kind::Quiver),
            ("variantmeshes/_variantmodels/man/tunics/ban_tatar_deel_06.rigid_model_v2", Kind::Coat),
            ("variantmeshes/_variantmodels/man/trousers/rom_greaves_1.rigid_model_v2", Kind::Legs),
            ("variantmeshes/_variantmodels/man/cloaks/rom_cape_1.rigid_model_v2", Kind::Cloak),
            ("variantmeshes/_variantmodels/man/armour/fur_cap.rigid_model_v2", Kind::Helmet),
            ("variantmeshes/_variantmodels/man/accessories/thing.rigid_model_v2", Kind::Other),
            ("variantmeshes/_variantmodels/man/hair_beards/att_barb_light_short_helmet_long.variantmeshdefinition", Kind::Head),
            ("variantmeshes/_variantmodels/man/clothing/cha_frankish_tunics.variantmeshdefinition", Kind::Coat),
            ("variantmeshes/_variantmodels/man/armour/att_scale_1.rigid_model_v2", Kind::Body),
            ("variantmeshes/_variantmodels/man/bracers/att_leather_fur_dark.variantmeshdefinition", Kind::Arms),
            ("variantmeshes/_variantmodels/horse/bodyparts/att_horse_east_dark.variantmeshdefinition", Kind::Horse),
            ("variantmeshes/_variantmodels/horse/armour/att_lamellar_iron_full.variantmeshdefinition", Kind::HorseArmour),
            ("variantmeshes/_variantmodels/horse/saddles/att_saddle_roman_01.rigid_model_v2", Kind::Saddle),
            ("variantmeshes/_variantmodels/horse/bridles/att_bridle_01.rigid_model_v2", Kind::Bridle),
        ] {
            assert_eq!(kind_of(path), kind, "{path}");
        }
    }

    #[test]
    fn every_slot_names_parts_with_their_text_most_worn_first() {
        let mut w = Wardrobe::default();
        w.add(&parse(
            r#"<VARIANT_MESH><SLOT name="Helmets"><VARIANT_MESH model="m/helmets/a.rigid_model_v2"><TINT red="1" green="0" blue="0" /></VARIANT_MESH><VARIANT_MESH model="m/helmets/b.rigid_model_v2"/></SLOT></VARIANT_MESH>"#,
        ));
        w.add(&parse(
            r#"<VARIANT_MESH><SLOT name="helmets"><VARIANT_MESH model="M/Helmets/B.rigid_model_v2"/><VARIANT_MESH><SLOT name="inner"/></VARIANT_MESH></SLOT>
               <SLOT name="shield"><VARIANT_MESH_REFERENCE definition="s/x.variantmeshdefinition"/></SLOT></VARIANT_MESH>"#,
        ));
        w.finish();
        let helmets = w.parts("HELMETS");
        assert_eq!(
            helmets.iter().map(|p| (p.file.as_str(), p.count)).collect::<Vec<_>>(),
            [("m/helmets/b.rigid_model_v2", 2), ("m/helmets/a.rigid_model_v2", 1)]
        );
        assert_eq!(
            helmets[1].raw,
            r#"<VARIANT_MESH model="m/helmets/a.rigid_model_v2"><TINT red="1" green="0" blue="0" /></VARIANT_MESH>"#
        );
        assert!(matches!(&helmets[1].alternative, Alternative::Mesh(m) if m.tints.len() == 1), "its tints come with it");
        assert_eq!(helmets[0].kind, Kind::Helmet);
        let shield = w.parts("shield");
        assert_eq!((shield.len(), shield[0].raw.as_str()), (1, r#"<VARIANT_MESH_REFERENCE definition="s/x.variantmeshdefinition"/>"#));
        assert!(w.parts("inner").is_empty() && w.parts("nothing").is_empty(), "a group of slots is no part");
    }
}
