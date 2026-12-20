//! Creating, deleting, duplicating and reparenting nodes.
//!
//! Every operation here is a **pure function of the scene** rather than a method on
//! `EditorState`. That is what lets every rule below be tested without a renderer, an egui
//! context or a window — and the rules are where the bugs live: a duplicate that reuses an
//! id silently overwrites a node, and a reparent that allows a cycle makes the scene
//! unserialisable (the format's own `validate` would refuse to load what the editor just
//! saved).
//!
//! # Names
//!
//! New nodes take a unique name (`Cube`, `Cube 2`, `Cube 3`). The scene format allows
//! duplicates and only warns about them, but two rows called "Cube" in the hierarchy are
//! indistinguishable to the person clicking them, and the console logs the name.
//!
//! # Duplicates
//!
//! `Ctrl+D` copies the whole subtree, not the single node: duplicating a car without its
//! wheels produces two objects that look broken together. Ids are freshly assigned, the
//! parent links between copied nodes are preserved, and the copy is inserted as a sibling of
//! the original — with a small offset so it does not hide exactly behind it.

use giochi_engine_3d::scene::{
    CameraDesc, LightDesc, MaterialDesc, MeshSource, NodeTransform, Primitive, Scene, SceneNode,
    SceneNodeId,
};

use crate::editor::procedural::Preset;

/// What "create" can make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewNodeKind {
    /// A unit cube.
    Cube,
    /// A unit sphere.
    Sphere,
    /// A cylinder standing on Y.
    Cylinder,
    /// A cone with its apex up.
    Cone,
    /// A 4×4 plane on the floor.
    Plane,
    /// An empty, for grouping.
    Group,
    /// A directional light.
    Light,
    /// A camera.
    Camera,
}

/// Every kind, in the order the menu lists them.
pub const NEW_NODE_KINDS: [NewNodeKind; 8] = [
    NewNodeKind::Cube,
    NewNodeKind::Sphere,
    NewNodeKind::Cylinder,
    NewNodeKind::Cone,
    NewNodeKind::Plane,
    NewNodeKind::Group,
    NewNodeKind::Light,
    NewNodeKind::Camera,
];

impl NewNodeKind {
    /// The menu label, which is also the base of the node's name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cube => "Cube",
            Self::Sphere => "Sphere",
            Self::Cylinder => "Cylinder",
            Self::Cone => "Cone",
            Self::Plane => "Plane",
            Self::Group => "Group",
            Self::Light => "Light",
            Self::Camera => "Camera",
        }
    }

    /// The icon the hierarchy uses for it.
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Cube | Self::Sphere | Self::Cylinder | Self::Cone | Self::Plane => "mesh",
            Self::Group => "group",
            Self::Light => "light",
            Self::Camera => "camera",
        }
    }

    /// The node itself, before it is added, so the caller can adjust it first.
    pub fn node(self) -> SceneNode {
        let mut node = SceneNode::new(SceneNodeId::new(0), self.label());
        match self {
            Self::Cube => {
                node.mesh = Some(MeshSource::Primitive(Primitive::Cube { size: 1.0 }));
                // On the floor rather than half-buried in it: a cube created at the origin
                // with its centre at y = 0 is the first thing every user then fixes by hand.
                node.transform.position = [0.0, 0.5, 0.0];
            }
            Self::Sphere => {
                node.mesh = Some(MeshSource::Primitive(Primitive::Sphere {
                    radius: 0.5,
                    rings: 16,
                    segments: 24,
                }));
                node.transform.position = [0.0, 0.5, 0.0];
            }
            Self::Cylinder => {
                node.mesh = Some(MeshSource::Primitive(Primitive::Cylinder {
                    radius: 0.5,
                    height: 1.0,
                    segments: 24,
                }));
                node.transform.position = [0.0, 0.5, 0.0];
            }
            Self::Cone => {
                node.mesh = Some(MeshSource::Primitive(Primitive::Cone {
                    radius: 0.5,
                    height: 1.0,
                    segments: 24,
                }));
                node.transform.position = [0.0, 0.5, 0.0];
            }
            Self::Plane => {
                node.mesh = Some(MeshSource::Primitive(Primitive::Plane {
                    size: 4.0,
                    subdivisions: 1,
                }));
            }
            Self::Group => {}
            Self::Light => {
                node.light = Some(LightDesc::default());
                node.transform.position = [0.0, 4.0, 0.0];
            }
            Self::Camera => {
                node.camera = Some(CameraDesc::default());
                node.transform.position = [4.0, 3.0, 6.0];
            }
        }
        node
    }
}

/// A name not already taken in `scene`.
///
/// `base`, then `base 2`, `base 3`… A name that already ends in a number is not treated
/// specially: `Cube 2` copied gives `Cube 2 2`, which is ugly but unambiguous, and guessing
/// at "increment the trailing number" surprises more than it helps.
pub fn unique_name(scene: &Scene, base: &str) -> String {
    if !scene.nodes.iter().any(|node| node.name == base) {
        return base.to_owned();
    }
    let mut index = 2;
    loop {
        let candidate = format!("{base} {index}");
        if !scene.nodes.iter().any(|node| node.name == candidate) {
            return candidate;
        }
        index += 1;
    }
}

