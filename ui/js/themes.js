// The look of the whole system in one choice: like Windows, macOS, Linux, Android, or PraxelOS itself.
// A look only fills in preferences (`set`), so every part of it can be changed afterwards. How its bars, windows and
// menus are drawn is in css/os.css. All of it was drawn for PraxelOS: no logo, icon or picture of another maker is in
// here, the typefaces are free ones (ui/fonts), and the names only say what a look resembles.
//   accent, sheet, bar   [by day, by night]: buttons, the surface words in that colour stand on, the bar
//   start                what the button for all apps is called; last: it stands at the end of the dock
//   find                 a search field stands beside it
//   menus                a menu bar for the open app; swell: icons grow under the pointer
//   overview             the corner of the bar opens all apps, and a power button opens the system menu
//   classic              it had one set of colours: "follow this device" means the light ones
//   numeric, desk        the date in figures; a corner that shows the desktop
/** By day with the light colours, by night with the dark ones, as these systems do it. */
const wall = (id, seed = 1, hour = 'theme') => ({ kind: 'scene', id, seed, hour, dim: 0 });
const dock = (pos, size, hide = false) => ({ pos, size, hide });

export const OS = {
  praxel: {
    name: 'PraxelOS', about: 'Ink, paper and paint: the look it was made with',
    set: { style: 'home', menu: 'boards', tasks: 'middle', ctl: 'print', frame: 'tab', buttons: 'right', pack: 'objects', plate: 'square', paint: '#2C5648', accent: '#E0A458', iconSize: 64, dock: dock('bottom', 52), wallpaper: wall('harbour', 4, 'auto') },
  },
  windows: {
    name: 'Windows 11', about: 'Icons in the middle of the taskbar, a Start menu and snap layouts',
    accent: ['#0067C0', '#4CC2FF'], sheet: ['#E5E5E5', '#3A3A3A'], bar: ['#EEF2F8', '#1C1F26'], start: 'Start', find: true, numeric: true, desk: true,
    set: { style: 'taskbar', menu: 'start', tasks: 'middle', ctl: 'flat', frame: 'bar', buttons: 'right', pack: 'objects', plate: 'soft', iconSize: 50, dock: dock('bottom', 34), wallpaper: wall('folds') },
  },
  mac: {
    name: 'macOS', about: 'A menu bar above, a floating dock below, round window buttons',
    accent: ['#0068DA', '#0A6FDC'], sheet: ['#E4E4E7', '#3C3C3F'], bar: ['#F0F0F2', '#1B1B1D'], menus: true, swell: true,
    set: { style: 'desktop', menu: 'grid', tasks: 'middle', ctl: 'lights', frame: 'bar', buttons: 'left', pack: 'tiles', plate: 'squircle', iconSize: 58, dock: dock('bottom', 50), wallpaper: wall('swell') },
  },
  ubuntu: {
    name: 'Ubuntu', about: 'A black bar with the clock in the middle, the dock down the left',
    accent: ['#C6431A', '#E95420'], sheet: ['#E2E2E2', '#464646'], bar: ['#131313', '#131313'], start: 'Show apps', last: true, overview: true,
    set: { style: 'desktop', menu: 'grid', tasks: 'middle', ctl: 'round', frame: 'bar', buttons: 'right', pack: 'tiles', plate: 'soft', iconSize: 58, dock: dock('left', 46), wallpaper: wall('ember') },
  },
  gnome: {
    name: 'Fedora', about: 'GNOME as it comes: quiet, rounded and out of your way',
    accent: ['#1C71D8', '#3584E4'], sheet: ['#E4E4E6', '#48484C'], bar: ['#000000', '#000000'], start: 'Show apps', last: true, overview: true,
    set: { style: 'desktop', menu: 'grid', tasks: 'middle', ctl: 'round', frame: 'bar', buttons: 'right', pack: 'objects', plate: 'soft', iconSize: 60, dock: dock('bottom', 48), wallpaper: wall('swell', 7) },
  },
  kde: {
    name: 'KDE Plasma', about: 'A floating panel, a menu with everything in it, crisp windows',
    accent: ['#3DAEE9', '#3DAEE9'], sheet: ['#E0E2E4', '#41474D'], bar: ['#EFF0F1', '#2A2E32'], start: 'Applications',
    set: { style: 'taskbar', menu: 'list', tasks: 'left', ctl: 'line', frame: 'bar', buttons: 'right', pack: 'objects', plate: 'soft', iconSize: 52, dock: dock('bottom', 32), wallpaper: wall('facets') },
  },
  mint: {
    name: 'Linux Mint', about: 'A dark panel along the bottom, a green menu and calm windows',
    accent: ['#1F7E3B', '#4FC173'], sheet: ['#E2E2E2', '#4C4C4C'], bar: ['#2B2B2B', '#2B2B2B'], start: 'Menu', desk: true,
    set: { style: 'taskbar', menu: 'list', tasks: 'left', ctl: 'leaf', frame: 'bar', buttons: 'right', pack: 'tiles', plate: 'soft', iconSize: 50, dock: dock('bottom', 30), wallpaper: wall('tea', 3) },
  },
  android: {
    name: 'Android', about: 'Round icons, large corners, and every surface tinted in your colour',
    accent: ['#2F6B4F', '#93D5B0'], sheet: ['#DFE6E0', '#3A443D'], bar: ['#E9F0EA', '#161D18'], start: 'All apps', tint: true,
    set: { style: 'taskbar', menu: 'grid', tasks: 'middle', ctl: 'soft', frame: 'bar', buttons: 'right', pack: 'plates', plate: 'round', iconSize: 56, dock: dock('bottom', 40), wallpaper: wall('pebbles') },
  },
  xp: {
    name: 'Windows XP', about: 'Blue windows, a green start button and a hill under a blue sky',
    accent: ['#2A5DB0', '#7FB2FF'], sheet: ['#E3DFCB', '#3F3F3F'], bar: ['#245EDC', '#16181D'], start: 'start', classic: true,
    set: { style: 'taskbar', menu: 'list', tasks: 'names', ctl: 'candy', frame: 'bar', buttons: 'right', pack: 'objects', plate: 'soft', iconSize: 48, dock: dock('bottom', 28), wallpaper: wall('meadow') },
  },
  w95: {
    name: 'Windows 95', about: 'Grey steel, hard edges and icons made of large pixels',
    accent: ['#000080', '#8FB4FF'], sheet: ['#C0C0C0', '#4A4A4A'], bar: ['#C0C0C0', '#3A3A3A'], start: 'Start', classic: true,
    set: { style: 'taskbar', menu: 'list', tasks: 'names', ctl: 'steel', frame: 'bar', buttons: 'right', pack: 'pixels', plate: 'soft', iconSize: 48, dock: dock('bottom', 26), wallpaper: { kind: 'plain', ink: '#008080', dim: 0 } },
  },
};
/** The parts a look is made of, for whoever wants to mix them. */
export const MENUS = [['boards', 'Boards'], ['start', 'Start menu'], ['list', 'List with groups'], ['grid', 'Whole screen']];
export const CTLS = [['print', 'Printed'], ['flat', 'Flat'], ['lights', 'Coloured'], ['round', 'Round'], ['line', 'Lines'], ['leaf', 'Green'], ['soft', 'Soft'], ['candy', 'Glossy'], ['steel', 'Steel']];
export const osOf = (id) => (id !== 'praxel' && Object.hasOwn(OS, id || '') ? OS[id] : null);
