<!-- help-ids: falloff.noise, Noise Falloff ; template: concept ; since: 0.1.2 -->
# Noise falloff

The Noise falloff weighs each point by a 3D noise pattern, so a Move, Rotate or Scale changes the mesh by uneven, blotchy amounts. Choose **Noise** from the Falloff menu, add it on top of another falloff, or pick **Noise** under **New** in a Mesh Stack step's **Falloffs** row.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Type** | Which noise sets the weights (see below). In the Mesh Stack the row is called **Noise Type**. | Smooth |
| **Scale** | The size of the noise's blobs. Bigger is broader, smaller is finer. | 1 m |
| **Use World Transforms** | On: the noise is read in world space, so touching meshes deform as one. Off: each mesh reads it on its own axes, measured where the mesh sits. Tool Properties only. | Off |
| **Mix Mode** | How it combines with the falloffs before it. | Multiply |

## Noise types

| Type | Looks like |
|---|---|
| **Smooth** | Soft, even blobs. The original Noise falloff. |
| **Fractal** | Blobs with finer detail layered on top. |
| **Turbulence** | Billowy noise with sharp creases. |
| **Cellular** | Small cells that weigh nothing, in a web at full weight. |
| **Poisson Cells** | Evenly spaced cells at full weight, with thin gaps between them that stay put. |
| **Gabor Noise** | Stripy, directional noise. The stripes lie across the floor plane. |
| **fBM** | Layered noise, like the node graph's Noise texture. |
| **Multifractal** | Noise whose detail grows where it is high. |
| **Hybrid Multifractal** | Smooth valleys with rough peaks. |
| **Ridged Multifractal** | Sharp ridges. |
| **Hetero Terrain** | Flat lowlands with rough highlands. |

Fractal, Turbulence, Cellular, Poisson Cells and Gabor Noise are the Shader Tree's textures of the same names, at their starting settings (Poisson Cells flipped, and Gabor Noise finer, so they work as weights). fBM, the Multifractal types and Hetero Terrain are the node graph's Noise texture types, stretched so each one uses the whole 0 to 1 range.

## Tips

- Scenes made before the Type row existed open with **Smooth**, so they keep their shape.
- To break up a fade, put a Noise falloff above a Linear one and set its **Mix Mode** to **Multiply**.
- Each type repeats exactly: the same point always gets the same weight.

## Related

- [Falloffs in the Mesh Stack](../panels/mesh-stack-falloffs.md)
- [Random falloff](random-falloff.md)
