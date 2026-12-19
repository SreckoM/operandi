<!-- Operandi User Guide: Smoke and fire (physics stage 9). Provisional names and defaults: PHYS-Q21. -->
<!-- requires-feature: physics -->
# Smoke and fire

Operandi simulates smoke and fire in a box of air called a **Smoke Domain**. **Smoke sources** put smoke and heat into it, and **fire sources** add fuel that burns once it is hot enough. Hot air rises, swirls and flows around rigid bodies. Every simulated frame is written as an OpenVDB (`.vdb`) file, the format most other programs use for smoke, and the domain shows it in the viewport.

Smoke belongs to a Dynamics Solver, like [rigid bodies](rigid-body-physics.md), [particles](particles.md), [cloth](cloth.md) and [sand, snow and liquids](sand-snow-liquids.md). The solver simulates and caches it with everything else.

## Make a fire

1. Model the burner, for example a small box or a log, or add a plain Locator.
2. Select it and choose **Animate > Dynamics > Make Fire Source** (or **Make Smoke Source** for smoke without flames). If the scene has no Smoke Domain yet, one is added around it, a little below it.
3. Play, or click **Simulate**. Before the solver's start frame the domain is empty; after it, the smoke and flames show in the domain.

A mesh source emits from a thin shell around its surface (**Thickness**). A locator emits from a ball (**Radius**). A source can move: animate it and the smoke trails behind.

## The Smoke Domain

**Animate > Dynamics > Add Smoke Domain** adds one under the selected item, or at the origin. The domain is a **VDB Volume** item, so its **Volume** tab sets how the smoke looks (Density Scale, Self Shadow, Emission for fire, colours). Its **Smoke Domain** tab sets how the smoke moves:

**Domain**
- **Voxel Size**: smaller is finer and much slower. Half the size is eight times the voxels. The tab shows how many voxels the box has; a domain may have at most 256 × 256 × 256.
- **Size**: the box is X and Z wide around the item, and Y high upward from it. Move the item to move the box. Scaling the item makes the box bigger too (Size times the scale) without stretching the smoke; turning the item doesn't turn the box.
- **Grow**: on, the box is only where the air starts. It grows with the smoke past its open sides, and a source may stand outside it. The box around all the smoke can grow to 256 × 256 × 256 voxels; past that, smoke that reaches its edge is gone. Off, the box stays as it is and smoke that leaves it is gone. Domains from scenes saved before this setting have it off.
- **Substeps**: the fewest steps per frame. The solver takes more on its own when the air moves fast.
- **Max Substeps** (4 by default): the most steps per frame, however fast the air, from 1 to 64. Fewer is faster; more follows fast smoke more finely.
- **CFL Number** (4 by default): fast air takes more steps, up to Max Substeps, so that no step moves it further than this many voxels (0.5 to 16). Higher is faster and coarser. Domains from scenes saved before these two settings keep 2 and 64, and with them their look and their speed; set 4 and 4 to make fast fire and smoke up to twice as fast.

**Air**
- **Buoyancy**: how fast hot air rises.
- **Weight**: how much thick smoke sinks.
- **Fade** and **Cooling**: how much smoke and heat are lost per second.
- **Swirl**: how many small curls are kept.
- **Collide**: rigid bodies block the smoke.
- **Closed Floor**: the floor is a wall the smoke spreads along. The other sides are open.

**Fire**
- **Ignition**: fuel this much hotter than the air catches fire.
- **Burn Rate**, **Flame Heat** and **Flame Smoke**: how fast fuel burns, how much heat it makes, and how much smoke it leaves.

## Smoke sources

The **Smoke Source** tab of a source sets:
- **Domain**: the domain it fills (Every Domain by default).
- **Density** and **Fuel**: smoke and fuel added per second.
- **Temperature**: how much hotter than the air it makes it.
- **Velocity**: the speed it blows at, in the item's own axes.
- **Thickness** (meshes) or **Radius** (locators).
- **Start** and **End**: the frames it emits during, or Auto.

## VDB files

While you play or scrub, each simulated frame is written into a temporary folder the first time it is shown. The viewport keeps the last loaded frame visible while it reads a new one from the same simulation. Nothing is saved in the scene.

With **Temperature Grid** set to **(automatic)**, the simulation uses its `flame` grid, so only burning fuel emits light. To make hot smoke glow too, select the domain and run `item.channel name:vdbTemperatureGrid value:temperature`.

**Export VDB Sequence…** on the Smoke Domain tab writes every simulated frame into a folder you pick, as `<domain>/<domain>.0001.vdb` and so on. Each file has `density`, `temperature`, `flame` and `fuel` grids. You can open the files in other programs that support OpenVDB or in a VDB Volume item with **Sequence** on.

## Scripts

- `operandi.physics.smoke.add`
- `operandi.physics.smoke.source type:smoke` (or `type:fire`)
- `operandi.physics.smoke.set attr:<setting> value:<v>` for domains
- `operandi.physics.smoke.sourceSet attr:<setting> value:<v>` for sources
- `operandi.physics.smoke.remove`
- `operandi.physics.smoke.export folder:<folder>`

`operandi.physics.query` lists them under `smokeDomains` and `smokeSources`.

## Good to know

- Smoke runs on every core of the CPU and gives the same result every time. With **Compute** set to **Graphics Card** on the Dynamics Solver, the smoke's motion and the air's pressure are worked out on the graphics card; the result then lands very close to the CPU's, and is the same every time on the same machine.
- The solver works only in a box around the smoke and the sources that are on, and the box grows as the smoke spreads. A big domain with a small fire costs about the time and memory the fire needs, and with **Grow** on you don't have to size it for the plume. Outside that box the air stands still. Fires that stand well apart (about 16 voxels of clear air or more between them) each get a box of their own, so the empty space between them costs nothing; they join one box when their smoke comes close, and only then feel each other's air.
- Smoke doesn't push rigid bodies, and particles and cloth don't feel the air yet.
- Final renders in Cycles don't include the smoke yet. Export the VDB sequence and render it in another program for now.
- Names, defaults and ranges are Operandi's own and may still change.
