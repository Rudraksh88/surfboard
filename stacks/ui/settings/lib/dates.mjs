// Dates in the user's time format (LC_TIME), for Presets and Updates. The page
// used Intl options that QV4 ignores, and WebKit read only LANG; the user
// chose their Plasma time format instead (2026-11-03). `words` comes from
// localeWords(Qt.locale()), so these stay testable in node.

// Qt's QML Locale: monthName(0-11, format), dayName(0 = Sunday, format) and
// dateFormat(format), with Locale.LongFormat 0 and Locale.ShortFormat 1. The
// short date pattern says whether the day goes before the month ("dd/MM/yy"
// in en_IN, "M/d/yy" in en_US).
export function localeWords(locale) {
  const months = [];
  const days = [];
  for (let month = 0; month < 12; month += 1) months.push(locale.monthName(month, 1));
  for (let day = 0; day < 7; day += 1) days.push(locale.dayName(day, 0));
  const pattern = String(locale.dateFormat(1));
  const d = pattern.indexOf('d');
  const m = pattern.indexOf('M');
  return { months, days, dayFirst: d >= 0 && m >= 0 && d < m };
}

const pad = (n) => (n < 10 ? '0' : '') + n;

/// "3 Aug" or "Aug 3".
export function dayMonth(date, words) {
  const month = words.months[date.getMonth()];
  return words.dayFirst ? `${date.getDate()} ${month}` : `${month} ${date.getDate()}`;
}

/// "3 Aug 2025" or "Aug 3, 2025".
export function dayMonthYear(date, words) {
  return words.dayFirst
    ? `${dayMonth(date, words)} ${date.getFullYear()}`
    : `${dayMonth(date, words)}, ${date.getFullYear()}`;
}

/// "Sunday".
export function weekday(date, words) {
  return words.days[date.getDay()];
}

/// The build stamp: "3 Nov, 09:05" or "Nov 3, 09:05" (24 h), else "unknown".
export function stamp(ms, words) {
  if (!ms) return 'unknown';
  const date = new Date(ms);
  return `${dayMonth(date, words)}, ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}
