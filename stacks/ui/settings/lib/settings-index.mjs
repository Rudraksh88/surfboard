// What the Settings search can find (docs/settings-search.md): the sidebar's
// sections, each section's groups, and each group's rows, as the sections
// declare them in sections/*.qml. The rows are written out here, not read from
// the live pages: a page exists only while it is open, and the index needs
// every page at once. stacks/settings-search.test.mjs reads the section files
// and fails when a group or a row label here and there disagree.
//
// A row is found again on its open page by its label (or `find`, a button's
// text), inside its group. A row hidden by another setting names that setting
// in `via` (first one shown wins), so a search for a hidden row shows what
// would reveal it. `synonyms` are words a person might type for the row that
// its label does not contain.

export const SECTIONS = [
  { id: 'appearance', label: 'Appearance', icon: 'palette', synonyms: ['look', 'theme', 'style', 'colors'] },
  { id: 'layout', label: 'Layout', icon: 'panels-top-left', synonyms: ['size', 'position', 'spacing'] },
  { id: 'behavior', label: 'Behavior', icon: 'rocket', synonyms: ['hiding', 'visibility'] },
  { id: 'previews', label: 'Window previews', icon: 'gallery-horizontal-end', synonyms: ['thumbnails', 'popup'] },
  { id: 'files', label: 'Files and menus', icon: 'menu', synonyms: ['recent', 'context menu'] },
  { id: 'stacks', label: 'Stacks', icon: 'stacks', synonyms: ['folders'] },
  { id: 'presets', label: 'Presets', icon: 'bookmark', synonyms: ['profiles', 'backup'] },
  { id: 'advanced', label: 'Advanced', icon: 'wrench', synonyms: ['debug', 'maintenance'] },
  { id: 'updates', label: 'Updates', icon: 'refresh-cw', synonyms: ['version', 'about'] },
];

// The plate's glass rows (sections/PlateRows.qml), for the dock plate, the
// Grid panel and the window-preview popup; `via` is appended to every row's
// own (the Grid's and the popup's rows hide while they match the plate).
function plateRows(subject, { outlineHint, blurRadius = true, radiusRow = true, via = [] }) {
  const outline = ['Outline style', ...via];
  const emphasis = ['Side emphasis', ...outline];
  const rows = [
    { label: 'Background color', hint: `Tint of the frosted ${subject}`, synonyms: ['tint', 'fill'], via },
    { label: 'Background opacity', hint: `Strength of the ${subject} tint`, synonyms: ['transparency', 'alpha'], via },
    { label: 'Outline style', hint: outlineHint, synonyms: ['glass', 'dual', 'border'], via },
    { label: 'Outer outline', hint: `Dark edge around the ${subject}`, synonyms: ['border'], via: outline },
    { label: 'Inner outline', hint: `Light inset edge inside the ${subject}`, synonyms: ['border'], via: outline },
    { label: 'Soft glow reach', hint: 'How far the broad highlight extends inward', via: outline },
    { label: 'Soft glow intensity', hint: 'Brightness of the broad highlight', via: outline },
    { label: 'Sharp rim reach', hint: 'How far the crisp highlight extends inward', synonyms: ['edge light'], via: outline },
    { label: 'Sharp rim intensity', hint: 'Brightness of the crisp highlight', synonyms: ['edge light'], via: outline },
    { label: 'Outer edge width', hint: 'Thickness of the dark boundary ring', synonyms: ['border'], via: outline },
    { label: 'Outer edge opacity', hint: 'Strength of the dark boundary ring', synonyms: ['border'], via: outline },
    { label: 'Side emphasis', hint: 'Darker sides, softer top and bottom', synonyms: ['plus darker'], via: outline },
    { label: 'Top & bottom', hint: 'Strength relative to the sides', via: emphasis },
    { label: 'Corner reach', hint: 'How far the darker sides wrap', via: emphasis },
  ];
  if (radiusRow) rows.push({ label: 'Corner radius', hint: `Rounding of the ${subject}`, synonyms: ['rounding', 'roundness'], via });
  if (blurRadius) rows.push({ label: 'Blur radius', hint: 'Compositor edge compensation', synonyms: ['frost'], via });
  rows.push({ label: 'Squircle character', hint: 'Cubic corner handle K', synonyms: ['k', 'smoothing', 'corner shape'], via });
  return rows;
}

