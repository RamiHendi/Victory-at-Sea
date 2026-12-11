#![allow(dead_code)]

use bevy::prelude::*;
use bevy::world_serialization::WorldAsset;
use game_core::ShipType;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Resolves optional drop-in `.glb` / `.gltf` 3D model overrides placed under `assets/models/`.
/// When a custom artist asset is absent, the client seamlessly renders the sculpted procedural
/// Bevy warships and classic Red/Blue folding tabletop consoles with zero runtime failures.
#[derive(Resource, Debug, Default)]
pub struct ModelOverrideRegistry {
    ship_scenes: HashMap<ShipType, Handle<WorldAsset>>,
    console_scene: Option<Handle<WorldAsset>>,
    assets_root: PathBuf,
}

impl ModelOverrideRegistry {
    pub fn discover(asset_server: &AssetServer, assets_root: impl AsRef<Path>) -> Self {
        let root = assets_root.as_ref().to_path_buf();
        let mut ship_scenes = HashMap::new();

        for ship in ShipType::ALL {
            let stem = match ship {
                ShipType::Carrier => "carrier",
                ShipType::Battleship => "battleship",
                ShipType::Cruiser => "cruiser",
                ShipType::Submarine => "submarine",
                ShipType::Destroyer => "destroyer",
            };
            if let Some(rel_path) = find_glb_or_gltf(&root, stem) {
                let handle: Handle<WorldAsset> = asset_server.load(format!("{rel_path}#Scene0"));
                info!(ship = ?ship, path = %rel_path, "Loaded custom 3D ship model override");
                ship_scenes.insert(ship, handle);
            }
        }

        let console_scene = find_glb_or_gltf(&root, "console").map(|rel_path| {
            info!(path = %rel_path, "Loaded custom 3D tabletop console override");
            asset_server.load(format!("{rel_path}#Scene0"))
        });

        Self {
            ship_scenes,
            console_scene,
            assets_root: root,
        }
    }

    pub fn ship_scene(&self, ship_type: ShipType) -> Option<Handle<WorldAsset>> {
        self.ship_scenes.get(&ship_type).cloned()
    }

    pub fn console_scene(&self) -> Option<Handle<WorldAsset>> {
        self.console_scene.clone()
    }

    pub fn assets_root(&self) -> &Path {
        &self.assets_root
    }
}

fn find_glb_or_gltf(assets_root: &Path, stem: &str) -> Option<String> {
    for ext in ["glb", "gltf"] {
        let relative = format!("models/{stem}.{ext}");
        let disk_path = assets_root.join(&relative);
        if disk_path.is_file() {
            return Some(relative);
        }
    }
    None
}

pub struct AssetOverridePlugin;

impl Plugin for AssetOverridePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModelOverrideRegistry>()
            .add_systems(Startup, init_model_overrides);
    }
}

fn init_model_overrides(mut commands: Commands, asset_server: Res<AssetServer>) {
    let registry = ModelOverrideRegistry::discover(&asset_server, "assets");
    commands.insert_resource(registry);
}
