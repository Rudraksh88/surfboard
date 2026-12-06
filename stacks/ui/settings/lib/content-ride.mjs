// How the search field's contents ride its glass (SearchField.qml): a value
// of the glass's springing motion (the bounce's scale, the drag's shift) is
// followed while the pointer holds it and on its way home after the release,
// but from the moment it first reaches or passes its rest, or comes within
// `snap` of it, the contents stay at rest and leave the spring's recoil and
// its long, tiny tail to the glass. Riding the tail moved the text and the
// magnifier by fractions of a device px for many frames, resampled each time,
// so they shook after the glass had all but settled (user). The Grid pill's
// contents keep out of its recoil the same way (SplitMotion.js contentX).

export function create() {
  return { home: true, side: 0 };
}

// One frame: the new state and the value the contents show.
export function ride(state, value, rest, held, snap) {
  let s = state;
  const offset = value - rest;
  if (held) {
    s = { home: false, side: 0 };
  } else if (!s.home) {
    // the side it was let go on, from the first frame after the release
    const side = s.side !== 0 ? s.side : Math.sign(offset);
    if (Math.abs(offset) < snap || Math.sign(offset) !== side) s = { home: true, side: 0 };
    else s = { home: false, side };
  }
  return { state: s, shown: s.home ? rest : value };
}