/// The node `kind` names, positioned at `position` relative to its parent and parented to
/// `parent`.
///
/// # Errors
///
/// Fails when `parent` is not in the scene — the one input the caller cannot check itself
/// after the `Scene` borrow has been taken.
pub fn create(
    scene: &mut Scene,
    kind: NewNodeKind,
    parent: Option<SceneNodeId>,
    position: Option<[f32; 3]>,
) -> Result<SceneNode, String> {
    if let Some(parent) = parent {
        if scene.node(parent).is_none() {
            return Err(format!("parent {parent} does not exist"));
        }
    }
    let mut node = kind.node();
    node.name = unique_name(scene, kind.label());
    node.parent = parent;
    if let Some(position) = position {
        node.transform.position = position;
    }
    Ok(scene.add_node(node))
}

/// Copies `id` and its whole subtree, returning the new ids (the copy first).
///
/// The copy is a sibling of the original: same parent, offset by `offset` in its parent's
/// space. An empty result means `id` was not in the scene.
pub fn duplicate(scene: &mut Scene, id: SceneNodeId, offset: [f32; 3]) -> Vec<SceneNodeId> {
    let Some(original) = scene.node(id).cloned() else {
        return Vec::new();
    };
    let members = scene.subtree(id);

    // Two passes: add the nodes so they all have ids, then fix the parent links. Doing it
    // in one pass would need the map to already contain a parent that has not been added
    // yet, and the subtree is ordered parents-first anyway, but the two passes make the
    // invariant explicit instead of relying on that ordering.
    let mut mapping: Vec<(SceneNodeId, SceneNodeId)> = Vec::with_capacity(members.len());
    for member in &members {
        let Some(node) = scene.node(*member) else {
            continue;
        };
        let mut copy = node.clone();
        copy.id = SceneNodeId::new(0);
        copy.name = unique_name(scene, &node.name);
        if *member != id {
            copy.parent = None;
        }
        let stored = scene.add_node(copy);
        mapping.push((*member, stored.id));
    }

    for (source, copy) in &mapping {
        if *source == id {
            continue;
        }
        let Some(original_parent) = scene.node(*source).map(|node| node.parent) else {
            continue;
        };
        let new_parent = original_parent.and_then(|parent| {
            mapping
                .iter()
                .find(|(from, _)| *from == parent)
                .map(|(_, to)| *to)
        });
        if let Some(mut node) = scene.node(*copy).cloned() {
            node.parent = new_parent;
            scene.replace_node(node);
        }
    }

    // The copy sits with the original, offset so both are visible.
    if let Some((_, root_copy)) = mapping.first().copied() {
        if let Some(mut node) = scene.node(root_copy).cloned() {
            node.parent = original.parent;
            node.transform.position = [
                original.transform.position[0] + offset[0],
                original.transform.position[1] + offset[1],
                original.transform.position[2] + offset[2],
            ];
            scene.replace_node(node);
        }
    }

    mapping.into_iter().map(|(_, to)| to).collect()
}

/// The ids that are not inside another selected node's subtree.
fn roots_of(scene: &Scene, ids: &[SceneNodeId]) -> Vec<SceneNodeId> {
    ids.iter()
        .copied()
        .filter(|id| scene.node(*id).is_some())
        .filter(|id| {
            !ids.iter()
                .any(|other| other != id && scene.subtree(*other).contains(id))
        })
        .collect()
}

/// Captures nodes and their subtrees, for the clipboard.
///
/// A node whose ancestor is also selected is skipped: its subtree is already in the copy.
/// The order is document order (parents before children), which is what [`paste`] needs.
pub fn copy(scene: &Scene, ids: &[SceneNodeId]) -> Vec<SceneNode> {
    let mut out = Vec::new();
    let mut seen: Vec<SceneNodeId> = Vec::new();
    for root in roots_of(scene, ids) {
        for member in scene.subtree(root) {
            if seen.contains(&member) {
                continue;
            }
            if let Some(node) = scene.node(member) {
                out.push(node.clone());
                seen.push(member);
            }
        }
    }
    out
}

