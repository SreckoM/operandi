<!-- help-ids: Render Item: Settings Tab ; template: panel ; since: 0.1.0 -->
# Render item: Settings tab

The **Settings** tab of the Render item sets how clean the final picture is and how far light bounces.

Click **Render** at the top of the Shader Tree, then click **Settings** in the Properties panel.

## Parts of the tab

### Sampling

| Name | What it does | Default |
|---|---|---|
| **Maximum Quality** | The most samples each pixel gets. Low is fast and noisy, high is clean and slow. | 64 |
| **Noise Threshold** | A pixel stops sampling once its noise is below this. Higher is faster and noisier; 0 % samples every pixel to **Maximum Quality**. | 10 % |
| **Antialiasing Filter** | How each pixel blends its samples. **Gaussian** is soft and smooth, **Box** the sharpest and most jagged, **Blackman-Harris** in between. Picking one sets the width it starts with. | Gaussian |
| **Filter Width** | How far, in pixels, each sample spreads. Wider is softer. | 1.5 px |

### Ray Depth

| Name | What it does | Default |
|---|---|---|
| **Diffuse Depth** | The most times light bounces off matte surfaces. 0 is direct light only. Also shown as **Bounces** on the Global Illumination tab. | 8 |
| **Reflection Depth** | The most mirror and glossy bounces. | 4 |
| **Refraction Depth** | The most bounces through glass and liquids. Too low turns stacked glass black. | 8 |
| **Volume Depth** | The most bounces inside smoke, fog and other volumes. 0 lights them once, from outside. | 7 |
| **Transparency Depth** | The most see-through layers a ray passes, such as cut-out leaves or hair cards. Too low turns stacked layers black. | 8 |
| **Total Bounces** | The most bounces of every kind together. 0 is automatic: the largest of the three depths above. | 0 |

### Volumes

Folded at first.

| Name | What it does | Default |
|---|---|---|
| **Step Rate** | How big each step through smoke and fog is. Higher is faster and coarser. | 1 |
| **Max Steps** | The most steps a ray takes through one volume. Raise it if big volumes look cut off. | 1024 |

### More

| Name | What it does | Default |
|---|---|---|
| **Maximum Radiance** | Bounced light brighter than this is clamped, to stop fireflies. 0 is off. | 10 |
| **Clamp Direct** | Light the camera sees directly brighter than this is clamped, to stop fireflies on shiny surfaces. 0 is off. | 0 |
| **Minimum Samples** | Samples every pixel takes before **Noise Threshold** may stop it, so small bright details aren't missed. 0 lets the renderer pick. | 0 |
| **Seed** | Which noise pattern renders. Change it to get different noise with the same settings. | 0 |
| **Animate Seed** | Adds the frame number to the seed, so noise doesn't stick to the screen in animations. | Off |
| **Time Limit** | Final renders (F9) stop after this many minutes and keep what they have. 0 is no limit. The Preview has its own **Max Render Time**. | 0 min |

## Other tabs

The **Frame** tab's **Frame Options** has **Transparent Background**: the environment still lights the scene, but final renders show it as see-through, for putting the picture over another. Default off.

The last tab, **User Channels**, holds channels of your own on the Render item (**Add User Channel...**), which you can key and link like any other channel.

The **Performance** tab holds rows that change how fast a render runs and how much memory it takes, not how it looks:

| Name | What it does | Default |
|---|---|---|
| **Use Tiling** | Renders big pictures a piece at a time, which needs much less memory. | On |
| **Tile Size** | Width and height of each piece, in pixels. Smaller saves memory, bigger is faster. Greyed while **Use Tiling** is off. | 2048 px |
| **Texture Size Limit** | Final renders shrink images bigger than this many pixels a side, to save memory. 0 keeps full size. | 0 |

## Render Output properties

A Render Output in the Shader Tree keeps all its rows on one **Render Output** tab, in groups split by thin lines: the file and switches, then **Denoising** (Final Color only), exposure, input levels and clamping, tone mapping, colour adjustments, output levels, vignette, and last the numbers the file holds (**Gamma**, **Colorspace**).

Rows only some outputs use appear only on those outputs: **Cryptomatte Type** and **Levels** on a Cryptomatte output, the **Light Path Expression** rows on a Light Path Expressions output, **Remap Pixel Values**, **Normalize** and **Maximum Depth** on a Depth output, **Occlusion Range** on an Ambient Occlusion output, and **Normalize** and **Normal Space** on the normal outputs. A row that needs another row turned on is greyed until it is, such as **Clamp Threshold** under **Clamp Colors**, or **Film Speed (ISO)** until **Exposure Control** is **Photographic**.

Depth and normal pictures for image generators:

- A Depth output with **Remap Pixel Values** and **Normalize** on stretches the depth over what the picture shows: the nearest surface is white, the farthest black, and the background black too. **Maximum Depth** is greyed while **Normalize** is on. Save it as a 16-bit PNG for smooth steps.
- **Normal Space** sets how a Shading or Geometric Normal output writes the normal. **World** writes it as it is. **Camera** writes it as the render camera sees it (x right, y up, z toward the camera). **Image Generation** writes the camera-space normal as the colours normal-map image generators read: a surface facing the camera is blue, one facing left is red and one facing up is green. It fits an 8-bit PNG.
- Both work the same with Cycles and with the Hydra kit's Storm renderer, which makes them in a fraction of the time.

## Common tasks

### Render a picture with a see-through background
1. Click the **Frame** tab and turn on **Transparent Background**.

### Stop noise crawling in an animation
1. Under **More**, turn **Animate Seed** on.

### Fix black leaves on a tree
1. Under **Ray Depth**, raise **Transparency Depth** until the leaves light up.

With a kit's renderer chosen, the rows only Cycles reads are greyed.

## Related
- [Render item: Global Illumination tab](global-illumination.md)
