// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The colours of the picture around the parts, light and dark. `plain`: behind them, above, below and the light behind the
// middle for black parts; `room`: the same in the realistic view; `edge`: on shaded parts, `pale`: on black ones;
// `rim`: around clear ones in the realistic view, none where the ground is dark enough to show them;
// `floor`: how much darker the ground of the realistic view gets where no light comes; `ghost`: times the opacity of the
// ghosts, because a little light on a dark ground is seen much more than a little shade on a bright one.
export const THEMES = {
  light: {
    plain: ['#f6f8fa', '#cdd5de', null], paper: '#ffffff', edge: '#1c232b', pale: '#8a95a1', line: '#1c232b', rim: '#8f979f', grid: '#5b6876', gridAlpha: 0.42,
    accent: '#0a6fe0', hover: '#3f97f5', shadow: 0.8, room: ['#f4f4f3', '#dcdcda', null], floor: 0.8, ghost: 1,
  },
  dark: {
    plain: ['#3a424b', '#1b1f24', '#697480'], paper: '#262b31', edge: '#0b0d10', pale: '#7f8a96', line: '#d5dce4', rim: null, grid: '#a9b6c4', gridAlpha: 0.2,
    accent: '#4da3ff', hover: '#86c1ff', shadow: 0.6, room: ['#3c3d40', '#232426', '#75787e'], floor: 0.7, ghost: 0.4,
  },
};
