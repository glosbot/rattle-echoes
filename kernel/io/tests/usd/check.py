# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Reads USD files with the format's own library: python check.py FOLDER_OR_FILE...

It needs `pip install usd-core` in an environment of its own. For each .usda and .usdz file it says what the library's
own checker finds, and how many meshes stand in the scene, with the volume and the area of their triangles. Where a file
bodies.txt lies beside it, which the test `files_for_another_program` writes, both have to agree on every mesh. It ends
with 1 when something is wrong.
"""
import math
import pathlib
import sys

from pxr import Gf, Usd, UsdGeom, UsdShade, UsdValidation


def outwards(place, points, corners):
    """The points in the world and the triangles counter-clockwise from outside: a mirror turns them round."""
    points = [place.Transform(Gf.Vec3d(p)) for p in points]
    triangles = [corners[i:i + 3] for i in range(0, len(corners), 3)]
    return points, [t[::-1] for t in triangles] if place.GetDeterminant() < 0 else triangles


def look(path):
    faults = []
    stage = Usd.Stage.Open(str(path))
    context = UsdValidation.ValidationContext(UsdValidation.ValidationRegistry().GetOrLoadAllValidators())
    faults += [f'{e.GetName()}: {e.GetMessage()}' for e in context.Validate(stage)]
    if UsdGeom.GetStageMetersPerUnit(stage) != 0.001 or UsdGeom.GetStageUpAxis(stage) != 'Z':
        faults.append('it does not say millimetres with z up')
    found, looks = {}, set()
    for prim in stage.Traverse(Usd.TraverseInstanceProxies()):
        if not prim.IsA(UsdGeom.Mesh):
            continue
        mesh = UsdGeom.Mesh(prim)
        place = UsdGeom.XformCache().GetLocalToWorldTransform(prim)
        points, triangles = outwards(place, mesh.GetPointsAttr().Get(), list(mesh.GetFaceVertexIndicesAttr().Get()))
        volume = area = 0.0
        for a, b, c in ([points[i] for i in t] for t in triangles):
            volume += Gf.Dot(a, Gf.Cross(b, c)) / 6
            area += Gf.Cross(b - a, c - a).GetLength() / 2
        if mesh.GetDoubleSidedAttr().Get():
            volume = 0.0        # an open sheet has none
        first = place.Transform(Gf.Vec3d(mesh.GetPointsAttr().Get()[mesh.GetFaceVertexIndicesAttr().Get()[0]]))
        found[str(prim.GetPath())] = [volume, area, *first, *mesh.GetNormalsAttr().Get()[0]], len(triangles)
        for part in [prim, *(s.GetPrim() for s in UsdGeom.Subset.GetAllGeomSubsets(UsdGeom.Imageable(prim)))]:
            material, _ = UsdShade.MaterialBindingAPI(part).ComputeBoundMaterial()
            if material:
                looks.add(material.GetPrim().GetDisplayName() or material.GetPrim().GetName())
    ours = path.with_name('bodies.txt')
    if ours.exists():
        rows = dict(line.split('\t') for line in ours.read_text(encoding='utf-8').splitlines())
        if set(rows) != set(found):
            faults.append(f'other meshes than ours: {sorted(set(rows) ^ set(found))}')
        for name in set(rows) & set(found):
            count, *numbers = map(float, rows[name].split())
            values, triangles = found[name]
            close = all(math.isclose(a, b, rel_tol=1e-6, abs_tol=1e-4) for a, b in zip(values, numbers))
            if count != triangles or not close:
                faults.append(f'{name}: {values}, ours {numbers}')
    print(f'{"WRONG" if faults else "GOOD"} {path.name}: USD {".".join(map(str, Usd.GetVersion()))}, {len(found)} meshes, '
          f'{sum(n for _, n in found.values())} triangles, volume {sum(v[0] for v, _ in found.values()):.3f} mm3, '
          f'area {sum(v[1] for v, _ in found.values()):.3f} mm2, looks {sorted(looks)}')
    for fault in faults:
        print('   ', fault)
    return bool(faults)


if __name__ == '__main__':
    files = [pathlib.Path(name) for name in sys.argv[1:]]
    files = [f for one in files for f in (sorted(one.glob('*.usd[az]')) if one.is_dir() else [one])]
    if not files:
        raise SystemExit(__doc__)
    raise SystemExit(max([look(path) for path in files]))
