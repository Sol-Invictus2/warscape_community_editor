//! Install in the game: what File > Export > To mod pack takes (the project's definitions and the tool's DB rows), written as a mod pack
//! straight into the game's data folder, as Unit Maker's "Install in Attila" did; Uninstall takes it out again.
//!
//! The rules of the Tile tool's launch pack (`wce_launch::launch`): the pack carries a marker file, so a pack of that name the editor did
//! not write is never replaced or removed; nothing is written or removed while the game runs (it holds its packs open); the launcher's
//! `used_mods.txt` is never touched: the user ticks the pack in the launcher's mod list.

use std::path::Path;

use rpfm_lib::files::pack::Pack;
use rpfm_lib::games::supported_games::SupportedGames;
use wce_foundation::game::GameProfile;

/// The installed pack, in the game's data folder.
pub const PACK: &str = "wce_units.pack";

/// The file that marks the pack as the editor's.
const MARKER: &str = "script/wce/wce_unit_tool_pack.txt";
const MARKER_TEXT: &[u8] = b"Written by Warscape Community Editor's Unit tool (Install in the game); Uninstall removes it.\n";

/// Whether the pack at `path` is the editor's (it has the marker).
///
/// # Errors
///
/// rpfm doesn't know the game, or the pack can't be read.
fn is_ours(path: &Path, game: &GameProfile) -> Result<bool, String> {
    let games = SupportedGames::default();
    let info = games.game(game.key).ok_or_else(|| format!("rpfm knows no {}", game.key))?;
    let pack = Pack::read_and_merge(&[path.to_path_buf()], info, true, false, false).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(pack.files().keys().any(|k| k.eq_ignore_ascii_case(MARKER)))
}

/// Whether the game runs (unknown counts as running: nothing is written then).
fn game_runs(game: &GameProfile) -> bool {
    wce_launch::launch::process_running(game.exe) != Some(false)
}

/// Writes `files` as [`PACK`] in `data` (a game's data folder), in place of the editor's earlier one. Returns what was done.
///
/// # Errors
///
/// Nothing to install, the game runs, a pack of that name is not the editor's, or the pack can't be written.
pub fn install(game: &GameProfile, data: &Path, mut files: Vec<(String, Vec<u8>)>, check_game: bool) -> Result<String, String> {
    if files.is_empty() {
        return Err("the project has no definitions or DB rows of the Unit tool to install".to_owned());
    }

    if check_game && game_runs(game) {
        return Err(format!("{} runs (or its process list can't be read): close it first, it holds its packs open", game.display_name));
    }

    let path = data.join(PACK);
    if path.is_file() && !is_ours(&path, game)? {
        return Err(format!("{} is not the editor's: left in place, nothing installed", path.display()));
    }

    files.retain(|(p, _)| !p.eq_ignore_ascii_case(MARKER));
    let n = files.len();
    files.push((MARKER.to_owned(), MARKER_TEXT.to_vec()));
    wce_vfs::mod_pack::write_new(game, &path, &files).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(format!("installed {n} files as {}: tick it in the game launcher's mod list", path.display()))
}

/// Removes the editor's [`PACK`] from `data`, if it is there. Returns what was done.
///
/// # Errors
///
/// The game runs, the pack is not the editor's (it is left alone), or it can't be removed.
pub fn uninstall(game: &GameProfile, data: &Path, check_game: bool) -> Result<String, String> {
    let path = data.join(PACK);
    if !path.is_file() {
        return Ok(format!("nothing to uninstall: no {} in {}", PACK, data.display()));
    }

    if check_game && game_runs(game) {
        return Err(format!("{} runs (or its process list can't be read): close it first, it holds its packs open", game.display_name));
    }

    if !is_ours(&path, game)? {
        return Err(format!("{} is not the editor's: left in place", path.display()));
    }

    std::fs::remove_file(&path).map_err(|e| format!("{} could not be removed: {e}", path.display()))?;
    Ok(format!("removed {}", path.display()))
}

#[cfg(test)]
mod tests {
    use wce_foundation::game::GameProfile;

    use super::{PACK, install, uninstall};

    #[test]
    fn installs_replaces_and_removes_only_its_own_pack() {
        let data = std::env::temp_dir().join(format!("wce_unit_install_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).expect("a folder");
        let game = &GameProfile::ATTILA;
        let look = |text: &str| vec![("variantmeshes/variantmeshdefinitions/a.variantmeshdefinition".to_owned(), text.as_bytes().to_vec())];

        assert!(install(game, &data, vec![], false).is_err(), "nothing to install");
        assert!(install(game, &data, look("<VARIANT_MESH/>"), false).is_ok());
        assert!(install(game, &data, look("<VARIANT_MESH><SLOT/></VARIANT_MESH>"), false).is_ok(), "its own pack is replaced");
        assert!(uninstall(game, &data, false).is_ok());
        assert!(!data.join(PACK).exists());
        assert!(uninstall(game, &data, false).is_ok_and(|m| m.starts_with("nothing")));

        // Someone else's pack of that name: never replaced, never removed.
        wce_vfs::mod_pack::write_new(game, &data.join(PACK), &look("<VARIANT_MESH/>")).expect("a pack");
        assert!(install(game, &data, look("<VARIANT_MESH/>"), false).is_err());
        assert!(uninstall(game, &data, false).is_err());
        assert!(data.join(PACK).is_file());
        let _ = std::fs::remove_dir_all(&data);
    }
}
