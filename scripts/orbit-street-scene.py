#!/usr/bin/env python3
"""Generate the original, deterministic mixed scene for the #1286 orbit benchmark."""
import json
import sys
from pathlib import Path

# 128 pavement tiles of 60 x 61 quads give 468,480 plain mesh polygons.
TILES, WIDTH, DEPTH = 128, 60, 61
SPANS, POINTS_PER_INSTANCER = 5000, 10000


def face(vertices):
    return dict(vertices=vertices, uv=None, material="", smooth=False)


def grid():
    stride = WIDTH + 1
    points = [[x / WIDTH, 0, z / DEPTH] for z in range(DEPTH + 1) for x in range(stride)]
    faces = []
    for z in range(DEPTH):
        for x in range(WIDTH):
            corner = z * stride + x
            faces.append(face([corner, corner + stride, corner + stride + 1, corner + 1]))
    return dict(vertices=points, faces=faces)


def street():
    items = []

    def add(name, mesh=None, at=(0, 0, 0), **properties):
        item = dict(id=len(items) + 1, name=name, visible=True,
                    transform=dict(translation=at, rotation=[0, 0, 0], scale=[1, 1, 1]),
                    mesh=mesh or dict(vertices=[], faces=[]), **properties)
        items.append(item)
        return item["id"]

    root = add("Street")
    tile = grid()
    for i in range(TILES):
        tile_id = add(f"Paving {i}", tile, at=(i % 16, 0, i // 16), parent=root)
        if i < 2:
            # The file opens with the application's normal script trust policy.
            items[tile_id - 1]["mesh_ops"] = dict(next_id=2, ops=[{
                "type": "python.meshop.item", "version": 1, "id": 1, "enabled": True,
                "values": {"code": "def run(mesh, channels):\n    return mesh\n"}
            }])
    marker = add("Road stud", dict(vertices=[[0, 0, 0], [0.01, 0, 0], [0, 0.01, 0]],
                                  faces=[face([0, 1, 2])]))
    for i in range(3):
        points = [[(p % 100) * 0.15, 0.01, i * 2.6 + (p // 100) * 0.025]
                  for p in range(POINTS_PER_INSTANCER)]
        cloud = add(f"Stud positions {i}", dict(vertices=points, faces=[]))
        add(f"Stud instancer {i}", replicator=dict(point_source=cloud, prototype=marker,
                                                    density=100, display_density=100))
    line = {"Polyline": {"closed": False}}
    points = [[(p // 2 % 100) * 0.15 + (p % 2) * 0.07, 0.02, (p // 200) * 0.15]
              for p in range(SPANS * 2)]
    add("Lane markings", dict(vertices=points, faces=[face([2 * i, 2 * i + 1]) for i in range(SPANS)],
                              attributes=dict(representations=[line] * SPANS)), parent=root)
    for i in range(10):
        add(f"Street light {i}", at=(i * 1.5, 2, 4), light=dict(
            kind="Point", render="Default", dissolve=0, intensity=1, shadow="RayTraced",
            visible_to_camera=True, spread_angle=3.14, color=[1, 1, 1],
            affect_diffuse=1, affect_specular=1))
    return dict(format="Operandi", version=127, scene=dict(
        items=items, next_id=len(items) + 1, selection=dict(item=None, mode="Item", vertices=[],
        edges=[], faces=[]), workplane=dict(fixed=True, plane=0, center=[0, 0, 0])))


if __name__ == "__main__":
    with Path(sys.argv[1]).open("w") as output:
        json.dump(street(), output, separators=(",", ":"), allow_nan=False)