/// Pastes nodes captured by [`copy`] back into `scene`, with fresh ids and unique names.
///
/// A node whose parent was outside the copied set becomes a root. The copied roots are
/// offset by `offset` so a paste does not hide exactly behind the original. Returns the new
/// ids in the order the nodes were added.
pub fn paste(scene: &mut Scene, clipboard: &[SceneNode], offset: [f32; 3]) -> Vec<SceneNodeId> {
    let mut mapping: Vec<(SceneNodeId, SceneNodeId)> = Vec::with_capacity(clipboard.len());
    for node in clipboard {
        let parent_copied = node
            .parent
            .is_some_and(|parent| clipboard.iter().any(|other| other.id == parent));
        let mut copy = node.clone();
        copy.id = SceneNodeId::new(0);
        copy.parent = None;
        copy.name = unique_name(scene, &node.name);
        if !parent_copied {
            copy.transform.position = [
                node.transform.position[0] + offset[0],
                node.transform.position[1] + offset[1],
                node.transform.position[2] + offset[2],
            ];
        }
        let stored = scene.add_node(copy);
        mapping.push((node.id, stored.id));
    }

    for node in clipboard {
        let Some(new_id) = mapping
            .iter()
            .find(|(from, _)| *from == node.id)
            .map(|(_, to)| *to)
        else {
            continue;
        };
        let parent = node.parent.and_then(|parent| {
            mapping
                .iter()
                .find(|(from, _)| *from == parent)
                .map(|(_, to)| *to)
        });
        if let Some(mut stored) = scene.node(new_id).cloned() {
            if stored.parent != parent {
                stored.parent = parent;
                scene.replace_node(stored);
            }
        }
    }

    mapping.into_iter().map(|(_, to)| to).collect()
}

/// Deletes every node in `ids`, plus their subtrees. Returns how many nodes went away.
///
/// A node whose ancestor is also in `ids` is skipped: `remove_node` already took it, and
/// asking twice would count it twice and, worse, look for a node that no longer exists.
pub fn delete(scene: &mut Scene, ids: &[SceneNodeId]) -> usize {
    let mut removed = 0;
    let mut gone: Vec<SceneNodeId> = Vec::new();
    for id in ids {
        if gone.contains(id) {
            continue;
        }
        let subtree = scene.subtree(*id);
        if subtree.is_empty() {
            continue;
        }
        removed += scene.remove_node(*id);
        gone.extend(subtree);
    }
    removed
}

/// Moves `id` under `new_parent` (or to the root when `None`).
///
/// The transform is preserved **as a local transform**: the node keeps its numbers, so
/// re-parenting an object does not teleport it — unless the new parent has a transform, in
/// which case the object moves with it, exactly as a child should.
///
/// # Errors
///
/// - the node or the new parent is not in the scene;
/// - `new_parent` is `id` itself;
/// - `new_parent` is a descendant of `id`, which would make a cycle: the scene would still
///   render (the tree walk would loop forever) and could not be saved and reloaded.
pub fn reparent(
    scene: &mut Scene,
    id: SceneNodeId,
    new_parent: Option<SceneNodeId>,
) -> Result<(), String> {
    if scene.node(id).is_none() {
        return Err(format!("node {id} does not exist"));
    }
    if let Some(parent) = new_parent {
        if parent == id {
            return Err("a node cannot be its own parent".to_owned());
        }
        if scene.node(parent).is_none() {
            return Err(format!("parent {parent} does not exist"));
        }
        if scene.subtree(id).contains(&parent) {
            return Err("that would put the node inside itself".to_owned());
        }
    }
    let Some(mut node) = scene.node(id).cloned() else {
        return Err(format!("node {id} does not exist"));
    };
    if node.parent == new_parent {
        return Ok(());
    }
    node.parent = new_parent;
    scene.replace_node(node);
    Ok(())
}

/// `true` when `candidate` may become `id`'s parent. The hierarchy panel greys out rows
/// with this, so the user is not offered a drop that would be refused.
pub fn can_parent(scene: &Scene, id: SceneNodeId, candidate: SceneNodeId) -> bool {
    candidate != id && !scene.subtree(id).contains(&candidate) && scene.node(candidate).is_some()
}

/// A node's depth from the root, for indenting a list or for a status line.
pub fn depth(scene: &Scene, id: SceneNodeId) -> usize {
    let mut depth = 0;
    let mut current = scene.node(id).and_then(|node| node.parent);
    while let Some(parent) = current {
        depth += 1;
        if depth > scene.nodes.len() {
            break;
        }
        current = scene.node(parent).and_then(|node| node.parent);
    }
    depth
}

/// A transform with a unit scale and no rotation, for a caller that only wants a position.
pub fn at(position: [f32; 3]) -> NodeTransform {
    NodeTransform {
        position,
        ..NodeTransform::default()
    }
}

// ---- Material showcase -------------------------------------------------------

/// A showcase object the create menu offers: several nodes built together as one
/// editable object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowcaseKind {
    /// A sphere split into four quadrant materials (metal, weave, linen, wood).
    MaterialSphere,
    /// A sphere studded with glass-like droplets.
    DropletSphere,
}

impl ShowcaseKind {
    /// Every kind, in the order the menu lists them.
    pub const ALL: [ShowcaseKind; 2] = [ShowcaseKind::MaterialSphere, ShowcaseKind::DropletSphere];

    /// The menu label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::MaterialSphere => "Material Sphere (4 quadrants)",
            Self::DropletSphere => "Droplet Sphere",
        }
    }

    /// The mouse-over description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::MaterialSphere => {
                "A sphere with four materials — brushed metal, jute weave, linen and \
                 cracked wood — and the procedural textures that give them their look"
            }
            Self::DropletSphere => {
                "A sphere studded with glass-like droplets, scattered by a Fibonacci \
                 distribution biased to the equator and the top"
            }
        }
    }
}

