// Where a search result is on its open page (docs/settings-search.md): the
// row to glide to and flash, found by what the page shows, not by place.
// Works on the page's items as they are (QML items, or plain objects in the
// tests): a group is an item with a `title` and a `card` (GroupBlock), a row
// an item with a non-empty `label`, a button one with that `text`.

function children(item) {
  return item && item.children ? Array.from(item.children) : [];
}

// The first item under `root` (itself included), depth first, that `test`
// accepts; hidden items and what is in them are skipped when `shown`.
function first(root, test, shown) {
  if (!root || (shown && root.visible === false)) return null;
  if (test(root)) return root;
  for (const child of children(root)) {
    const found = first(child, test, shown);
    if (found) return found;
  }
  return null;
}

export function findGroup(page, title) {
  return first(page, item => item.card !== undefined && item.card !== null && item.title === title, false);
}

// The row holding `item`: the first of it and its ancestors with a label,
// else the card's child it sits in (a row of buttons).
export function rowOf(item, card) {
  for (let at = item; at && at !== card; at = at.parent) {
    if (typeof at.label === 'string' && at.label !== '') return at;
    if (at.parent === card) return at;
  }
  return item;
}

// { item, kind } for an index entry on `page`: its row ('row'); hidden, the
// first of its `via` rows shown ('via'); else its group's card ('group').
// null for a section, or a group the page does not have.
export function findTarget(page, entry) {
  if (!page || !entry || entry.kind === 'section') return null;
  const group = findGroup(page, entry.group);
  if (!group) return null;
  if (entry.kind === 'row') {
    const names = [entry.find || entry.label].concat(Array.from(entry.via || []));
    for (let i = 0; i < names.length; i++) {
      const name = names[i];
      const hit = first(group.card, item => item !== group.card
        && ((typeof item.label === 'string' && item.label === name)
          || (typeof item.text === 'string' && item.text === name && typeof item.label !== 'string')), true);
      if (hit) return { item: rowOf(hit, group.card), kind: i === 0 ? 'row' : 'via' };
    }
  }
  return { item: group.card.parent || group.card, kind: 'group' };
}
