# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes the SVG files in `tests/data/outlines`, all by hand after SVG 1.1: `python make_outlines.py`.

`own_*.svg` is what the kernel writes: `MAKE_MESHES=1 cargo test -p io --test judged_mesh_files our_files`.
"""
import os

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'tests', 'data', 'outlines')
PAGE = 'xmlns="http://www.w3.org/2000/svg" width="100mm" height="60mm" viewBox="0 0 100 60"'

FILES = {
    'plate': (PAGE, '<rect x="10" y="5" width="60" height="40" rx="8"/>'),
    'oval_corners': (PAGE, '<rect x="10" y="5" width="60" height="40" rx="12" ry="6"/>'),
    'washer': (PAGE, '<path fill-rule="evenodd" d="M50 10a20 20 0 1 1 0 40a20 20 0 1 1 0-40z'
                     'M50 20a10 10 0 1 1 0 20a10 10 0 1 1 0-20z"/>'),
    'ellipse': (PAGE, '<ellipse cx="40" cy="30" rx="25" ry="10" transform="rotate(30 40 30)"/>'),
    'heart': (PAGE, '<path d="M50 50C10 30 20 5 38 5c8 0 12 6 12 10 0-4 4-10 12-10 18 0 28 25-12 45z"/>'),
    'arch': (PAGE, '<path d="M10 50Q50 10 90 50H75Q50 25 25 50z"/>'),
    'wave': (PAGE, '<path d="M10 30Q20 10 30 30T50 30T70 30V50H10z"/>'),
    'ribbon': (PAGE, '<path d="M10 20C20 0 30 40 40 20S60 0 70 20L70 45C60 25 50 65 40 45S20 25 10 45z"/>'),
    'gear': (PAGE, '<g transform="translate(50,30)"><path d="M-4-20h8l2 6 6-2 4 7-5 4 5 4-4 7-6-2-2 6h-8l-2-6-6 2-4-7'
                   ' 5-4-5-4 4-7 6 2z"/></g>'),
    'mirrored': (PAGE, '<g transform="matrix(-1 0 0 1 90 0)"><path d="M10 10h30v10h-20v30h-10z"/></g>'),
    'slanted': (PAGE, '<circle cx="20" cy="25" r="15" transform="skewX(20)"/>'),
    'inches': ('xmlns="http://www.w3.org/2000/svg" width="2in" height="1in" viewBox="0 0 200 100"',
               '<path d="M20 20h100a30 30 0 0 1 0 60h-100z"/>'),
    'points': ('xmlns="http://www.w3.org/2000/svg" width="144pt" height="72pt" viewBox="0 0 508 254"',
               '<polygon points="50,50 450,50 450,150 250,200 50,150"/>'),
    'steps': (PAGE, '<g transform="translate(10)"><g transform="rotate(90 40 30)"><polygon points="20,10 60,10 60,20 '
                    '50,20 50,30 40,30 40,40 20,40"/></g></g>'),
    'window': (PAGE, '<path d="M10 10V50H90V10zM20 20H45V40H20zM55 20V40H80V20z"/>'),
    'used': (PAGE + ' xmlns:xlink="http://www.w3.org/1999/xlink"',
             '<defs><path id="leaf" d="M0 0C4-10 4-20 0-25C-4-20-4-10 0 0z"/></defs>'
             + ''.join('<use xlink:href="#leaf" transform="translate(50 30) rotate(%d) translate(0 -3)"/>' % a
                       for a in range(0, 360, 60))),
    'three': (PAGE, '<rect x="5" y="5" width="20" height="20"/><circle cx="50" cy="20" r="10"/>'
                    '<polygon points="70,30 95,30 95,50"/>'),
    'small': ('xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 1000 1000"',
             '<path d="M100 100h500a200 200 0 0 1 0 400h-500z"/>'),
}


def main():
    os.makedirs(OUT, exist_ok=True)
    for name, (head, inside) in FILES.items():
        with open(os.path.join(OUT, name + '.svg'), 'w', encoding='utf-8', newline='\n') as f:
            f.write('<svg %s>%s</svg>\n' % (head, inside))


main()
