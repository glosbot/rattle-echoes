# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""Makes the page of a film, one HTML file with everything in it.

    python3 tools/film/page.py DESIGN.glb STORY.js OUT.html [--three FOLDER] [--modules]

DESIGN.glb holds one node for every part, with `stage` and `group` in its notes, and the plan in the notes of the file.
STORY.js says what comes when; it may be several files, one after the other. With --modules the notes of the file also hold a
`kit`, and big parts move as whole pieces. FOLDER holds three.core.min.js, three.module.min.js and LICENSE
(three.js 0.180, MIT). The page gets the text of that licence too: whoever passes it on, passes on three.js.
Nothing but Python is needed, 3.11 or newer."""
import array
import base64
import gzip
import json
import pathlib
import re
import struct
import sys

HERE = pathlib.Path(__file__).resolve().parent
THREE = HERE.parent.parent / 'app/third_party/three'
KINDS = {5126: 'f', 5125: 'I', 5123: 'H'}
WIDE = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}


def whole(value):
    """The nearest whole number; the same on every computer."""
    return int(value + 0.5) if value >= 0 else -int(0.5 - value)


def two(x, y, z):
    """A direction in two bytes: folded onto the faces of an octahedron."""
    size = max(abs(x) + abs(y) + abs(z), 1e-9)
    x, y = x / size, y / size
    if z < 0:
        x, y = (1 - abs(y)) * (1 if x >= 0 else -1), (1 - abs(x)) * (1 if y >= 0 else -1)
    return whole(x * 127), whole(y * 127)


def outline(walls):
    """The lines around all walls together: pieces [x0, y0, x1, y1, number of the wall]."""
    boxes = []
    for wall in walls:
        (x0, y0), (x1, y1) = wall['start'], wall['end']
        length = abs(x1 - x0) + abs(y1 - y0)
        dx, dy = (x1 - x0) / length, (y1 - y0) / length
        x2, y2 = x1 - dy * wall['depth'], y1 + dx * wall['depth']
        boxes.append((min(x0, x2), min(y0, y2), max(x0, x2), max(y0, y2)))
    lines = []
    for i, (x0, y0, x1, y1) in enumerate(boxes):
        for level, at, low, high, out in ((0, y0, x0, x1, -1), (0, y1, x0, x1, 1), (1, x0, y0, y1, -1), (1, x1, y0, y1, 1)):
            # Whatever another wall covers on the outer side of this line is inside
            free = [(low, high)]
            for j, box in enumerate(boxes):
                (a, b), (c, d) = (box[level], box[level + 2]), (box[1 - level], box[3 - level])
                if j != i and c < at + out * 0.5 < d:
                    free = [piece for p, q in free for piece in ((p, min(q, a)), (max(p, b), q)) if piece[1] - piece[0] > 0.5]
            lines += [[a, at, b, at, i] if level == 0 else [at, a, at, b, i] for a, b in free]
    return lines


def notes(tree, key):
    """The first notes in the file with this key."""
    for item in tree.values() if isinstance(tree, dict) else tree:
        if isinstance(item, dict) and key in item:
            return item[key]
        if isinstance(item, (dict, list)) and (found := notes(item, key)) is not None:
            return found
    return None


def packed(file, modules=False):
    """The parts and their shapes. Each shape is stored once, in whole numbers of its own size."""
    data = file.read_bytes()
    size = struct.unpack_from('<I', data, 12)[0]
    gltf, blob = json.loads(data[20:20 + size]), data[28 + size:]

    def numbers(index):
        given = gltf['accessors'][index]
        view = gltf['bufferViews'][given['bufferView']]
        out = array.array(KINDS[given['componentType']])
        length, start = given['count'] * WIDE[given['type']] * out.itemsize, view.get('byteOffset', 0) + given.get('byteOffset', 0)
        if view.get('byteStride', length // given['count']) != length // given['count']:
            raise ValueError('numbers with gaps between them are not read')
        out.frombytes(blob[start:start + length])
        if sys.byteorder == 'big':
            out.byteswap()
        return out

    shapes, known, of_mesh = [], {}, []
    points, normals, indices, edges = array.array('h'), array.array('b'), array.array('H'), array.array('h')
    for mesh in gltf['meshes']:
        solid, *lines = mesh['primitives']
        key = solid['attributes']['POSITION']
        if key not in known:       # meshes of one shape in two materials use the same numbers
            p, n, t = numbers(key), numbers(solid['attributes']['NORMAL']), numbers(solid['indices'])
            e = numbers(lines[0]['attributes']['POSITION']) if lines else []
            if len(p) // 3 > 65535:
                raise ValueError(f'{mesh.get("name", "a shape")}: {len(p) // 3} corners, more than 65535')
            half = max(1.0, *map(abs, p))
            known[key] = len(shapes)
            sides = [round(pick(p[a::3]), 2) for pick in (min, max) for a in range(3)]
            shapes.append([len(p) // 3, len(t), len(e) // 3, round(half, 4), *sides])
            points.extend(whole(v / half * 32767) for v in p)
            for i in range(0, len(n), 3):
                normals.extend(two(*n[i:i + 3]))
            indices.extend(iter(t))
            edges.extend(whole(v / half * 32767) for v in e)
        of_mesh.append((known[key], solid['material']))

    names, parts, turns = {}, [], {}
    for node in gltf['nodes']:
        shape, look = of_mesh[node['mesh']]
        about = node['extras']
        at = node['matrix'][12:15]
        parts.append([shape, look, about['stage'], about['group'], names.setdefault(node['name'], len(names)), *[round(v, 2) for v in at]])
        # A slanted part also has the number of its turn: the three directions of its own axes
        turn = tuple(round(node['matrix'][i], 6) + 0.0 for i in (0, 1, 2, 4, 5, 6, 8, 9, 10))
        if turn != (1, 0, 0, 0, 1, 0, 0, 0, 1):
            parts[-1].append(turns.setdefault(turn, len(turns)))
    looks = []
    for material in gltf['materials']:
        look = material['pbrMetallicRoughness']
        looks.append([material['name'], *[round(c, 4) for c in look['baseColorFactor']], look.get('metallicFactor', 1), look.get('roughnessFactor', 1)])
    plan = notes(gltf, 'plan')
    if plan is None:
        raise ValueError(f'{file}: no plan in its notes')
    head = {'shapes': shapes, 'parts': parts, 'names': list(names), 'looks': looks, 'plan': plan | {'lines': outline(plan['walls'])}}
    if turns:
        head['turns'] = list(turns)
    if modules:
        kit = notes(gltf, 'kit')
        if kit is None:
            raise ValueError(f'{file}: no kit in its notes')
        head |= {'kit': kit, 'of': [node['extras']['module'] for node in gltf['nodes']]}
    text = json.dumps(head, separators=(',', ':')).encode()
    out = [text + b' ' * (-(len(text) + 1) % 4) + b'\n']
    for numbers_of in (points, normals, indices, edges):
        if sys.byteorder == 'big':
            numbers_of.byteswap()
        raw = numbers_of.tobytes()
        out.append(raw + b'\0' * (-len(raw) % 4))
    print(f'{len(parts)} parts of {len(shapes)} shapes, {sum(shapes[part[0]][1] for part in parts) // 3} triangles')
    return gzip.compress(b''.join(out), 9, mtime=0)


def words(text):
    """The names in the braces of an import or export: (name inside, name outside)."""
    return [tuple(part.strip().split(' as ')) if ' as ' in part else (part.strip(),) * 2 for part in text.split(',') if part.strip()]


def plain(folder):
    """three.js comes as two modules; here both become one plain script that puts all names into THREE."""
    core, module = ((folder / name).read_text('utf-8') for name in ('three.core.min.js', 'three.module.min.js'))
    given = re.search(r'export\s*\{([^{}]*)\};?\s*$', core)
    core = core[:given.start()] + 'return{' + ','.join(f'{new}:{old}' for old, new in words(given[1])) + '}'
    taken = re.search(r'import\s*\{([^{}]*)\}\s*from\s*"\./three\.core\.min\.js";', module)
    module = module[:taken.start()] + 'const{' + ','.join(f'{old}:{new}' for old, new in words(taken[1])) + '}=core;' + module[taken.end():]
    module = re.sub(r'export\s*\{[^{}]*\}\s*from\s*"\./three\.core\.min\.js";', '', module)
    last = re.search(r'export\s*\{([^{}]*)\};?\s*$', module)
    module = module[:last.start()] + 'return{...core,' + ','.join(f'{new}:{old}' for old, new in words(last[1])) + '}'
    if re.search(r'\b(?:import|export)\s*\{', module):
        raise ValueError(f'{folder}: this three.js is built in another way')
    licence = (folder / 'LICENSE').read_text('utf-8').strip()
    if '*/' in licence:
        raise ValueError(f'{folder}/LICENSE cannot stand in a comment')
    return f'/*!\nthree.js\n\n{licence}\n*/\nconst THREE=(()=>{{const core=(()=>{{{core}}})();{module}}})();'


def main(given):
    three = pathlib.Path(given.pop(given.index('--three') + 1)) if '--three' in given else THREE
    modules = '--modules' in given
    given = [word for word in given if word not in ('--modules', '--three')]
    if [word for word in given if word.startswith('--')] or len(given) < 3:
        print(__doc__)
        return 2
    design, *stories, out = map(pathlib.Path, given)
    if missing := [name for name in ('three.core.min.js', 'three.module.min.js', 'LICENSE') if not (three / name).is_file()]:
        print(f'{", ".join(missing)} of three.js missing in {three}. Say where it is with --three FOLDER')
        return 1
    own = {file.name: file for file in (HERE / 'src').glob('[2-9]-*.js')}
    if modules:
        own |= {file.name: file for file in (HERE / 'src/modules').glob('*.js')}
    own = [HERE / 'src/1-data.js', *stories, *(own[name] for name in sorted(own))]
    film = '\n'.join(file.read_text('utf-8') for file in own)
    page = (HERE / 'page.html').read_text('utf-8')
    for mark, text in (('/*data*/', base64.b64encode(packed(design, modules)).decode()), ('/*three*/', plain(three)), ('/*film*/', film)):
        if page.count(mark) != 1 or '</script' in text.lower():
            raise ValueError(f'{mark} cannot be put into the page')
        page = page.replace(mark, text)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(page, 'utf-8', newline='\n')
    print(f'{out}: {out.stat().st_size / 1e6:.2f} MB')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
