//! Block sprite shifts through the real mesher, on a synthetic world with no prepared game
//! resources: a shifted quad takes its target's layer and its UVs moved into the rectangle, and
//! keeps its corners, colour (shade, ambient occlusion) and light; a chooser reads a neighbour
//! across a chunk border; a panicking chooser is switched off.
use super::sprite_shift::{Registration, SpriteShifts, resolve};
use super::*;
use crate::assets::{Properties, SpritePixels};
use crate::chunk::MIN_Y;
use horizon_world::registry::BlockRegistry;
use mod_api::{
    BlockAndTintGetter, BlockMetadata, BlockSpriteShift, BlockSpriteShiftEntry,
    BlockState as ModState, SpriteShift,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const CASING: &str = "fixture:block/casing";
const SHEET: &str = "fixture:block/casing_connected";

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Fixture {
    _scratch: Scratch,
    assets: Assets,
    render: RenderAssets,
    biomes: Biomes,
    stone: u32,
    casing: u32,
    sheet: u32,
}

/// `minecraft:stone` drawn as a full cube of `fixture:block/casing` on every side, culled by its
/// own kind, and the oak leaf states the shared tint values (`mod_tint_tests::tint_values`) name.
fn fixture() -> Fixture {
    let path = std::env::temp_dir().join(format!(
        "sprite-shift-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let write = |name: &str, value: serde_json::Value| {
        let file = path.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, value.to_string()).unwrap();
    };
    let registry = json!({"defaults":{"minecraft:air":0,"minecraft:stone":1,"minecraft:oak_leaves":2},"states":[
        ["air",true,false,"","minecraft:air"],
        ["stone",false,false,"","minecraft:stone"],
        ["oak_leaves",false,false,"",{"id":"minecraft:oak_leaves","properties":{"distance":"7"}}],
        ["oak_leaves",false,false,"",{"id":"minecraft:oak_leaves","properties":{"distance":"1"}}]
    ]});
    let registry: &'static BlockRegistry = Box::leak(Box::new(
        BlockRegistry::from_facts_json(registry.to_string().as_bytes()).unwrap(),
    ));
    write(
        "assets/minecraft/blockstates/stone.json",
        json!({"variants":{"":{"model":"fixture:block/casing"}}}),
    );
    let face = |cull: &str| json!({"texture":"#all","cullface":cull});
    write(
        "assets/fixture/models/block/casing.json",
        json!({
            "textures":{"all":CASING},
            "elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{
                "down":face("down"),"up":face("up"),"north":face("north"),
                "south":face("south"),"west":face("west"),"east":face("east")
            }}]
        }),
    );
    // Two textures with different pixels, so they never share a layer.
    for (name, pixel) in [
        ("casing", [90, 90, 90, 255]),
        ("casing_connected", [200, 120, 40, 255]),
    ] {
        let file = path.join(format!("assets/fixture/textures/block/{name}.png"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut encoder = png::Encoder::new(std::fs::File::create(file).unwrap(), 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&pixel)
            .unwrap();
    }
    let facts = BTreeMap::from([("minecraft:stone".into(), json!({"schema":{},"states":[{}]}))]);
    let mut sprites = crate::sprites::Sprites::new(
        horizon_assets::resource_source::ResourceSource::directory(path.clone()),
    );
    let catalog = crate::models::StateModels::from_facts(
        &horizon_assets::resource_source::ResourceSource::directory(path.clone()),
        registry,
        &["minecraft:stone"],
        &mut sprites,
        &facts,
    )
    .unwrap();
    let casing = sprites.insert(CASING).unwrap();
    let sheet = sprites.insert(SHEET).unwrap();
    assert_ne!(casing, sheet);
    let render = RenderAssets {
        sprite_size: 1,
        sprite_minimum_size: 1,
        pixels: SpritePixels::new(vec![255; 8]),
        texture_layers: 2,
        model_catalog: catalog,
        model_library: Err("unused synthetic item models".into()),
        model_placements: vec![],
        model_gallery: vec![],
        animations: vec![],
        sprite_layers: BTreeMap::from([(CASING.into(), casing), (SHEET.into(), sheet)]),
        emissive: vec![],
        translucent_layers: vec![false; 2],
        sprite_mips: vec![],
        pbr_normals: vec![],
        pbr_specular: vec![],
        pbr_size: 1,
        connected: Default::default(),
        fusion: Default::default(),
        better_grass: None,
        mod_animations: Default::default(),
        mod_pipelines: Default::default(),
        generation: 1,
    };
    let assets = Assets {
        registry,
        properties: Properties::for_tests(&[
            (true, false, false, false),
            (false, false, true, true),
            (false, false, true, false),
            (false, false, true, false),
        ]),
        material_states: [BlockStateId(0); 6],
        blocks_fluid_flow: Default::default(),
    };
    let maps = path.join("assets/minecraft/textures/colormap");
    std::fs::create_dir_all(&maps).unwrap();
    for name in ["grass", "foliage", "dry_foliage"] {
        let mut encoder = png::Encoder::new(
            std::fs::File::create(maps.join(format!("{name}.png"))).unwrap(),
            1,
            1,
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[255; 4])
            .unwrap();
    }
    write(
        "data/minecraft/worldgen/biome/plains.json",
        json!({"temperature":0.5,"downfall":0.5,"effects":{"water_color":4159204}}),
    );
    let biomes = Biomes::load(&horizon_assets::resource_source::ResourceRoot::directory(
        path.clone(),
    ))
    .unwrap();
    Fixture {
        _scratch: Scratch(path),
        stone: registry.default_state("minecraft:stone").unwrap().0,
        assets,
        render,
        biomes,
        casing,
        sheet,
    }
}

impl Fixture {
    /// The mesh tables, with `shift` registered for stone's casing sprite, or none.
    fn tables(&self, shift: Option<Arc<dyn BlockSpriteShift>>) -> MeshTables {
        let air = Info {
            solid: false,
            full: false,
            permeable: true,
            shade: 1.0,
            emission: 0,
            tier: 0,
            emissive: false,
            fluid: FluidState::EMPTY,
            model: false,
            block_entity: false,
            tints: [Tint::None; 2],
            tint_count: 0,
            colormap: None,
            offset: None,
            legacy_solid: false,
            overlay: false,
            leaves: false,
            pane: false,
            opaque_cube: false,
            blocks_flow: false,
            ice: false,
            opaque_ice: false,
            sturdy: 0,
            face: [0; 6],
            cover: [0.0; 6],
        };
        let stone = Info {
            solid: true,
            full: true,
            permeable: false,
            shade: 0.2,
            model: true,
            legacy_solid: true,
            opaque_cube: true,
            blocks_flow: true,
            face: [1; 6],
            cover: [1.0; 6],
            ..air
        };
        let info = vec![air, stone, air, air];
        let full_faces = info
            .iter()
            .map(|i| (0..6).fold(0, |bits, d| bits | u8::from(i.face[d] == 1) << d))
            .collect();
        let registered = match shift {
            Some(shift) => BTreeMap::from([(
                "minecraft:stone".to_owned(),
                Arc::new(Registration::new(&BlockSpriteShiftEntry {
                    sprites: vec![CASING.into()],
                    shift,
                })),
            )]),
            None => BTreeMap::new(),
        };
        let sprite_shifts = SpriteShifts::new(
            &registered,
            self.assets.registry,
            &self.render.sprite_layers,
            info.len(),
        );
        let mut tables = MeshTables {
            solid: info.iter().map(|i| i.solid).collect(),
            full_faces,
            ao_info: lighting::AoInfo::build_table(&info),
            info,
            visibility: FaceVisibility::empty(),
            water_still: 0,
            water_flow: 0,
            water_overlay: 0,
            lava_still: 0,
            lava_flow: 0,
            animated_layers: vec![false; 2],
            colormaps: Vec::new(),
            water_colormap: None,
            mod_fluids: vec![],
            mod_tints: Default::default(),
            section_geometry: Arc::new([]),
            sprite_shifts,
        };
        tables.mod_tints.values = Some(super::mod_tint_tests::tint_values(self.assets.registry));
        tables
    }

    fn mesh(&self, tables: &MeshTables, region: &[[Option<&Chunk>; 3]; 3]) -> SectionMesh {
        Mesher {
            nether_shading: false,
            shader_pack_lighting: false,
            separate_ao: false,
            shader_pack: false,
            looks: false,
            assets: &self.assets,
            render: &self.render,
            tables,
            biomes: &self.biomes,
            visibility: FaceVisibility::empty(),
            zoom: BiomeZoom::new(0),
            blend_radius: 0,
            smooth_lighting: true,
            cutout_leaves: true,
            opaque_ice: false,
            translucent_layers: &[],
            leaf_culling: LeafCullingMode::Off,
            hidden_states: &[],
            part_tables: Default::default(),
        }
        .mesh(region, 0)
    }
}

/// Joined to the east: an up face whose eastern neighbour is the same block draws tile 5 of a
/// 4 × 4 sheet, the rectangle `[0.25, 0.25, 0.5, 0.5]`.
#[derive(Default)]
struct EastJoins {
    asked: AtomicUsize,
}
impl BlockSpriteShift for EastJoins {
    fn shift(
        &self,
        state: &ModState,
        _: &dyn BlockMetadata,
        level: &dyn BlockAndTintGetter,
        [x, y, z]: [i32; 3],
        face: horizon_core::geometry::Direction,
        sprite: &str,
    ) -> Option<SpriteShift> {
        assert_eq!(sprite, CASING);
        self.asked.fetch_add(1, Ordering::Relaxed);
        (face == horizon_core::geometry::Direction::Up
            && level.block_state([x + 1, y, z]).block() == state.block())
        .then(|| SpriteShift::tile(SHEET, 4, 4, 5))
    }
}

struct Panics(AtomicUsize);
impl BlockSpriteShift for Panics {
    fn shift(
        &self,
        _: &ModState,
        _: &dyn BlockMetadata,
        _: &dyn BlockAndTintGetter,
        _: [i32; 3],
        _: horizon_core::geometry::Direction,
        _: &str,
    ) -> Option<SpriteShift> {
        self.0.fetch_add(1, Ordering::Relaxed);
        panic!("a broken chooser");
    }
}

/// The quad of `mesh` lying in the plane `y` (section blocks) over block column `x`.
fn up_quad(vertices: &[TerrainVertex], x: f32, y: f32) -> [TerrainVertex; 4] {
    let found: Vec<_> = vertices
        .chunks(4)
        .filter(|q| {
            q.iter()
                .all(|v| v.pos[1] == y && (x..=x + 1.0).contains(&v.pos[0]))
        })
        .collect();
    assert_eq!(found.len(), 1, "one up quad over x {x}");
    std::array::from_fn(|i| found[0][i])
}

/// A stone at the east edge of chunk (0, 0), z 4, at section height 4, and the chunk east of it
/// with or without stone beside it; a stone above and west of it darkens its up face's corners.
fn world(f: &Fixture, east_stone: bool) -> (Chunk, Chunk) {
    let mut centre = Chunk::empty(0, 0);
    centre.set(15, MIN_Y + 4, 4, f.stone);
    centre.set(14, MIN_Y + 5, 4, f.stone);
    let mut east = Chunk::empty(1, 0);
    if east_stone {
        east.set(0, MIN_Y + 4, 4, f.stone);
    }
    (centre, east)
}

#[test]
fn a_shifted_quad_moves_only_its_uvs_into_the_targets_rectangle() {
    let f = fixture();
    let (centre, east) = world(&f, true);
    let mut region = [[None; 3]; 3];
    region[1][1] = Some(&centre);
    region[1][2] = Some(&east);
    let baked = f.mesh(&f.tables(None), &region);
    let shifted = f.mesh(&f.tables(Some(Arc::new(EastJoins::default()))), &region);

    let before = up_quad(&baked.solid, 15.0, 5.0);
    let after = up_quad(&shifted.solid, 15.0, 5.0);
    let colours: std::collections::BTreeSet<_> = before.iter().map(|v| v.color).collect();
    assert!(colours.len() > 1, "the stone above darkens some corners");
    for (b, a) in before.iter().zip(&after) {
        assert_eq!(a.pos, b.pos);
        assert_eq!(a.color, b.color, "shade and ambient occlusion kept");
        assert_eq!(a.light, b.light);
        assert_eq!(b.layer & !OPAQUE_LAYER, f.casing as u16);
        assert_eq!(a.layer & !OPAQUE_LAYER, f.sheet as u16);
        let [u, v] = b.uv();
        let expected = [0.25 + u * 0.25, 0.25 + v * 0.25];
        let got = a.uv();
        assert!(
            (got[0] - expected[0]).abs() < 1e-4 && (got[1] - expected[1]).abs() < 1e-4,
            "{got:?} is {expected:?}"
        );
    }
    // Every other quad is as baked: same count, the rest identical.
    assert_eq!(shifted.solid.len(), baked.solid.len());
    let others = |m: &SectionMesh| -> Vec<_> {
        m.solid
            .chunks(4)
            .filter(|q| !q.iter().all(|v| v.pos[1] == 5.0 && v.pos[0] >= 15.0))
            .flat_map(|q| {
                q.iter()
                    .map(|v| (v.pos.map(f32::to_bits), v.uv, v.layer, v.color))
            })
            .collect()
    };
    assert_eq!(others(&shifted), others(&baked));
}

#[test]
fn a_chooser_reads_its_neighbour_across_a_chunk_border_and_is_asked_only_for_drawn_quads() {
    let f = fixture();
    for east_stone in [false, true] {
        let (centre, east) = world(&f, east_stone);
        let mut region = [[None; 3]; 3];
        region[1][1] = Some(&centre);
        region[1][2] = Some(&east);
        let chooser = Arc::new(EastJoins::default());
        let mesh = f.mesh(&f.tables(Some(chooser.clone())), &region);
        let layer = up_quad(&mesh.solid, 15.0, 5.0)[0].layer & !OPAQUE_LAYER;
        let want = if east_stone { f.sheet } else { f.casing };
        assert_eq!(layer, want as u16, "east stone {east_stone}");
        // Six faces of the upper stone and of the lower one, less the faces each hides: the
        // lower's east face when stone is beside it.
        let hidden = usize::from(east_stone);
        assert_eq!(chooser.asked.load(Ordering::Relaxed), 12 - hidden);
    }
}

#[test]
fn a_panicking_chooser_is_asked_no_more_and_its_quads_draw_as_baked() {
    let f = fixture();
    let (centre, east) = world(&f, true);
    let mut region = [[None; 3]; 3];
    region[1][1] = Some(&centre);
    region[1][2] = Some(&east);
    let baked = f.mesh(&f.tables(None), &region);
    let chooser = Arc::new(Panics(AtomicUsize::new(0)));
    let tables = f.tables(Some(chooser.clone()));
    for _ in 0..2 {
        let mesh = f.mesh(&tables, &region);
        assert_eq!(mesh.solid.len(), baked.solid.len());
        assert!(
            mesh.solid
                .iter()
                .zip(&baked.solid)
                .all(|(a, b)| a.uv == b.uv && a.layer == b.layer)
        );
    }
    assert_eq!(chooser.0.load(Ordering::Relaxed), 1);
    assert!(tables.sprite_shifts.slots[0].registration.failed());
}

#[test]
fn an_answer_moves_the_uvs_or_is_refused() {
    let layers = BTreeMap::from([
        ("minecraft:block/glass".to_owned(), 4),
        (SHEET.to_owned(), 9),
    ]);
    let whole = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    let shift = |sprite: &str, rect| SpriteShift {
        sprite: sprite.into(),
        rect,
    };
    // A quarter of the quad's sprite onto the right half of the target: u halves, v doubles.
    let quarter = [[0.0, 0.0], [0.0, 0.5], [0.5, 0.5], [0.5, 0.0]];
    assert_eq!(
        resolve(&layers, &shift(SHEET, [0.5, 0.0, 1.0, 1.0]), &quarter),
        Ok((9, [[0.5, 0.0], [0.5, 0.5], [0.75, 0.5], [0.75, 0.0]]))
    );
    // A name with no namespace is minecraft's.
    assert_eq!(
        resolve(&layers, &shift("block/glass", [0.0, 0.0, 1.0, 1.0]), &whole),
        Ok((4, whole))
    );
    // Flipped rectangles mirror the tile.
    assert_eq!(
        resolve(&layers, &shift(SHEET, [1.0, 0.0, 0.0, 1.0]), &whole)
            .unwrap()
            .1[0],
        [1.0, 0.0]
    );
    for refused in [
        shift("fixture:block/missing", [0.0, 0.0, 1.0, 1.0]),
        shift(SHEET, [0.0, 0.0, 1.5, 1.0]),
        shift(SHEET, [f32::NAN, 0.0, 1.0, 1.0]),
    ] {
        assert!(resolve(&layers, &refused, &whole).is_err(), "{refused:?}");
    }
}
