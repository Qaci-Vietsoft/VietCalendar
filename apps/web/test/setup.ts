// The first-run tour would sit over every signed-in test; its own test turns it
// back on by setting `globalThis.showTour`.
const flags = globalThis as { showTour?: boolean };
if (typeof Storage !== 'undefined') {
  const read = Storage.prototype.getItem;
  Storage.prototype.getItem = function (key: string) {
    if (key === 'vietcalendar-tour' && !flags.showTour) return '"off"';
    return read.call(this, key);
  };
}
