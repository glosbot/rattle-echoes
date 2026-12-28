// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Small DOM helpers and the icons of the viewer: 24 x 24, the lines, and for some an area that is filled lightly.
const ICONS = {
  home: 'M4 11.5 12 5l8 6.5M6.5 10v9h11v-9',
  fit: 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5M9 9h6v6H9z',
  views: 'M12 3.5 19.5 8v8L12 20.5 4.5 16V8zM4.5 8l7.5 4.4L19.5 8M12 12.4v8.1',
  display: ['M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 4v16', 'M12 4a8 8 0 0 1 0 16z'],
  technical: 'M12 6.500 6 20M12 6.500 18 20M8.600 14.500h6.800M12 6.500V3.500',
  'see-through': ['M4 4h11v11H4zM9 9h11v11H9z', 'M9 9h6v6H9z'],
  section: ['M12 2.5v19M12 6.500H4.500v11H12M14.500 6.500h1.500M18.500 6.500h1V8M19.500 11v2M19.500 16v1.500h-1M16 17.500h-1.500', 'M12 6.500H4.500v11H12z'],
  explode: ['M12 2.500 20 6l-8 3.500L4 6zM12 14.500l8 3.500-8 3.500L4 18zM12 9.500v1.200M12 12.800v1.700', 'M12 14.500l8 3.500-8 3.500L4 18z'],
  'select-face': ['M10 17H4V4h13v6M12 12l8.500 3-3.700 1.800L15 20.500z', 'M4 4h13v6.500L10.500 11l1.500 6H4z'],
  'select-edge': ['M5.500 15.500 15.500 5.500M12 12l8.500 3-3.700 1.800L15 20.500zM4.500 15a1.500 1.500 0 1 0 0 3 1.500 1.500 0 0 0 0-3zM16.500 3a1.500 1.500 0 1 0 0 3 1.500 1.500 0 0 0 0-3z'],
  'measure-distance': 'M4 5v14M20 5v14M4 12h16M7.500 9 4.500 12l3 3M16.500 9l3 3-3 3',
  'measure-angle': 'M4 19h16M4 19 15 5M12.500 19a8.500 8.500 0 0 0-3.200-6.700',
  'measure-radius': 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 12l5.600-5.600M17.600 9.800V6.400h-3.400M12 11.900v.2',
};

export function el(tag, className, parent) {
  const n = document.createElement(tag);
  n.className = className;
  parent?.append(n);
  return n;
}

/** The icon `name` as an svg element; it takes the colour of the text around it. */
export function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('class', 'v3d-icon');
  svg.setAttribute('aria-hidden', 'true');
  for (const d of [ICONS[name]].flat()) {
    const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    path.setAttribute('d', d);
    svg.append(path);
  }
  return svg;
}