/// One quadrant of the material showcase sphere: the quadrant's material, with the
/// procedural texture it uses when the project can hold one.
#[derive(Debug, Clone, PartialEq)]
pub struct QuadrantMaterial {
    /// Which quarter of the sphere.
    pub quadrant: giochi_engine_3d::mesh::SphereQuadrant,
    /// The material.
    pub material: MaterialDesc,
    /// The procedural texture the quadrant wants.
    pub preset: Preset,
}

/// The four materials of a material showcase sphere, matching the target spec:
/// dark brushed metal, jute weave, light linen and cracked wood.
pub fn showcase_materials() -> [QuadrantMaterial; 4] {
    let coat = giochi_engine_3d::scene::ClearcoatDesc {
        enabled: true,
        weight: 1.0,
        roughness: 0.04,
        ior: 1.52,
    };
    [
        QuadrantMaterial {
            quadrant: giochi_engine_3d::mesh::SphereQuadrant::TopLeft,
            material: MaterialDesc {
                base_color: [0.16, 0.17, 0.19, 1.0],
                specular: 0.65,
                metallic: 0.9,
                roughness: 0.28,
                // Brushed metal: the highlight stretches along the surface tangent, and
                // the lacquer coat sits on top of it.
                anisotropy: 0.6,
                clearcoat: coat.clone(),
                ..MaterialDesc::default()
            },
            preset: Preset::BrushedMetal,
        },
        QuadrantMaterial {
            quadrant: giochi_engine_3d::mesh::SphereQuadrant::TopRight,
            material: MaterialDesc {
                base_color: [0.72, 0.62, 0.45, 1.0],
                specular: 0.25,
                metallic: 0.0,
                roughness: 0.75,
                clearcoat: coat.clone(),
                ..MaterialDesc::default()
            },
            preset: Preset::Weave,
        },
        QuadrantMaterial {
            quadrant: giochi_engine_3d::mesh::SphereQuadrant::BottomLeft,
            material: MaterialDesc {
                base_color: [0.92, 0.90, 0.84, 1.0],
                specular: 0.2,
                metallic: 0.0,
                roughness: 0.82,
                clearcoat: coat.clone(),
                ..MaterialDesc::default()
            },
            preset: Preset::Linen,
        },
        QuadrantMaterial {
            quadrant: giochi_engine_3d::mesh::SphereQuadrant::BottomRight,
            material: MaterialDesc {
                base_color: [0.60, 0.42, 0.26, 1.0],
                specular: 0.3,
                metallic: 0.0,
                roughness: 0.55,
                clearcoat: coat,
                ..MaterialDesc::default()
            },
            preset: Preset::Wood,
        },
    ]
}

/// Nodes of a composite showcase object: a root and its children.
///
/// The children carry no `parent` yet: the builder runs before the scene assigns ids, so
/// the caller links them to the inserted root (`EditorState::create_showcase`).
#[derive(Debug, Clone, PartialEq)]
pub struct ShowcaseNodes {
    /// The group (or base sphere) that owns the rest.
    pub root: SceneNode,
    /// The children, to be added under `root`.
    pub children: Vec<SceneNode>,
}

/// The nodes of a material showcase sphere: a group and the four quadrant children.
///
/// `textures` maps a preset to the path a scene stores for it (relative to the project
/// root); `None` draws flat colours, which is what happens without a project to write
/// the files into.
pub fn material_sphere_nodes(
    scene: &Scene,
    textures: Option<&std::collections::HashMap<Preset, String>>,
) -> ShowcaseNodes {
    let mut group = SceneNode::new(SceneNodeId::new(0), "Material Sphere");
    group.name = unique_name(scene, &group.name);

    let mut children = Vec::new();
    for quadrant in showcase_materials() {
        let mut node = SceneNode::new(SceneNodeId::new(0), quadrant.preset_name());
        node.name = unique_name(scene, &node.name);
        node.mesh = Some(MeshSource::Primitive(Primitive::SphereQuadrant {
            radius: 1.0,
            rings: 32,
            segments: 64,
            quadrant: quadrant.quadrant,
        }));
        node.material = quadrant.material.clone();
        if let Some(texture) = textures.and_then(|map| map.get(&quadrant.preset)) {
            node.material.texture = Some(texture.clone());
        }
        children.push(node);
    }
    ShowcaseNodes {
        root: group,
        children,
    }
}

impl QuadrantMaterial {
    /// The node name the quadrant gets, from its preset.
    fn preset_name(&self) -> &'static str {
        match self.preset {
            Preset::BrushedMetal => "Brushed Metal",
            Preset::Weave => "Jute Weave",
            Preset::Linen => "Linen",
            Preset::Wood => "Cracked Wood",
            Preset::RadialGradient | Preset::SoftShadow => "Quadrant",
        }
    }
}

