<!-- help-ids: Symmetrize ; template: tool ; since: 0.1.0 -->
# Symmetrize

**Symmetrize** makes a mesh symmetric: it deletes one side and mirrors the other side over it.

## How to use

1. Click **Symmetrize** on the **Duplicate** tool tab. With nothing
   selected it works on the whole active mesh. In **Polygons** mode with
   polygons selected, it works on those polygons only (see below).
2. Choose the **Axis** and the **Direction**.
3. Press **Q**, or click **Drop Tool**, to keep it.

## Symmetrize part of a mesh

Select polygons first to symmetrize only them:

- Selected polygons on the side being replaced are deleted.
- Selected polygons that cross the middle are cut there; the part on the kept side stays.
- Each selected polygon on the kept side gets a mirrored copy on the other side.
- Polygons you didn't select stay as they are, on both sides, even where a mirrored copy lands on top of them.
- The selected polygons that weren't cut or deleted stay selected.

With points or edges selected (**Vertices** or **Edges** mode), Symmetrize leaves the mesh as it is.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Axis** | The axis across which the mesh is mirrored. | X |
| **Direction** | Which side is kept: **Positive to Negative** copies the + side over the − side. | Positive to Negative |
| **Merge** | Welds the two halves along the middle. | On |
| **Offset** | Moves the mirror plane off the middle. | 0 m |
| **Topology** | Mirrors by the mesh's connections rather than by position. | Off |

## Related

- [Duplicate tab](index.md): copies, instances, Instancers and Transform versions
- [Mirror](mirror.md)
