//! Physics: bodies, Dynamics Solvers, simulating and baking (one section
//! of `COMMANDS`, in table order; physics_commands.rs runs them). The map
//! has no physics commands: the names are Operandi's own placeholders.
use super::*;

const ITEM: JsonArg = jopt("item", "integer", "The item; default the selected items.");
const SHATTER_ARGS: &[JsonArg] = &[
    jopt("item", "integer", "The mesh; default the selected one."),
    jopt(
        "preset",
        "string",
        "A material to start from: glass, ceramic, ice, concrete or stone (pieces, pattern, break force and density); other arguments win.",
    ),
    jopt(
        "pieces",
        "integer",
        "How many pieces, 2 to 500; default 20.",
    ),
    jopt(
        "seed",
        "integer",
        "Another seed gives other pieces; default 1.",
    ),
    jopt(
        "pattern",
        "string",
        "uniform (default): pieces of about one size; impact: small pieces around impact, large ones away from it.",
    ),
    jopt(
        "impact",
        "any",
        "Where the impact pattern crowds its pieces: [x, y, z] in metres (world), or hit: where the mesh is first hit hard when the scene is simulated (sets pattern impact); default the mesh's middle.",
    ),
    jopt("glue", "boolean", "Bond neighbouring pieces; default true."),
    jopt(
        "breakForce",
        "any",
        "The bonds' Break Force: newtons of impact past the body's weight, or none to never break; default 500.",
    ),
    jopt(
        "minVolume",
        "number",
        "Leave out pieces smaller than this share of the mesh's volume, 0 to 0.5; default 0.0001.",
    ),
    jopt(
        "levels",
        "integer",
        "Secondary Shatter: 1 to 3; each level past the first breaks every piece again into subPieces bonded pieces, glued twice as strongly; default 1.",
    ),
    jopt(
        "subPieces",
        "integer",
        "How many pieces each piece breaks into on a deeper level, 2 to 50; default 6.",
    ),
    jopt(
        "crumbs",
        "integer",
        "Grains thrown off where a bond breaks (a Particles item with a Bond Breaks emitter), 0 to 1000; default 0 (none).",
    ),
];
const CLOTH_MAKE_ARGS: &[JsonArg] = &[
    jopt(
        "preset",
        "string",
        "cloth (default) or softBody: Keep Shape 0.5, stiffer bend and stretch.",
    ),
    ITEM,
];
const CLOTH_SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "enable, solver, mass, stretch, bend, strainLimit, tethers, pressure, drag, dragAlong, damping, gravityScale, collide, thickness, friction, selfCollide, substeps, shape or massPerLength.",
    ),
    jreq(
        "value",
        "any",
        "The new value: a number, on/off, or an item id (solver; none for the first). SI units: mass kg/m², stretch and bend m/N, thickness m; strainLimit and pressure 0 for off; shape (Keep Shape) 0 to 1, massPerLength kg/m for lines.",
    ),
    ITEM,
];
const CONTINUUM_MAKE_ARGS: &[JsonArg] = &[
    jopt(
        "type",
        "string",
        "sand (default), snow, soil, slurry (a thick liquid on the material-point solver) or liquid (the FLIP solver).",
    ),
    ITEM,
];
const CONTINUUM_SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "enable, solver, type, preset, resolution, domainMargin, domain, grow, velocity, gravityScale, collide, pushBodies, friction, frictionAngle, cohesion, stiffness, density, poissonRatio, criticalCompression, criticalStretch, hardening, bulkModulus, viscosity, splash, noSlip, openTop, apic, reseed, surfaceTension, narrowBand, cfl, maxSubsteps, method or iterations.",
    ),
    jreq(
        "value",
        "any",
        "The new value: a number, on/off, a type word, [x, y, z] (velocity), auto or [minX, minY, minZ, maxX, maxY, maxZ] (domain), or an item id (solver; none for the first). SI units: resolution and domainMargin m, frictionAngle degrees, cohesion and stiffness Pa (0 the material's own), density kg/m³ (0 the material's own), poissonRatio 0 to 0.49, criticalCompression and criticalStretch shares of 1 (snow), hardening (snow), bulkModulus Pa (slurry) (these five: own for the type's own value), viscosity Pa·s, surfaceTension N/m; splash 0 calm to 1 lively; narrowBand 0 (off) or 2 to 16 voxels; cfl 0.5 to 16 voxels a step and maxSubsteps 1 to 64 steps a frame (liquid); method mls or positionBased (sand, snow, soil, slurry); iterations 1 to 64 (positionBased). preset fills the type and every material value: drySand, gravel, fineSand, packedSnow, powderSnow, wetSnow, crustySnow, dampSoil, wetSand, clay, slurry, mud, honey or water.",
    ),
    ITEM,
];
const SURFACE_SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "enable, source, radius, voxelSize, reach, smoothing, useSizes or material.",
    ),
    jreq(
        "value",
        "any",
        "The new value: a number, on/off, an item id (source) or a material name. SI units: radius and voxelSize m; reach is a multiple of the radius (1 to 8); smoothing is a pass count (0 to 50).",
    ),
    ITEM,
];
const SMOKE_ADD_ARGS: &[JsonArg] = &[jopt(
    "position",
    "array",
    "[x, y, z] in metres (world) for the middle of the domain's floor; default under the selected item, else the origin.",
)];
const SMOKE_SOURCE_ARGS: &[JsonArg] = &[
    jopt(
        "type",
        "string",
        "smoke (default) or fire (fuel that burns).",
    ),
    ITEM,
];
const SMOKE_SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "enable, solver, voxelSize, size, buoyancy, weight, fade, cooling, swirl, collide, closedFloor, grow, ignition, burnRate, flameHeat, flameSmoke, substeps, cfl or maxSubsteps.",
    ),
    jreq(
        "value",
        "any",
        "The new value: a number, on/off, [x, y, z] (size, m), or an item id (solver; none for the first). voxelSize m; buoyancy m/s² per kelvin; weight m/s² per density; fade and cooling share lost per second; ignition and flameHeat kelvin; substeps the fewest and maxSubsteps the most steps a frame (1 to 64); cfl 0.5 to 16 voxels a step.",
    ),
    ITEM,
];
const SMOKE_SOURCE_SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "enable, domain, density, temperature, fuel, velocity, radius, thickness, start or end.",
    ),
    jreq(
        "value",
        "any",
        "The new value: a number, on/off, [x, y, z] (velocity, m/s in the item's space), an item id (domain; none for every domain), or a frame or auto (start, end). density and fuel per second, temperature kelvin above ambient, radius and thickness m.",
    ),
    ITEM,
];
const SMOKE_EXPORT_ARGS: &[JsonArg] = &[
    jreq(
        "folder",
        "string",
        "The folder the .vdb files go into, one subfolder per domain.",
    ),
    ITEM,
];
const CLOTH_PIN_ARGS: &[JsonArg] = &[
    jopt(
        "item",
        "integer",
        "The mesh; default the one whose points are selected.",
    ),
    jopt(
        "points",
        "array",
        "Point indices; default the selected points.",
    ),
    jopt("pinned", "boolean", "false unpins them; default true."),
];
const SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "type, shape, massMode, density, mass, friction, bounce, margin, velocity, spin, sleep, asleep (start asleep until hit), group, filter, size or solver.",
    ),
    jreq(
        "value",
        "any",
        "The new value: a word, a number, on/off, or [x, y, z] for velocity and spin. SI units (kg/m³, kg, m, m/s, rad/s); solver 0 is the scene's first solver.",
    ),
    ITEM,
];
const SOLVER_SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "enable, start, end, substeps, iterations, gravity, seed, checkpoint, method or compute.",
    ),
    jreq(
        "value",
        "any",
        "The new value; start and end take a frame or auto (the scene's time range), gravity [x, y, z] in m/s², method rapier or avbd, compute cpu or gpu (particles on the graphics card).",
    ),
    jopt(
        "item",
        "integer",
        "The solver; default the selected one, else the scene's first.",
    ),
];