/// How many droplets the droplet sphere scatters.
pub const DROPLET_COUNT: usize = 22;
/// The smallest droplet radius.
pub const DROPLET_RADIUS_MIN: f32 = 0.025;
/// The largest droplet radius.
pub const DROPLET_RADIUS_MAX: f32 = 0.09;
/// How deep a droplet sits in the base sphere, so it is embedded rather than perched.
pub const DROPLET_EMBED_DEPTH: f32 = 0.015;
/// The base sphere's radius.
pub const DROPLET_BASE_RADIUS: f32 = 1.0;

/// Where the droplets sit: `(direction, radius)` pairs on the unit sphere.
///
/// The distribution is a Fibonacci sphere — the golden-angle spiral, which spreads N
/// points evenly without clustering at the poles — with half the droplets biased toward
/// the equator and half toward the top, as a showcase wants: a ring of beads around the
/// middle and a crown at the top.
pub fn droplet_placements(count: usize) -> Vec<([f32; 3], f32)> {
    let golden_angle = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    let mut placements = Vec::with_capacity(count);
    for index in 0..count {
        let t = (index as f32 + 0.5) / count as f32;
        let mut y = 1.0 - 2.0 * t;
        // Half the droplets hug the equator, half climb toward the top. The second
        // half takes the absolute value, so "top" is the top — the sign of `y` alone
        // would scatter them onto both poles.
        if index % 2 == 0 {
            y *= 0.18;
        } else {
            y = y.abs() * 0.55 + 0.45;
        }
        let radius_xy = (1.0 - y * y).max(0.0).sqrt();
        let theta = golden_angle * index as f32;
        let direction = [radius_xy * theta.cos(), y, radius_xy * theta.sin()];
        let radius = DROPLET_RADIUS_MIN + (DROPLET_RADIUS_MAX - DROPLET_RADIUS_MIN) * t;
        placements.push((direction, radius));
    }
    placements
}

/// The nodes of a droplet sphere: the base sphere as root and the droplets as its
/// children, each embedded in the surface with a glass-like material.
pub fn droplet_sphere_nodes(scene: &Scene, count: usize) -> ShowcaseNodes {
    let mut base = SceneNode::new(SceneNodeId::new(0), "Droplet Sphere");
    base.name = unique_name(scene, &base.name);
    base.mesh = Some(MeshSource::Primitive(Primitive::Sphere {
        radius: DROPLET_BASE_RADIUS,
        rings: 64,
        segments: 96,
    }));
    base.material = MaterialDesc {
        base_color: [0.85, 0.87, 0.90, 1.0],
        specular: 0.3,
        roughness: 0.4,
        ..MaterialDesc::default()
    };

    let mut children = Vec::new();
    for (index, (direction, radius)) in droplet_placements(count).into_iter().enumerate() {
        let mut droplet = SceneNode::new(SceneNodeId::new(0), format!("Droplet {index}"));
        droplet.mesh = Some(MeshSource::Primitive(Primitive::Sphere {
            radius,
            rings: 12,
            segments: 16,
        }));
        // Dielectric water: the studio shader refracts the procedural studio
        // environment through the droplet (`transmission` 1.0, water `ior` 1.33), and
        // the mirror-tight roughness keeps the highlight small. Without the studio
        // shader it still reads as wet glass through the highlight alone.
        droplet.material = MaterialDesc {
            base_color: [0.78, 0.86, 0.95, 1.0],
            specular: 1.0,
            roughness: 0.04,
            transmission: 1.0,
            ior: 1.33,
            ..MaterialDesc::default()
        };
        // The centre sits just below the surface, so the droplet is embedded.
        let centre = DROPLET_BASE_RADIUS + radius - DROPLET_EMBED_DEPTH;
        droplet.transform.position = [
            direction[0] * centre,
            direction[1] * centre,
            direction[2] * centre,
        ];
        children.push(droplet);
    }
    ShowcaseNodes {
        root: base,
        children,
    }
}