const PLATE_SYNONYMS = ['background', 'glass'];
const VISIBILITY = ['Behavior mode'];

// section id → its groups in page order, each with its rows in page order
export const GROUPS = {
  appearance: [
    { title: 'Dock plate', synonyms: PLATE_SYNONYMS,
      rows: plateRows('plate', { outlineHint: 'Outline drawn around the dock plate' }) },
    { title: 'Counter badges', synonyms: ['badge', 'count'], rows: [
      { label: 'Show badges', hint: 'Mark icons with multiple open windows', synonyms: ['count', 'notification'] },
      { label: 'Badge label', hint: 'None keeps the badge without text', synonyms: ['asterisk', 'count'], via: ['Show badges'] },
      { label: 'Badge size', hint: 'Minimum diameter of the badge', via: ['Show badges'] },
      { label: 'Asterisk size', hint: 'SVG size inside the circular badge', via: ['Badge label', 'Show badges'] },
      { label: 'Text size', hint: 'Size of the badge label', synonyms: ['font'], via: ['Badge label', 'Show badges'] },
      { label: 'Background color', hint: 'Fill inside the badge', synonyms: ['tint', 'fill'], via: ['Show badges'] },
      { label: 'Text color', hint: 'Color of the badge label', synonyms: ['font'], via: ['Badge label', 'Show badges'] },
      { label: 'Outline color', hint: 'Edge around the badge', synonyms: ['border'], via: ['Show badges'] },
    ] },
    { title: 'Tooltip', synonyms: ['name label', 'app name'], rows: [
      { label: 'Show tooltips', hint: 'Name labels above hovered icons', synonyms: ['app name'] },
      { label: 'Vertical offset', hint: 'Distance above the icons', synonyms: ['height', 'gap'], via: ['Show tooltips'] },
      { label: 'Background color', hint: 'Tint of the frosted tooltip', synonyms: ['tint', 'fill'] },
      { label: 'Background opacity', hint: 'Strength of the tooltip tint', synonyms: ['transparency', 'alpha'] },
      { label: 'Outline style', hint: 'Outline drawn around the tooltip', synonyms: ['glass', 'dual', 'border'] },
      { label: 'Outer outline', hint: 'Dark edge around the tooltip', synonyms: ['border'], via: ['Outline style'] },
      { label: 'Inner outline', hint: 'Light inset edge inside the tooltip', synonyms: ['border'], via: ['Outline style'] },
      { label: 'Soft glow reach', hint: 'How far the broad tooltip highlight extends inward', via: ['Outline style'] },
      { label: 'Soft glow intensity', hint: 'Brightness of the broad tooltip highlight', via: ['Outline style'] },
      { label: 'Sharp rim reach', hint: 'How far the crisp tooltip highlight extends inward', synonyms: ['edge light'], via: ['Outline style'] },
      { label: 'Sharp rim intensity', hint: 'Brightness of the crisp tooltip highlight', synonyms: ['edge light'], via: ['Outline style'] },
      { label: 'Outer edge width', hint: "Thickness of the tooltip's dark boundary", synonyms: ['border'], via: ['Outline style'] },
      { label: 'Outer edge opacity', hint: "Strength of the tooltip's dark boundary", synonyms: ['border'], via: ['Outline style'] },
      { label: 'Side emphasis', hint: 'Darker sides, softer top and bottom', synonyms: ['plus darker'], via: ['Outline style'] },
      { label: 'Top & bottom', hint: 'Strength relative to the sides', via: ['Side emphasis', 'Outline style'] },
      { label: 'Corner reach', hint: 'How far the darker sides wrap', via: ['Side emphasis', 'Outline style'] },
      { label: 'Horizontal padding', hint: 'Space beside the tooltip label', synonyms: ['width'] },
      { label: 'Vertical padding', hint: 'Space above and below the label', synonyms: ['height'] },
      // two rows by this name, one per outline style; one is always shown
      { label: 'Body radius', hint: 'Corner radius of the squircle label body', synonyms: ['rounding', 'roundness'] },
      { label: 'Squircle character', hint: 'Cubic corner handle K for the Glass body', synonyms: ['k', 'smoothing', 'corner shape'], via: ['Outline style'] },
      { label: 'Arrow height', hint: 'Tip projection below body; zero hides the arrow', synonyms: ['pointer'] },
      { label: 'Arrow half-width', hint: 'Half of the arrow base', synonyms: ['pointer', 'arrow width'] },
      { label: 'Shoulder rounding', hint: 'Body transition; shares the arrow flank with tip rounding', synonyms: ['pointer'] },
      { label: 'Tip rounding', hint: 'Tip curve; shares the arrow flank with shoulder rounding', synonyms: ['pointer'] },
      { label: 'Blur inset', hint: 'Mask alignment compensation' },
      { label: 'Edge feather', hint: 'Antialiased edge coverage', synonyms: ['antialiasing', 'softness'] },
    ] },
  ],
  layout: [
    { title: 'Icons', rows: [
      { label: 'Icon size', hint: 'Resting tile and minimize target', synonyms: ['scale', 'bigger', 'smaller'] },
      { label: 'Automatically resize to fit', hint: 'Shrinks icons so a full dock stays on screen, even zoomed.', synonyms: ['auto fit', 'shrink'] },
      { label: 'Magnification', hint: 'Peak hover zoom', synonyms: ['zoom', 'magnify'] },
      { label: 'Zoom spread', hint: 'How far the zoom reaches from the cursor', synonyms: ['falloff', 'magnification'] },
      { label: 'Icon spacing', hint: 'Gap between resting tiles', synonyms: ['gap'] },
    ] },
    { title: 'Plate padding', synonyms: ['margins'], rows: [
      { label: 'Sides', hint: 'Clearance beside the icon row', synonyms: ['padding'] },
      { label: 'Top', hint: 'Clearance above resting icons', synonyms: ['padding'] },
      { label: 'Bottom', hint: 'Indicator and lower clearance', synonyms: ['padding'] },
      { label: 'Indicator size', hint: 'Running dot diameter', synonyms: ['dot', 'running'] },
      { label: 'Indicator offset', hint: 'Running dot distance from the edge', synonyms: ['dot', 'running'] },
    ] },
    { title: 'Screen placement', synonyms: ['position'], rows: [
      { label: 'Floating margin', hint: 'Gap between plate and screen edge', synonyms: ['distance', 'edge'] },
      { label: 'Top clearance', hint: 'Extra reserved work area', synonyms: ['strut'] },
    ] },
  ],
  behavior: [
    { title: 'Visibility', synonyms: ['hiding'], rows: [
      { label: 'Behavior mode', hint: 'How the dock shares the screen with windows',
        synonyms: ['auto hide', 'autohide', 'dodge windows', 'intellihide', 'always visible', 'windows go below', 'hide'] },
      { label: 'Match dock width', hint: "Reveal target follows the dock's current width", via: VISIBILITY },
      { label: 'Edge span', hint: 'Width of the centered reveal target', via: ['Match dock width', ...VISIBILITY] },
      { label: 'Edge sensitivity', hint: 'Reveal target depth above the screen edge', synonyms: ['trigger'], via: VISIBILITY },
      { label: 'Reveal delay', hint: 'Time held at the edge before showing', synonyms: ['show delay'], via: VISIBILITY },
      { label: 'Hide delay', hint: 'Grace period after leaving the dock', via: VISIBILITY },
      { label: 'Dodge clearance', hint: 'Extra gap kept clear around the dock', synonyms: ['gap'], via: VISIBILITY },
      { label: 'Slide duration', hint: 'Time taken to reveal or hide', synonyms: ['animation', 'speed'], via: VISIBILITY },
      { label: 'Show while tuning', hint: 'Keep the dock revealed while this window is open', synonyms: ['settings'], via: VISIBILITY },
    ] },
    { title: 'Dock', rows: [
      { label: 'Dock style', hint: 'Relationship to the bottom edge', synonyms: ['floating', 'docked'] },
      { label: 'Launch animation', hint: 'Feedback while an application starts', synonyms: ['bounce', 'elastic'] },
    ] },
    { title: 'Windows', rows: [
      { label: 'Current desktop only', hint: 'Show only windows on the active virtual desktop', synonyms: ['workspace'] },
    ] },
    { title: 'Timing', synonyms: ['delay'], rows: [
      { label: 'Hover intent', hint: 'Delay before magnification begins', synonyms: ['zoom delay'] },
      { label: 'Preview dwell', hint: 'Wait before window previews open', synonyms: ['delay', 'thumbnails'] },
      { label: 'Popup grace', hint: 'Time allowed to reach the preview', synonyms: ['delay'] },
    ] },
  ],
  previews: [
    { title: 'Window previews', synonyms: ['thumbnails'], rows: [
      { label: 'Single-window previews', hint: 'Show a popup even when an app has one window' },
    ] },
    { title: 'Popup size', synonyms: ['thumbnails'], rows: [
      { label: 'Thumbnail width', hint: 'Width of each captured window', synonyms: ['size'] },
      { label: 'Thumbnail height', hint: 'Height of each captured window', synonyms: ['size'] },
      { label: 'Tile spacing', hint: 'Gap between window previews', synonyms: ['gap'] },
      { label: 'Panel padding', hint: 'Clearance around the popup content', synonyms: ['margin'] },
      { label: 'Popup timing…', hint: 'Dwell and grace are set under Behavior', synonyms: ['delay'] },
    ] },
    { title: 'Popup appearance', synonyms: PLATE_SYNONYMS, rows: [
      { label: 'Corner radius', hint: 'Rounding of the popup', synonyms: ['rounding', 'roundness'] },
      { label: 'Match dock plate', hint: "Give the popup the dock plate's glass", synonyms: ['inherit', 'same as plate'] },
      ...plateRows('popup', {
        outlineHint: 'Outline drawn around the popup', blurRadius: false, radiusRow: false, via: ['Match dock plate'],
      }),
    ] },
  ],
  files: [
    { title: 'Recent files', synonyms: ['history', 'documents'], rows: [
      { label: 'Show Recent Files', hint: 'App-specific document history in dock menus', synonyms: ['history', 'documents'] },
      { label: 'Items per application', hint: 'Maximum entries in the Recents submenu', synonyms: ['limit', 'count'] },
    ] },
    { title: 'Context menus', synonyms: ['right click'], rows: [
      { label: 'Show menu arrows', hint: 'Point context menus toward their dock icons', synonyms: ['pointer'] },
      { label: 'Media controls', hint: 'MPRIS playback actions when an app is playing', synonyms: ['music', 'play', 'pause'] },
      { label: 'Places and devices', hint: 'File-manager locations and mounted drives', synonyms: ['drives', 'mounts', 'usb'] },
    ] },
    { title: 'Per-app Recent Files', synonyms: ['app rules', 'exclude', 'override'], rows: [] },
  ],
  stacks: [
    { title: 'Grid', synonyms: PLATE_SYNONYMS, rows: [
      { label: 'Selection color', hint: 'Fill behind selected files and search text', synonyms: ['highlight', 'accent'] },
      { label: 'Custom color', hint: 'Color of the selection fill', synonyms: ['highlight'], via: ['Selection color'] },
      { label: 'Custom opacity', hint: 'Strength of the selection fill', synonyms: ['highlight'], via: ['Selection color'] },
      { label: 'Match dock plate', hint: "Give the Grid panel the dock plate's glass", synonyms: ['inherit', 'same as plate'] },
      ...plateRows('Grid panel', {
        outlineHint: 'Outline drawn around the Grid panel', blurRadius: false, via: ['Match dock plate'],
      }),
    ] },
    { title: 'Thumbnails', synonyms: ['photos', 'images'], rows: [
      { label: 'Frame width', hint: 'Border around photo previews', synonyms: ['border'] },
      { label: 'Frame color', hint: 'Color of the photo border', synonyms: ['border'] },
      { label: 'Frame opacity', hint: 'Strength of the photo border', synonyms: ['border'] },
      { label: 'Corner radius', hint: 'Rounding of photo previews', synonyms: ['rounding', 'roundness'] },
      { label: 'Drop shadow', hint: 'Shadow beneath photo and video previews' },
    ] },
    { title: 'Video previews', synonyms: ['movies'], rows: [
      { label: 'Video previews', hint: 'Show a frame from each video', synonyms: ['ffmpeg'] },
      { label: 'Size limit', hint: 'Larger videos keep their icon', synonyms: ['megabytes'], via: ['Video previews'] },
    ] },
    { title: 'Fan', rows: [
      { label: 'Curve', hint: 'How far the top of the Fan leans right', synonyms: ['bend', 'tilt'] },
    ] },
    { title: 'New folders', synonyms: ['pins', 'defaults'], rows: [
      { label: 'Opens as', hint: 'View for folders you pin from now on', synonyms: ['view', 'grid', 'fan'] },
      { label: 'Sorted by', hint: 'Order for folders you pin from now on', synonyms: ['sort', 'order'] },
      { label: 'Fan items', hint: 'What Default means for a Fan', synonyms: ['limit', 'count'] },
      { label: 'Grid items', hint: 'What Default means for a Grid', synonyms: ['limit', 'count'] },
    ] },
    { title: 'Preview cache', synonyms: ['disk', 'memory'], rows: [
      { label: 'Cache size', hint: 'Previews kept across folders', synonyms: ['megabytes'] },
    ] },
  ],
  presets: [
    { title: 'Current baseline', rows: [
      { label: 'Export…', find: 'Export…', hint: 'Write the settings the dock is running right now to a file', synonyms: ['save', 'file'] },
      { label: 'Restore defaults', find: 'Restore defaults', hint: 'Make factory defaults the baseline', synonyms: ['reset', 'factory'] },
    ] },
    { title: 'Export options', rows: [
      { label: 'Include pins', hint: 'Embed a portable copy of the dock layout in exported files' },
    ] },
    { title: 'Save current settings', rows: [
      { label: 'Save preset', find: 'Save preset', hint: 'Save the current settings under a name' },
    ] },
    { title: 'Saved presets', rows: [
      { label: 'Import preset…', find: 'Import preset…', hint: 'Add a preset file to this list', synonyms: ['load', 'file'] },
    ] },
  ],
  advanced: [
    { title: 'Maintenance', rows: [
      { label: 'Reload Dock UI', find: 'Reload Dock UI', hint: 'Rebuild the dock from your pins and settings', synonyms: ['refresh'] },
      { label: 'Restart Surfboard', find: 'Restart Surfboard', hint: 'Restart the whole app' },
      { label: 'Copy Diagnostics', find: 'Copy Diagnostics', hint: 'Copy the raw state for a bug report', synonyms: ['debug', 'logs'] },
    ] },
    { title: 'Status', rows: [
      { label: 'Blur preview', hint: 'Blur follows your edits as you make them', synonyms: ['kwin', 'better blur'] },
      { label: 'Blur saved to KWin', hint: 'KWin keeps these blur settings after a restart', synonyms: ['better blur'] },
      { label: 'Window preview helper', hint: 'Draws the window thumbnails above the dock', synonyms: ['thumbnails'] },
    ] },
  ],
  updates: [
    { title: 'Software update', synonyms: ['upgrade', 'version'], rows: [
      { label: 'Check for Updates', find: 'Check for Updates', hint: 'Compare the running build with the source tree', synonyms: ['upgrade'] },
      { label: 'This build', hint: 'Version and build date', synonyms: ['version'] },
      { label: 'Update from source', hint: 'The command that builds and installs the latest source', synonyms: ['git', 'build'] },
    ] },
    { title: 'About', synonyms: ['credits'], rows: [
      { label: 'Rudraksh Tripathi', hint: 'Design and development', synonyms: ['author', 'developer'] },
      { label: 'Source code', hint: 'github.com/Rudraksh88/surfboard', synonyms: ['github', 'repository'] },
      { label: 'Report an issue', hint: 'Bugs, papercuts and ideas', synonyms: ['bug', 'feedback'] },
    ] },
  ],
};

// One flat list in page order: each section, then its groups, then their
// rows. `id` names an entry for good (never its place in a result list).
export function entries() {
  const out = [];
  for (const section of SECTIONS) {
    out.push({ id: section.id, kind: 'section', section: section.id, sectionLabel: section.label,
               group: '', label: section.label, hint: '', synonyms: section.synonyms || [], via: [], find: '' });
    for (const group of GROUPS[section.id] || []) {
      const groupId = `${section.id}/${group.title}`;
      out.push({ id: groupId, kind: 'group', section: section.id, sectionLabel: section.label,
                 group: group.title, label: group.title, hint: '', synonyms: group.synonyms || [], via: [], find: '' });
      for (const row of group.rows) {
        out.push({ id: `${groupId}/${row.label}`, kind: 'row', section: section.id, sectionLabel: section.label,
                   group: group.title, label: row.label, hint: row.hint || '', synonyms: row.synonyms || [],
                   via: row.via || [], find: row.find || row.label });
      }
    }
  }
  return out;
}

export function sectionLabel(id) {
  const section = SECTIONS.find(s => s.id === id);
  return section ? section.label : '';
}

export function sectionIcon(id) {
  const section = SECTIONS.find(s => s.id === id);
  return section ? section.icon : '';
}