const CONSTRAINT_ADD_ARGS: &[JsonArg] = &[
    jopt(
        "type",
        "string",
        "fixed (glue), ball, hinge, slider or spring; default fixed.",
    ),
    jopt(
        "bodyA",
        "integer",
        "The body that moves; default the first selected body.",
    ),
    jopt(
        "bodyB",
        "integer",
        "The body it is held to; default the second selected body, else the world.",
    ),
];
const CONSTRAINT_SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "type, bodyA, bodyB, limits, lower, upper, motor, motorSpeed, motorStrength, springEnd, restLength, stiffness, damping, breakForce, breakTorque or collide.",
    ),
    jreq(
        "value",
        "any",
        "The new value: a word, a number, on/off, an item id (bodyB 0 or world: the world) or [x, y, z] for springEnd. SI units (rad or m, rad/s or m/s, N·m or N, N/m); breakForce and breakTorque none or 0 never break, restLength auto keeps the start distance.",
    ),
    jopt(
        "item",
        "integer",
        "The constraint; default the selected ones.",
    ),
];

const FORCE_ADD_ARGS: &[JsonArg] = &[
    jopt(
        "type",
        "string",
        "directional, wind, radial, newton, drag, vortex or turbulence; default directional.",
    ),
    jopt(
        "position",
        "array",
        "Where it goes, [x, y, z] in metres; default the middle of the selection, else the origin.",
    ),
];
const FORCE_SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "type, strength, ignoreMass, speed, softening, spinDrag, inward, frequency, octaves, seed, falloff, falloffSize, curve, invert, bodies or enable.",
    ),
    jreq(
        "value",
        "any",
        "The new value: a word, a number, on/off, [x, y, z] for falloffSize, a list of body item ids (or all) for bodies. SI units: strength in N (m/s² with ignoreMass; wind 1/s), speed m/s, sizes m.",
    ),
    jopt("item", "integer", "The force; default the selected ones."),
];
const SHAPE_ARG: JsonArg = jopt(
    "type",
    "string",
    "point, sphere, box, disc, surface (a mesh's polygons), impacts (where bodies hit), hits or deaths (of particles), breaks (where constraints break); default point.",
);
const PARTICLES_ADD_ARGS: &[JsonArg] = &[
    SHAPE_ARG,
    jopt(
        "position",
        "array",
        "Where the emitter goes, [x, y, z] in metres; default the middle of the selection, else the origin.",
    ),
    jopt(
        "surface",
        "integer",
        "A surface emitter's mesh item; default the selected mesh.",
    ),
];
const EMITTER_ADD_ARGS: &[JsonArg] = &[
    SHAPE_ARG,
    jopt(
        "position",
        "array",
        "Where it goes, [x, y, z] in metres; default the middle of the selection, else the origin.",
    ),
    jopt(
        "surface",
        "integer",
        "A surface emitter's mesh item; default the selected mesh.",
    ),
    jopt(
        "system",
        "integer",
        "The Particles item it feeds; default the selected one, else the first.",
    ),
];
const PARTICLES_SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "enable, solver, radius, mass, drag, gravityScale, collide, bounce, friction, roll, dieOnHit, maxParticles, prototypes or seed.",
    ),
    jreq(
        "value",
        "any",
        "The new value: a number, on/off, or an item id (solver; none for the first). SI units: radius m, mass kg, drag 1/s.",
    ),
    jopt(
        "item",
        "integer",
        "The Particles item; default the selected ones.",
    ),
];
const EMITTER_SET_ARGS: &[JsonArg] = &[
    jreq(
        "attr",
        "string",
        "enable, system, type, size, surface, eventSystem, minImpulse, rate, burst, start, end, speed, speedRandom, spread, inherit, lifetime, lifetimeRandom, particleSize, sizeRandom, spin or randomRotation.",
    ),
    jreq(
        "value",
        "any",
        "The new value: a word, a number, on/off, [x, y, z] for size, an item id (none to clear), a frame or auto for start and end. Rate per second (per event for impacts, hits, deaths, breaks), speed m/s, spread degrees, lifetime s, spin rad/s.",
    ),
    jopt("item", "integer", "The emitter; default the selected ones."),
];

