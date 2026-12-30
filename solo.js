// Runs the table inside the page. app.js talks to it like to the server's WebSocket.
import init, { Solo } from './table.js';

const KEY = 'aufzug-solo';

/** A missing or unusable save, for example after an update, starts at an empty table. */
function load() {
  try {
    const saved = localStorage.getItem(KEY);
    const solo = saved && Solo.restore(saved);
    if (solo) return solo;
  } catch { /* private mode */ }
  return new Solo(crypto.getRandomValues(new BigUint64Array(1))[0]);
}

function openTable() {
  const solo = load();
  const socket = { readyState: WebSocket.OPEN };
  const show = () => socket.onmessage({ data: solo.view() });
  socket.send = (text) => {
    if ('token' in JSON.parse(text)) return show();
    if (solo.command(text)) {
      try { localStorage.setItem(KEY, solo.save()); } catch { /* private mode */ }
    } else {
      socket.onmessage({ data: '{"type":"error"}' });
    }
    show();
  };
  setInterval(() => {
    const start = performance.now();
    const changed = solo.tick();
    solo.pace(performance.now() - start);
    if (changed) show();
  }, 100);
  setTimeout(() => socket.onopen());
  return socket;
}

try {
  await init();
  globalThis.openTable = openTable;
  await import('./app.js');
} catch (error) {
  console.error(error);
  const notice = document.getElementById('notice');
  notice.textContent = navigator.language.startsWith('de')
    ? 'Das Spiel konnte nicht geladen werden. Bitte die Seite neu laden.'
    : 'The game could not be loaded. Please reload the page.';
  notice.hidden = false;
}
