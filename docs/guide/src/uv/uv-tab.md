<!-- help-ids: toolbox.uv, operandi.uv.brush ; template: panel ; since: 0.1.2 -->
# UV Tools

Use the **UV** tab to create and edit the UV coordinates that place textures on your mesh. Choose the map to work on in the **Map** field.

| Section | What you can do |
| --- | --- |
| **Create** | Start **Project**, **Project from View**, or the live **Unwrap** tool. Open **Cut Map…** for seam controls. **Relax**, **Rectangle**, and **Peeler** share the next row. |
| **Tools** | Use **Box Transform** or **Element Move**. Right-click or hold **Move** to choose **Rotate** or **Scale**. Right-click or hold **Smooth** for **Jitter**, **Shear**, **Taper**, and **Pole**. |
| **Align** | Use the four directional buttons, Quick Align, or **Island Align**. Alt-click a directional button to align each selected edge row separately. |
| **Align and Pack** | Use **Orient Pieces**, **Pack UVs…**, or **Fit UVs**. Open **Flip**, **Mirror**, or **Align** for more choices. |
| **Split and Sew** | Split or join seams with **Split and Sew Tool**, **Split**, **Sew**, or **Move and Sew**. |
| **Symmetry** | Switch UV symmetry **Off**, **U**, or **V**, or use **Symmetrize…** and **Center**. |
| **Utilities** | Find errors, work on UDIM tiles, and select or edit UVs. **Edit UVs** includes **Merge UV Maps…** and **Transfer UVs**. Use **Export** to save an SVG or EPS layout, or **Real World Size…** to set the 3D length of one UV unit. |

**Smooth**, **Jitter**, **Shear**, **Taper**, and **Pole** wait for a click when you pick them. Press in the UV view and drag: the press starts the tool and the same drag changes the UVs. You can also set values and click **Apply**.

Click a section heading to collapse or reopen it. To run a one-shot unwrap, use **Unwrap…** or **Atlas Unwrap…** on the **Edit** tab.

When you move selected polygons with **UV Symmetry** on, the editor matches their mirrored outlines. Separate UV corners that happen to overlap those outlines stay in place.

To stop brushing with **Split and Sew Tool**, press **Q** or press **Esc** with the pointer over a viewport. Starting another tool also turns off the brush.
