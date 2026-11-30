//! Upgrades 1.21.1 data files to 26.3's shape, with no dependency beyond `serde_json`.
//!
//! [`tables`] holds the per-file upgrades by kind. Modpack porting (`horizon-port-pack`) uses them
//! for a pack's data; the game uses them for a mod's `[[jar]]` layer naming its game version.
pub mod layer;
pub mod tables;