/// Writes the showcase's procedural textures into `assets/textures/procedural/` and
/// returns the relative path each preset maps to. Existing files are reused, so
/// generating the same showcase twice does not spam copies.
pub fn ensure_showcase_textures(
    project: &crate::project::Project,
) -> Result<std::collections::HashMap<Preset, String>, String> {
    let folder = project.assets_dir().join("textures").join("procedural");
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;

    let mut paths = std::collections::HashMap::new();
    for preset in [
        Preset::BrushedMetal,
        Preset::Weave,
        Preset::Linen,
        Preset::Wood,
    ] {
        let path = folder.join(preset.file_name());
        if !path.exists() {
            std::fs::write(&path, preset.generate().bytes)
                .map_err(|error| format!("{}: {error}", path.display()))?;
        }
        let relative = project.relative_to_root(&path).replace('\\', "/");
        paths.insert(preset, relative);
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        let mut scene = Scene::new("edit");
        let mut root = SceneNode::new(SceneNodeId::new(0), "Root");
        root.mesh = Some(MeshSource::Primitive(Primitive::Cube { size: 1.0 }));
        let root_id = scene.add_node(root).id;
        let mut child = SceneNode::new(SceneNodeId::new(0), "Child");
        child.parent = Some(root_id);
        child.mesh = Some(MeshSource::Primitive(Primitive::Sphere {
            radius: 0.5,
            rings: 8,
            segments: 8,
        }));
        scene.add_node(child);
        let child_id = scene.nodes[1].id;
        let mut grandchild = SceneNode::new(SceneNodeId::new(0), "Grandchild");
        grandchild.parent = Some(child_id);
        scene.add_node(grandchild);
        scene
    }

    #[test]
    fn a_new_node_gets_a_unique_name() {
        let mut scene = scene();
        let first = create(&mut scene, NewNodeKind::Cube, None, Some([0.0; 3])).expect("created");
        assert_eq!(first.name, "Cube");
        let second = create(&mut scene, NewNodeKind::Cube, None, Some([0.0; 3])).expect("created");
        assert_eq!(second.name, "Cube 2");
        assert_ne!(first.id, second.id);
        assert_eq!(scene.nodes.len(), 5);
    }

    #[test]
    fn each_kind_creates_the_thing_it_names() {
        let mut scene = Scene::new("kinds");
        for kind in NEW_NODE_KINDS {
            let node = create(&mut scene, kind, None, Some([1.0, 2.0, 3.0])).expect("created");
            assert_eq!(node.transform.position, [1.0, 2.0, 3.0]);
            match kind {
                NewNodeKind::Cube
                | NewNodeKind::Sphere
                | NewNodeKind::Cylinder
                | NewNodeKind::Cone
                | NewNodeKind::Plane => {
                    assert!(node.is_mesh(), "{kind:?} should be a mesh");
                }
                NewNodeKind::Group => {
                    assert!(!node.is_mesh() && !node.is_light() && !node.is_camera());
                    assert_eq!(node.kind(), "group");
                }
                NewNodeKind::Light => assert!(node.is_light()),
                NewNodeKind::Camera => assert!(node.is_camera()),
            }
        }
    }

    #[test]
    fn a_mesh_is_created_on_the_floor_not_buried_in_it() {
        let mut scene = Scene::new("floor");
        let cube = create(&mut scene, NewNodeKind::Cube, None, None).expect("created");
        let (min, _) = cube.transform.aabb();
        assert!(min[1] >= -1e-6, "the cube's bottom sits on y = 0: {min:?}");
    }

    #[test]
    fn creating_under_a_missing_parent_is_refused() {
        let mut scene = scene();
        let error = create(
            &mut scene,
            NewNodeKind::Cube,
            Some(SceneNodeId(99)),
            Some([0.0; 3]),
        );
        assert!(error.is_err());
    }

    #[test]
    fn creating_under_a_parent_links_to_it() {
        let mut scene = scene();
        let child = create(
            &mut scene,
            NewNodeKind::Group,
            Some(SceneNodeId(1)),
            Some([0.0; 3]),
        )
        .expect("created");
        assert_eq!(child.parent, Some(SceneNodeId(1)));
        assert_eq!(scene.subtree(SceneNodeId(1)).len(), 4);
    }

    #[test]
    fn duplicating_copies_the_whole_subtree_with_new_ids() {
        let mut scene = scene();
        let before = scene.nodes.len();
        let copies = duplicate(&mut scene, SceneNodeId(1), [1.0, 0.0, 0.0]);
        assert_eq!(copies.len(), 3, "the node, its child and its grandchild");
        assert_eq!(scene.nodes.len(), before + 3);

        // Every id is new and every name is unique.
        for (index, copy) in copies.iter().enumerate() {
            assert!(scene.node(*copy).is_some(), "copy {index} is in the scene");
        }
        let mut names: Vec<&str> = scene.nodes.iter().map(|node| node.name.as_str()).collect();
        let count = names.len();
        names.dedup();
        names.sort_unstable();
        names.dedup();
        let unique = names.len();
        assert_eq!(unique, count, "all {count} names are distinct");

        // The structure came along: the copies keep their internal parenting and the root
        // copy is a sibling of the original.
        let root_copy = copies[0];
        let child_copy = copies[1];
        let grandchild_copy = copies[2];
        assert_eq!(scene.node(root_copy).expect("root copy").parent, None);
        assert_eq!(
            scene.node(child_copy).expect("child copy").parent,
            Some(root_copy)
        );
        assert_eq!(
            scene.node(grandchild_copy).expect("grandchild copy").parent,
            Some(child_copy)
        );

        // And it is offset, not on top of the original.
        let original = scene.node(SceneNodeId(1)).expect("original");
        let copy = scene.node(root_copy).expect("root copy");
        assert_eq!(
            copy.transform.position[0],
            original.transform.position[0] + 1.0
        );
        assert_eq!(copy.transform.position[1], original.transform.position[1]);
    }

    #[test]
    fn duplicating_a_missing_node_does_nothing() {
        let mut scene = scene();
        let before = scene.nodes.len();
        assert!(duplicate(&mut scene, SceneNodeId(99), [1.0, 0.0, 0.0]).is_empty());
        assert_eq!(scene.nodes.len(), before);
    }

    #[test]
    fn duplicating_a_child_keeps_it_under_the_same_parent() {
        let mut scene = scene();
        let copies = duplicate(&mut scene, SceneNodeId(2), [0.0, 1.0, 0.0]);
        assert!(!copies.is_empty());
        assert_eq!(
            scene.node(copies[0]).expect("copy").parent,
            Some(SceneNodeId(1))
        );
    }

    #[test]
    fn deleting_removes_the_subtree_and_counts_it_once() {
        let mut scene = scene();
        // Asking for the parent and the child at once must not count the child twice.
        let removed = delete(&mut scene, &[SceneNodeId(1), SceneNodeId(2)]);
        assert_eq!(removed, 3);
        assert!(scene.nodes.is_empty());
    }

    #[test]
    fn deleting_a_missing_node_is_harmless() {
        let mut scene = scene();
        let before = scene.nodes.len();
        assert_eq!(delete(&mut scene, &[SceneNodeId(99)]), 0);
        assert_eq!(scene.nodes.len(), before);
    }

    #[test]
    fn reparenting_moves_the_node_and_keeps_its_numbers() {
        let mut scene = scene();
        let before = scene.node(SceneNodeId(3)).expect("grandchild").transform;
        reparent(&mut scene, SceneNodeId(3), Some(SceneNodeId(1))).expect("reparented");
        let node = scene.node(SceneNodeId(3)).expect("grandchild");
        assert_eq!(node.parent, Some(SceneNodeId(1)));
        assert_eq!(node.transform, before, "re-parenting is not a move");
        // …and back to the root.
        reparent(&mut scene, SceneNodeId(3), None).expect("reparented");
        assert_eq!(scene.node(SceneNodeId(3)).expect("grandchild").parent, None);
    }

    #[test]
    fn reparenting_into_yourself_is_refused() {
        let mut scene = scene();
        assert!(reparent(&mut scene, SceneNodeId(1), Some(SceneNodeId(1))).is_err());
        assert!(reparent(&mut scene, SceneNodeId(1), Some(SceneNodeId(2))).is_err());
        // Nothing was changed by the refusals.
        assert_eq!(scene.node(SceneNodeId(1)).expect("root").parent, None);
        assert_eq!(
            scene.node(SceneNodeId(2)).expect("child").parent,
            Some(SceneNodeId(1))
        );
    }

    #[test]
    fn reparenting_under_a_missing_parent_is_refused() {
        let mut scene = scene();
        assert!(reparent(&mut scene, SceneNodeId(2), Some(SceneNodeId(99))).is_err());
        assert!(reparent(&mut scene, SceneNodeId(99), None).is_err());
    }

    #[test]
    fn a_node_can_be_dropped_where_a_cycle_would_not_appear() {
        let scene = scene();
        // A leaf may be dropped onto anything above it.
        assert!(can_parent(&scene, SceneNodeId(3), SceneNodeId(2)));
        assert!(can_parent(&scene, SceneNodeId(3), SceneNodeId(1)));
        // A node may not be dropped onto itself or onto its own descendants.
        assert!(!can_parent(&scene, SceneNodeId(1), SceneNodeId(1)));
        assert!(!can_parent(&scene, SceneNodeId(1), SceneNodeId(2)));
        assert!(!can_parent(&scene, SceneNodeId(1), SceneNodeId(3)));
        // …and not onto something that is not there.
        assert!(!can_parent(&scene, SceneNodeId(1), SceneNodeId(99)));
    }

    #[test]
    fn depth_counts_the_way_the_tree_indents() {
        let scene = scene();
        assert_eq!(depth(&scene, SceneNodeId(1)), 0);
        assert_eq!(depth(&scene, SceneNodeId(2)), 1);
        assert_eq!(depth(&scene, SceneNodeId(3)), 2);
    }

    #[test]
    fn a_material_sphere_is_a_group_of_four_quadrants() {
        let scene = Scene::new("showcase");
        let nodes = material_sphere_nodes(&scene, None);
        assert_eq!(nodes.children.len(), 4, "four quadrants under one group");

        let group = &nodes.root;
        assert_eq!(group.kind(), "group");
        for quadrant in &nodes.children {
            assert_eq!(
                quadrant.parent, None,
                "the caller links the children once the scene has assigned ids"
            );
            let Some(MeshSource::Primitive(Primitive::SphereQuadrant {
                radius,
                rings,
                segments,
                ..
            })) = quadrant.mesh
            else {
                panic!("a quadrant node has a quadrant mesh");
            };
            assert_eq!((radius, rings, segments), (1.0, 32, 64));
            assert!(
                quadrant.material.texture.is_none(),
                "no textures without files"
            );
        }

        // The four quadrants are distinct and the metals differ from the fabrics.
        let metallic = nodes.children[0].material.metallic;
        assert!(metallic > 0.8, "the metal is metal");
        assert_eq!(nodes.children[1].material.metallic, 0.0, "the weave is not");

        // The showcase coat: enabled on every quadrant with the spec's 1.52 IOR and
        // 0.04 roughness, and anisotropy on the brushed metal only.
        for quadrant in &nodes.children {
            assert!(
                quadrant.material.clearcoat.enabled,
                "{} lost its clearcoat",
                quadrant.name
            );
            assert_eq!(quadrant.material.clearcoat.weight, 1.0);
            assert_eq!(quadrant.material.clearcoat.roughness, 0.04);
            assert_eq!(quadrant.material.clearcoat.ior, 1.52);
        }
        assert_eq!(
            nodes.children[0].material.anisotropy, 0.6,
            "the metal is brushed"
        );
        assert_eq!(nodes.children[1].material.anisotropy, 0.0);
        assert!(nodes.children[0].material.to_shading().clearcoat > 0.0);
        assert!(nodes.children[0].material.to_shading().anisotropy > 0.0);
        assert_eq!(nodes.children[0].material.to_shading().clearcoat_ior, 1.52);
    }

    #[test]
    fn the_showcase_textures_land_in_the_materials() {
        let mut scene = Scene::new("showcase");
        let textures: std::collections::HashMap<Preset, String> = [
            (
                Preset::BrushedMetal,
                "assets/textures/procedural/brushed_metal.bmp".to_owned(),
            ),
            (
                Preset::Weave,
                "assets/textures/procedural/weave.bmp".to_owned(),
            ),
            (
                Preset::Linen,
                "assets/textures/procedural/linen.bmp".to_owned(),
            ),
            (
                Preset::Wood,
                "assets/textures/procedural/wood.bmp".to_owned(),
            ),
        ]
        .into();
        let nodes = material_sphere_nodes(&scene, Some(&textures));
        let _ = scene.add_node(nodes.root.clone());
        let paths: Vec<&str> = nodes
            .children
            .iter()
            .map(|node| node.material.texture.as_deref().expect("texture"))
            .collect();
        assert_eq!(paths.len(), 4);
        assert!(paths
            .iter()
            .all(|path| path.starts_with("assets/textures/procedural/")));
        assert_eq!(paths[0], "assets/textures/procedural/brushed_metal.bmp");
    }

    #[test]
    fn droplets_sit_on_the_surface_with_the_requested_sizes() {
        let placements = droplet_placements(DROPLET_COUNT);
        assert_eq!(placements.len(), DROPLET_COUNT);
        for (direction, radius) in &placements {
            let length = (direction[0] * direction[0]
                + direction[1] * direction[1]
                + direction[2] * direction[2])
                .sqrt();
            assert!((length - 1.0).abs() < 1e-4, "unit direction, got {length}");
            assert!(
                (*radius - DROPLET_RADIUS_MIN).abs() < 1e-6
                    || (*radius >= DROPLET_RADIUS_MIN && *radius <= DROPLET_RADIUS_MAX),
                "radius in range: {radius}"
            );
        }
        // The bias: even indexes hug the equator, odd ones climb toward the top.
        let near_equator = placements
            .iter()
            .step_by(2)
            .filter(|(direction, _)| direction[1].abs() < 0.35)
            .count();
        let near_top = placements
            .iter()
            .skip(1)
            .step_by(2)
            .filter(|(direction, _)| direction[1] > 0.6)
            .count();
        assert!(near_equator >= 8, "{near_equator} equator droplets");
        assert!(near_top >= 8, "{near_top} top droplets");
    }

    #[test]
    fn a_droplet_sphere_is_a_base_with_embedded_droplets() {
        let scene = Scene::new("droplets");
        let nodes = droplet_sphere_nodes(&scene, 6);
        assert_eq!(nodes.children.len(), 6);
        assert_eq!(nodes.root.name, "Droplet Sphere");
        for droplet in &nodes.children {
            assert_eq!(droplet.parent, None, "linked by create_showcase");
            let position = droplet.transform.position;
            let distance =
                (position[0] * position[0] + position[1] * position[1] + position[2] * position[2])
                    .sqrt();
            // Embedded: below the base radius plus the droplet's own radius.
            assert!(
                distance < DROPLET_BASE_RADIUS + DROPLET_RADIUS_MAX,
                "droplet centre at {distance} is floating"
            );
            assert!(
                distance > DROPLET_BASE_RADIUS * 0.9,
                "droplet centre at {distance} is buried"
            );
            // Dielectric water, not opaque paint: the studio shader refracts the studio
            // environment through it.
            assert_eq!(droplet.material.transmission, 1.0);
            assert_eq!(droplet.material.ior, 1.33);
            assert!(droplet.material.to_shading().transmission > 0.0);
            assert_eq!(droplet.material.to_shading().ior, 1.33);
        }
    }
}