pub(super) const COMMANDS: &[Entry] = &[
    script("operandi.physics.makeDynamic", Items, "Makes the selected meshes and locators dynamic bodies the solver moves; adds a Dynamics Solver when the scene has none.")
        .on_editor(
            "Make the selected (or given) mesh and locator items dynamic rigid bodies, keeping the settings of items that already are bodies; adds a Dynamics Solver when the scene has none. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.makeDynamic"),
    script("operandi.physics.makeKinematic", Items, "Makes the selected items kinematic bodies: they follow their own animation and push dynamic bodies.")
        .on_editor(
            "Make the selected (or given) mesh and locator items kinematic rigid bodies: moved by their animation, never by the solver, pushing dynamic bodies. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.makeKinematic"),
    script("operandi.physics.makeCollider", Items, "Makes the selected items colliders: they never move and dynamic bodies hit them.")
        .on_editor(
            "Make the selected (or given) mesh and locator items static colliders that dynamic bodies hit. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.makeCollider"),
    script("operandi.physics.remove", Items, "Takes the physics body off the selected items.")
        .on_editor(
            "Remove the physics body from the selected (or given) items; they are ordinary items again. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.remove"),
    script("operandi.physics.set", Items, "Sets one physics body setting on the selected bodies.")
        .on_editor(
            "Set one setting of the selected (or given) physics bodies. One undo step.",
            SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.set attr:shape value:box"),
    script("operandi.physics.solver.add", Items, "Adds a Dynamics Solver item.")
        .on_editor(
            "Add a Dynamics Solver item and select it. One undo step.",
            &[],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.solver.add"),
    script("operandi.physics.solver.set", Items, "Sets one setting of a Dynamics Solver.")
        .on_editor(
            "Set one setting of a Dynamics Solver. One undo step.",
            SOLVER_SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.solver.set attr:substeps value:8"),
    script("operandi.physics.constraint.add", Items, "Adds a Dynamics Constraint between the two selected bodies, or one body and the world.")
        .on_editor(
            "Add a Dynamics Constraint (fixed, ball, hinge, slider or spring) joining body A to body B, or to the world when only one body is selected; it is placed between their centres with the world's axes (a hinge turns about its X axis) and selected. One undo step.",
            CONSTRAINT_ADD_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.constraint.add type:hinge"),
    script("operandi.physics.constraint.set", Items, "Sets one setting of the selected Dynamics Constraints.")
        .on_editor(
            "Set one setting of the selected (or given) Dynamics Constraints. One undo step.",
            CONSTRAINT_SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.constraint.set attr:breakForce value:5000"),
    script("operandi.physics.constraint.strength", Items, "Makes the selected bonds stronger or weaker, as much as the active falloff weighs each one.")
        .on_editor(
            "Multiply the Break Force and Break Torque of the selected bonds (or of every bond under or joined to the selected pieces or shattered group) by factor, as much as the active falloff weighs each bond's position: weight 1 takes the whole factor, weight 0 keeps the bond as it is. With no falloff every bond gets the whole factor. Reads Linear, Radial, Cylinder and Noise falloffs. One undo step.",
            &[ITEM, jreq("factor", "number", "What the break limits are multiplied by at full weight: below 1 weaker, above 1 stronger (0.001 to 1000).")],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.constraint.strength factor:0.25"),
    script("operandi.physics.glue", Items, "Glues the selected bodies that touch: a fixed constraint for each touching pair.")
        .on_editor(
            "Join every pair of the selected physics bodies whose bounding boxes touch (or are at most distance apart) with a fixed constraint; pairs glued already are skipped. One undo step.",
            &[jopt("distance", "number", "How far apart two bodies may be and still be glued, metres; default 0.001.")],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.glue"),
    script("operandi.physics.force.add", Items, "Adds a Dynamics Force (directional, wind, radial, newton, drag, vortex or turbulence) and selects it.")
        .on_editor(
            "Add a Dynamics Force of the given type at the middle of the selection (or position), its axis along world Y; it pushes every dynamic body of every solver until its falloff or body list says otherwise. One undo step.",
            FORCE_ADD_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.force.add type:wind"),
    script("operandi.physics.force.set", Items, "Sets one setting of the selected Dynamics Forces.")
        .on_editor(
            "Set one setting of the selected (or given) Dynamics Forces. One undo step.",
            FORCE_SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.force.set attr:falloff value:sphere"),
    script("operandi.physics.particles.add", Items, "Adds a Particles item with an emitter (point, sphere, box, disc, surface, impacts, hits, deaths or breaks) and selects it.")
        .on_editor(
            "Add a Particles item (its points are the simulated particles) and a Particle Emitter of the given type at the middle of the selection (or position), shooting along world Y; a surface emitter emits from the selected mesh. Adds a Dynamics Solver when the scene has none. One undo step.",
            PARTICLES_ADD_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.particles.add type:disc"),
    script("operandi.physics.particles.set", Items, "Sets one setting of the selected Particles items.")
        .on_editor(
            "Set one setting of the selected (or given) Particles items. One undo step.",
            PARTICLES_SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.particles.set attr:bounce value:0.6"),
    script("operandi.physics.particles.replicate", Items, "Puts a Replicator on the selected Particles item: a copy of a selected mesh on every particle.")
        .on_editor(
            "Add a Replicator whose Point Source is the selected (or given) Particles item and whose prototypes are the other selected meshes; with several, each particle picks one (the item's Prototypes is set to their number). Copies turn and scale with their particles. One undo step.",
            &[jopt("item", "integer", "The Particles item; default the selected one.")],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.particles.replicate"),
    script("operandi.physics.replicas.freeze", Items, "Writes where an Instancer's simulated copies are now into its Point Source and ends its physics.")
        .on_editor(
            "Freeze Simulation on the selected (or given) Instancers that are physics bodies: each copy's point takes the place and turn the copy has at the current frame (its random offsets stay), and the Instancer stops being a body. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.replicas.freeze"),
    script("operandi.physics.emitter.add", Items, "Adds a Particle Emitter feeding a Particles item and selects it.")
        .on_editor(
            "Add a Particle Emitter of the given type at the middle of the selection (or position), shooting along world Y, feeding the selected (or given, else the first) Particles item. One undo step.",
            EMITTER_ADD_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.emitter.add type:sphere"),
    script("operandi.physics.emitter.set", Items, "Sets one setting of the selected Particle Emitters.")
        .on_editor(
            "Set one setting of the selected (or given) Particle Emitters. One undo step.",
            EMITTER_SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.emitter.set attr:rate value:200"),
    script("operandi.physics.cloth.make", Items, "Makes the selected meshes cloth the solver moves; adds a Dynamics Solver when the scene has none.")
        .on_editor(
            "Make the selected (or given) meshes cloth: their polygons stretch, bend, fall and collide with the physics bodies, their lines (polylines, two-point polygons) hang as ropes, and points in their Pin map follow the item. preset:softBody starts them as soft bodies that keep their shape. Adds a Dynamics Solver when the scene has none. One undo step.",
            CLOTH_MAKE_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.cloth.make"),
    script("operandi.physics.cloth.remove", Items, "Takes the cloth off the selected meshes.")
        .on_editor(
            "Take the cloth settings off the selected (or given) meshes; their Pin maps stay. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.cloth.remove"),
    script("operandi.physics.cloth.set", Items, "Sets one setting of the selected cloth meshes.")
        .on_editor(
            "Set one setting of the selected (or given) cloth meshes. One undo step.",
            CLOTH_SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.cloth.set attr:pressure value:1.2"),
    script("operandi.physics.cloth.pin", Items, "Pins the selected points of a mesh (Pin map): they follow the item instead of the simulation.")
        .on_editor(
            "Pin (or with pinned:false unpin) the selected (or given) points of a mesh: weight 1 in its Pin weight map, which cloth reads. One undo step.",
            CLOTH_PIN_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.cloth.pin"),
    script("operandi.physics.cloth.freeze", Items, "Writes the simulated cloth at the current frame into its meshes and ends their cloth.")
        .on_editor(
            "Freeze Simulation on the selected (or given) cloth meshes: their points take the simulated shape at the current frame and the meshes stop being cloth. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.cloth.freeze"),
    script("operandi.physics.continuum.make", Items, "Makes the selected closed meshes sand, snow, soil or liquid that the solver fills them with; adds a Dynamics Solver when the scene has none.")
        .on_editor(
            "Make the selected (or given) closed meshes sand, snow, soil, slurry or liquid: at the solver's start frame their inside fills with material points (liquid: FLIP particles) that fall, pile, splash and collide with the physics bodies inside a box around the mesh. The simulated frames show the mesh as one point per grain, which a Replicator can instance. A mesh that already is one changes type. Adds a Dynamics Solver when the scene has none. One undo step.",
            CONTINUUM_MAKE_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.continuum.make type:sand"),
    script("operandi.physics.continuum.remove", Items, "Takes the sand, snow, soil or liquid off the selected meshes.")
        .on_editor(
            "Take the material settings off the selected (or given) meshes. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.continuum.remove"),
    script("operandi.physics.continuum.set", Items, "Sets one setting of the selected sand, snow, soil or liquid meshes.")
        .on_editor(
            "Set one setting of the selected (or given) sand, snow, soil or liquid meshes. One undo step.",
            CONTINUUM_SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.continuum.set attr:resolution value:0.03"),
    script("operandi.physics.shatter", Items, "Breaks the selected closed mesh into glued Voronoi pieces that come apart when hit hard enough.")
        .on_editor(
            "Shatter a closed mesh: Voronoi pieces of it (seeds placed evenly or crowded around an impact point) become Dynamic mesh items under a new group, and every two pieces that share a cut face are glued by a Fixed Dynamics Constraint with a Break Force. Cut faces get the material Shatter Inside. The mesh is hidden. Adds a Dynamics Solver when the scene has none. One undo step.",
            SHATTER_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.shatter pieces:30 pattern:impact"),
    script("operandi.physics.smoke.add", Items, "Adds a Smoke Domain: the box of air the solver fills with smoke and fire, shown as a VDB Volume.")
        .on_editor(
            "Add a Smoke Domain: a VDB Volume item whose box (Size wide and deep around it, Size high above it) the Dynamics Solver fills with smoke, heat and fire from the smoke sources. Every simulated frame is written as a .vdb file the volume shows. Adds a Dynamics Solver when the scene has none. One undo step.",
            SMOKE_ADD_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.smoke.add"),
    script("operandi.physics.smoke.export", Items, "Writes every simulated frame of the selected Smoke Domains as .vdb files.")
        .on_editor(
            "Write every simulated frame of the selected (or given, or every) Smoke Domain as an OpenVDB file sequence with density, temperature, flame and fuel grids: folder/<domain>/<domain>.0042.vdb. The scene doesn't change.",
            SMOKE_EXPORT_ARGS,
            crate::physics_commands::run,
        )
        .side_effect()
        .operandi()
        .example("operandi.physics.smoke.export folder:/tmp/smoke"),
    script("operandi.physics.smoke.remove", Items, "Takes the smoke settings off the selected domains and sources.")
        .on_editor(
            "Take the smoke settings off the selected (or given) Smoke Domains and sources; a domain stays a VDB Volume. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.smoke.remove"),
    script("operandi.physics.smoke.set", Items, "Sets one setting of the selected Smoke Domains.")
        .on_editor(
            "Set one setting of the selected (or given) Smoke Domains. One undo step.",
            SMOKE_SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.smoke.set attr:voxelSize value:0.04"),
    script("operandi.physics.smoke.source", Items, "Makes the selected meshes or locators smoke or fire sources.")
        .on_editor(
            "Make the selected (or given) meshes or locators smoke sources (type:fire: fuel that burns once hot). A mesh emits from a shell around its surface, a locator from a ball. Adds a Smoke Domain under the first when the scene has none, and a Dynamics Solver. One undo step.",
            SMOKE_SOURCE_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.smoke.source type:fire"),
    script("operandi.physics.smoke.sourceSet", Items, "Sets one setting of the selected smoke sources.")
        .on_editor(
            "Set one setting of the selected (or given) smoke and fire sources. One undo step.",
            SMOKE_SOURCE_SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.smoke.sourceSet attr:fuel value:2"),
    script("operandi.physics.surface.add", Items, "Adds a Particle Surface: a mesh that wraps the selected particles, liquid or sand in a closed, smooth surface at every frame.")
        .on_editor(
            "Add a Particle Surface around each selected (or given) Particles item, sand, snow, soil or liquid mesh, or any mesh's points: a new mesh item that shows a closed, smooth surface around the simulated particles at every frame (a field from the particles, meshed on a voxel grid), so it renders, exports and freezes like any mesh. Radius and Voxel Size start from the source's particle size; the polygons take the source's material. Selects the new surface. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.surface.add"),
    script("operandi.physics.surface.freeze", Items, "Freezes the selected Particle Surfaces: the surface at the current frame becomes their own mesh.")
        .on_editor(
            "Freeze the selected (or given) Particle Surfaces: the surface shown at the current frame becomes the item's own mesh and the item stops following the particles. Simulates up to the current frame when it isn't cached. One undo step.",
            &[ITEM],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.surface.freeze"),
    script("operandi.physics.surface.set", Items, "Sets one setting of the selected Particle Surfaces.")
        .on_editor(
            "Set one setting of the selected (or given) Particle Surfaces. One undo step.",
            SURFACE_SET_ARGS,
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.surface.set attr:voxelSize value:0.02"),
    script("operandi.physics.simulate", Items, "Simulates every Dynamics Solver to the end of its range (or to frame:). Not undoable; the scene isn't changed.")
        .on_editor(
            "Simulate every Dynamics Solver from its start to its last frame (or to frame), filling the simulation cache. The scene itself doesn't change and nothing is undone; the cache is saved beside the scene as <scene>.opsim.",
            &[jopt("frame", "integer", "Simulate up to this frame; default each solver's last.")],
            crate::physics_commands::run,
        )
        .side_effect()
        .operandi()
        .example("operandi.physics.simulate"),
    script("operandi.physics.clearCache", Items, "Clears every simulation cache: every frame is missing again. Not undoable.")
        .on_editor(
            "Forget every simulated frame of every Dynamics Solver; bodies show their setup poses until simulated again.",
            &[],
            crate::physics_commands::run,
        )
        .side_effect()
        .operandi()
        .example("operandi.physics.clearCache"),
    script("operandi.physics.bake", Items, "Bakes the simulated motion of the dynamic bodies into position and rotation keys; they turn kinematic.")
        .on_editor(
            "Write the cached motion of every dynamic body (or item) as thinned linear position and rotation keys, and make the baked bodies kinematic. One undo step. Simulate first.",
            &[jopt("item", "integer", "Only this body; default every dynamic body.")],
            crate::physics_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.physics.bake"),
    script("operandi.physics.query", Items, "Reads every Dynamics Solver and physics body, with the cache's state, as JSON (UIC-163).")
        .on_editor(
            "Read the Dynamics Solvers (settings, frame range, cache: valid, stale and missing frames, problems), every physics body's settings (goal included), every Dynamics Constraint (with whether it has broken by the current frame), every Dynamics Force, every Particles item (with how many particles it shows) and every Particle Emitter as JSON.",
            &[],
            crate::physics_commands::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.physics.query"),
    script("operandi.physics.events", Items, "Reads what happened in the simulated frames: impacts and broken constraints, as JSON.")
        .on_editor(
            "Read every event of the simulated frames of every Dynamics Solver: impacts (two bodies that start touching at least minImpulse hard, with the place) and constraints that broke, by solver and frame, as JSON.",
            &[jopt("minImpulse", "number", "Leave out impacts softer than this, N·s; default 1.")],
            crate::physics_commands::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.physics.events minImpulse:50"),
];
