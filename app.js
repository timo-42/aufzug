// The table owns the rules. This page shows its state and sends commands.
const TEXT = {
  de: {
    ranks: { 11: 'B', 12: 'D', 13: 'K', 14: 'A' },
    suits: { clubs: 'Kreuz', spades: 'Pik', hearts: 'Herz', diamonds: 'Karo' },
    other: 'English', rules: 'Regeln', sheet: 'Punkte', sheetHint: 'Stiche: gemacht/angesagt', leave: 'Aufstehen', stop: 'Spiel beenden',
    menu: 'Menü', stopSure: 'Das Spiel für alle beenden? Der Punktestand geht verloren.', stopSolo: 'Das Spiel beenden? Der Punktestand geht verloren.',
    leaveSure: 'Den Platz freigeben? Ein Bot spielt dann für dich weiter.',
    welcome: 'Setz dich an den Tisch', name: 'Dein Name', sit: 'Platz nehmen',
    watching: 'Du schaust zu. Alle vier Plätze sind besetzt.', watch: 'Du schaust zu.',
    lobby: 'Wer spielt mit?', free: 'frei, sonst spielt ein Bot', you: 'du', away: 'gerade weg',
    botPlays: 'Bot spielt', bot: 'Bot', invite: (a) => `Mitspieler öffnen im selben Netz ${a}`,
    thisPc: (port) => `die IP-Adresse dieses Geräts${port && ` mit Port ${port}`}`,
    start: 'Spiel starten', waitStart: 'Gleich geht es los. Jeder am Tisch kann das Spiel starten.',
    round: (r, n) => `Runde ${r} von 19, ${n} Karten`, trump: 'Trumpf', last: 'Letzter Stich', order: 'Bei gleichem Wert', before: ' vor ',
    dealer: 'Geber', points: (n) => `${n} P.`, bidIs: (n) => `Ansage ${n}`, tricksHead: 'Stiche', roundHead: 'Runde', total: 'Gesamt', tricks: (w, b) => `${w} von ${b}`, open: '–',
    ask: 'Wie viele Stiche sagst du an?', forbidden: (n) => `${n} geht nicht: Die Summe wäre genau die Kartenzahl.`,
    sum: (a, n) => `Ansagen zusammen: ${a} bei ${n} Stichen`,
    bidding: (p) => `${p} sagt an`, playing: (p) => `${p} spielt`,
    yourBid: 'Du bist dran: Stiche ansagen', yourTurn: 'Du bist dran', mustTrump: 'Du bist dran: Trumpf spielen', anyCard: 'Du bist dran: freie Wahl',
    takes: (p) => `${p} macht den Stich`, youTake: 'Du machst den Stich',
    roundOver: 'Runde vorbei', next: 'Weiter', waiting: (p) => `Warte auf ${p}. Nach einer Minute geht es von selbst weiter.`,
    won: (p) => `${p} gewinnt!`, wonMany: (p) => `${p} gewinnen!`, youWon: 'Du gewinnst!', again: 'Zurück zum Tisch',
    cards: 'Karten', close: 'Schließen', refused: 'Das ging gerade nicht. Bitte noch einmal versuchen.', offline: 'Verbindung verloren. Neuer Versuch …',
    replaced: 'Das Spiel ist in einem anderen Tab offen. Zum Weiterspielen hier neu laden.',
    ruleList: [
      'Gespielt werden 19 Runden mit 3, 4 … 12 … 4, 3 Karten.',
      'Die aufgedeckte Karte zeigt den Trumpf der Runde.',
      'Reihum sagt jeder an, wie viele Stiche er macht. Der Geber ist zuletzt dran. Die Summe darf nicht genau der Kartenzahl entsprechen.',
      'Wer Trumpf hat, muss Trumpf spielen, auch beim Ausspielen. Überstechen muss man nicht.',
      'Wer keinen Trumpf hat, spielt, was er will. Farbe bekennen muss man nicht.',
      'Der höchste Trumpf macht den Stich. Liegt kein Trumpf, zählt die höchste Karte: 2 bis 10, Bube, Dame, König, Ass. Bei gleichem Wert gilt Kreuz vor Pik vor Herz vor Karo.',
      'Der Spieler nach dem Geber spielt zuerst aus, danach immer, wer den Stich gemacht hat.',
      'Richtig angesagt: 10 Punkte und 2 pro Stich. Falsch angesagt: minus 2 für jeden Stich daneben.',
    ],
  },
  en: {
    ranks: { 11: 'J', 12: 'Q', 13: 'K', 14: 'A' },
    suits: { clubs: 'Clubs', spades: 'Spades', hearts: 'Hearts', diamonds: 'Diamonds' },
    other: 'Deutsch', rules: 'Rules', sheet: 'Scores', sheetHint: 'Tricks: won/bid', leave: 'Leave seat', stop: 'End match',
    menu: 'Menu', stopSure: 'End the match for everybody? The scores will be lost.', stopSolo: 'End the match? The scores will be lost.',
    leaveSure: 'Give up your seat? A bot will play on for you.',
    welcome: 'Take a seat at the table', name: 'Your name', sit: 'Sit down',
    watching: 'You are watching. All four seats are taken.', watch: 'You are watching.',
    lobby: 'Who is playing?', free: 'free, or a bot plays', you: 'you', away: 'away',
    botPlays: 'bot plays', bot: 'bot', invite: (a) => `Others on the same network open ${a}`,
    thisPc: (port) => `this device’s IP address${port && ` with port ${port}`}`,
    start: 'Start match', waitStart: 'Starting soon. Anyone at the table can start the match.',
    round: (r, n) => `Round ${r} of 19, ${n} cards`, trump: 'Trump', last: 'Last trick', order: 'Equal ranks', before: ' over ',
    dealer: 'dealer', points: (n) => `${n} pts`, bidIs: (n) => `Bid ${n}`, tricksHead: 'Tricks', roundHead: 'Round', total: 'Total', tricks: (w, b) => `${w} of ${b}`, open: '–',
    ask: 'How many tricks will you take?', forbidden: (n) => `${n} is not allowed: the total would equal the number of cards.`,
    sum: (a, n) => `Bids add up to ${a} for ${n} tricks`,
    bidding: (p) => `${p} is bidding`, playing: (p) => `${p} is playing`,
    yourBid: 'Your turn: place your bid', yourTurn: 'Your turn', mustTrump: 'Your turn: play a trump', anyCard: 'Your turn: play any card',
    takes: (p) => `${p} wins the trick`, youTake: 'You win the trick',
    roundOver: 'Round over', next: 'Continue', waiting: (p) => `Waiting for ${p}. The next round starts by itself after a minute.`,
    won: (p) => `${p} wins!`, wonMany: (p) => `${p} win!`, youWon: 'You win!', again: 'Back to the table',
    cards: 'Cards', close: 'Close', refused: 'That did not work. Please try again.', offline: 'Connection lost. Trying again …',
    replaced: 'The game is open in another tab. Reload here to continue in this one.',
    ruleList: [
      'You play 19 rounds with 3, 4 … 12 … 4, 3 cards.',
      'The card turned face up shows the trump suit of the round.',
      'In turn, everybody bids how many tricks they will win. The dealer goes last. The total may not equal the number of cards.',
      'If you hold a trump, you must play a trump, even when leading. You need not beat the others.',
      'If you hold no trump, play anything. You need not follow suit.',
      'The highest trump wins the trick. Without a trump the highest card wins: 2 to 10, jack, queen, king, ace. If they are equal, clubs beat spades, then hearts, then diamonds.',
      'The player after the dealer leads first, then always the winner of the last trick.',
      'Correct bid: 10 points plus 2 per trick. Missed bid: minus 2 for each trick you are off.',
    ],
  },
};

/** Set by solo.js when the table runs inside this page: a stand-in for the WebSocket. */
const SOLO = globalThis.openTable;
const LOCAL = /^(localhost|127\.|\[::1\])/;
// The Android app opens its own table through 127.0.0.1 and passes the address for the others.
const SHARED = new URLSearchParams(location.search).get('address');
const $ = (id) => document.getElementById(id);
const store = {
  get(key) { try { return localStorage.getItem(key); } catch { return null; } },
  set(key, value) { try { localStorage.setItem(key, value); } catch { /* private mode */ } },
};
let lang = store.get('aufzug-lang') || (navigator.language.startsWith('de') ? 'de' : 'en');
let t = TEXT[lang] || TEXT.de;
let token = store.get('aufzug-token');
if (!token) {
  token = [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join('');
  store.set('aufzug-token', token);
}

let socket = null;
let state = null;
let replaced = false;
let connected = false;
let shownTrick = 0;
/** The control that had the focus, and those that vanish once used. */
let focusKey = null;
const MOVE = /^(card|bid|next|start)/;
let wasMyTurn = false;
/** This player has left the final result, which stays open for the others. */
let leftResult = false;
/** The names at the end of the match. Whoever leaves later still counts as the winner. */
let finalNames = null;
let finalYou = null;
let pressTimer = 0;
let onlyCloses = false;
let pressed = false;
let renderLater = false;

/** Builds an element. Strings become text nodes, so names are never parsed as HTML. */
function h(tag, props, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props || {})) {
    if (key.startsWith('on')) node.addEventListener(key.slice(2), value);
    else if (value === true) node.setAttribute(key, '');
    else if (value !== false && value != null) node.setAttribute(key, value);
  }
  node.append(...children.flat(2).filter((child) => child != null && child !== false));
  return node;
}

function send(command) {
  if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify(command));
}

function suitIcon(suit) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('aria-hidden', 'true');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', `#${suit}`);
  svg.append(use);
  svg.classList.add(suit);
  return svg;
}

const cardName = (card) => `${t.suits[card.suit]} ${t.ranks[card.rank] || card.rank}`;

function cardView(card, props = {}, extra = '') {
  const rank = String(t.ranks[card.rank] || card.rank);
  const red = card.suit === 'hearts' || card.suit === 'diamonds' ? 'red' : '';
  const corner = () => h('span', { 'aria-hidden': 'true' }, h('i', null, rank), suitIcon(card.suit));
  const button = Boolean(props.onclick) || 'disabled' in props;
  return h(button ? 'button' : 'div', {
    class: `card ${red} ${extra}`, role: button ? null : 'img',
    'aria-label': cardName(card), ...props,
  }, corner(), suitIcon(card.suit), corner());
}

/** The suits from strong to weak, which decide between equal cards. Trump stands above them. */
function suitOrder(trump) {
  const suits = ['clubs', 'spades', 'hearts', 'diamonds'].filter((suit) => suit !== trump);
  return h('div', { class: 'order' }, h('small', { class: 'soft' }, t.order),
    h('div', { role: 'img', 'aria-label': suits.map((suit) => t.suits[suit]).join(t.before) },
      suits.map((suit, i) => [i > 0 && h('span', null, '>'), suitIcon(suit)])));
}

const same = (a, b) => a.suit === b.suit && a.rank === b.rank;
const signed = (n) => (n > 0 ? `+${n}` : String(n).replace('-', '−'));
const nameOf = (seat) => finalNames?.[seat] ?? state.seats[seat].name;
const played = ({ seat, card }) => `${nameOf(seat)}: ${cardName(card)}`;
const points = (n) => t.points(n).replace('-', '−');
const small = matchMedia('(max-width: 1080px), (max-height: 500px)');

function setText(id, text) {
  if ($(id).textContent !== text) $(id).textContent = text;
}

function askName() {
  const input = h('input', {
    id: 'name', 'data-key': 'name', maxlength: 24, required: true, autocomplete: 'nickname',
    'aria-label': t.name, placeholder: t.name, value: store.get('aufzug-name') || '',
  });
  return h('form', {
    onsubmit: (event) => {
      event.preventDefault();
      if (!input.value.trim()) return;
      store.set('aufzug-name', input.value.trim());
      send({ type: 'sit', name: input.value });
    },
  }, input, h('button', { class: 'main', 'data-key': 'sit' }, t.sit));
}

function lobbyView() {
  const seated = state.you != null;
  return h('section', { class: 'panel' },
    h('h2', null, seated ? t.lobby : t.welcome),
    !seated && (state.can_sit ? askName() : h('p', null, t.watching)),
    h('ul', { class: 'chairs' }, state.seats.map((seat, i) => h('li', null,
      h('span', { class: seat.bot ? 'soft' : '' }, seat.bot ? t.free : seat.name),
      h('span', { class: 'soft' }, i === state.you ? t.you : seat.away ? t.away : '')))),
    seated && h('button', { class: 'main', 'data-key': 'start', onclick: () => {
      // Somebody else may have started while this button was held down.
      if (state.game && state.game.phase !== 'game_over') return;
      send({ type: 'start' });
    } }, t.start),
    !seated && state.seats.some((seat) => !seat.bot) && h('p', { class: 'soft' }, t.waitStart),
    !SOLO && h('p', { class: 'soft' }, t.invite(SHARED || (LOCAL.test(location.hostname) ? t.thisPc(location.port) : location.host))));
}

function seatView(index, position) {
  const seat = state.seats[index];
  const game = state.game;
  const active = game.turn === index && (game.phase === 'bidding' || game.phase === 'playing');
  const notes = [seat.bot ? t.bot : seat.bot_plays ? t.botPlays : seat.away ? t.away : null,
    game.dealer === index ? t.dealer : null].filter(Boolean).join(', ');
  // A card on the table can still win its trick.
  const chances = seat.cards + (game.phase === 'playing' && game.trick.some((one) => one.seat === index) ? 1 : 0);
  const missed = seat.won > seat.bid || seat.won + chances < seat.bid;
  let [tone, bid] = ['soft', t.open];
  if (seat.bid != null && game.phase === 'bidding') [tone, bid] = ['', t.bidIs(seat.bid)];
  else if (seat.bid != null) {
    const hit = seat.won === seat.bid;
    tone = missed ? 'bad' : hit ? 'good' : '';
    bid = `${t.tricks(seat.won, seat.bid)}${missed ? ' ✗' : hit ? ' ✓' : ''}`;
  }
  return h('div', { class: `seat pos${position} ${active ? 'turn' : ''}` },
    h('b', { title: nameOf(index) }, nameOf(index)),
    h('span', { class: `bid ${tone}` }, bid),
    h('small', null, [points(seat.score), notes].filter(Boolean).join(' · ')));
}

function bidView() {
  const { game } = state;
  return [
    h('h2', null, t.ask),
    h('div', { class: 'bids', role: 'group', tabindex: '-1', 'aria-label': t.ask }, Array.from({ length: game.cards + 1 }, (_, bid) => h('button', {
      'data-key': `bid-${bid}`, disabled: bid === game.forbidden_bid,
      title: bid === game.forbidden_bid ? t.forbidden(bid) : null, onclick: () => send({ type: 'bid', bid }),
    }, String(bid)))),
    game.forbidden_bid != null && h('p', { class: 'soft forbidden' }, t.forbidden(game.forbidden_bid)),
  ];
}

function trickView(base) {
  const { game } = state;
  const animate = game.trick.length > shownTrick;
  return h('div', { class: 'trick' }, [0, 1, 2, 3].map((position) => {
    const seat = (base + position) % 4;
    const at = game.trick.findIndex((one) => one.seat === seat);
    const fresh = animate && at === game.trick.length - 1 ? 'new' : '';
    return h('div', { class: `slot slot${position} ${game.trick_winner === seat ? 'won' : ''}` },
      at >= 0 && cardView(game.trick[at].card, { 'aria-label': played(game.trick[at]) },
        `${fresh} ${game.trick[at].card.suit === game.trump_card.suit ? 'trumps' : ''}`));
  }));
}

function resultTitle() {
  if (state.game.phase !== 'game_over') return t.roundOver;
  const best = Math.max(...state.seats.map((seat) => seat.score));
  const winners = [0, 1, 2, 3].filter((seat) => state.seats[seat].score === best);
  if (winners.length > 1) return t.wonMany(winners.map(nameOf).join(' & '));
  return winners[0] === resultSeat() ? t.youWon : t.won(nameOf(winners[0]));
}

/** Whose result this is: a newcomer in a free seat did not play the finished match. */
const resultSeat = () => (finalNames ? finalYou : state.you);

/** What a screen reader says: the card just played and whose turn it is, or the result. */
function spoken(message) {
  const { game } = state;
  const you = resultSeat();
  if (message) return [game.trick.length > 0 && played(game.trick.at(-1)), message].filter(Boolean).join('. ');
  if (you == null) return resultTitle();
  const change = points(game.history.at(-1).seats[you].points);
  return `${resultTitle().replace(/!?$/, '.')} ${t.roundHead}: ${change}, ${t.total}: ${points(state.seats[you].score)}`;
}

function resultView() {
  const { game } = state;
  const over = game.phase === 'game_over';
  const round = game.history.at(-1);
  const order = [0, 1, 2, 3].map((offset) => ((state.you ?? 0) + offset) % 4);
  if (over) order.sort((a, b) => state.seats[b].score - state.seats[a].score);
  const waiting = state.seats.filter((seat) => !seat.bot && !seat.away && !seat.ready).map((seat) => seat.name);
  const ready = state.you != null && state.seats[state.you].ready;
  return [
    h('h2', null, resultTitle()),
    h('table', { class: 'results' },
      h('tr', null, h('td', null), [t.tricksHead, t.roundHead, t.total].map((head) => h('th', null, head))),
      order.map((seat) => {
        const { bid, won, points: change } = round.seats[seat];
        return h('tr', { class: seat === resultSeat() ? 'own' : '' }, h('td', null, nameOf(seat)),
          h('td', null, t.tricks(won, bid)),
          h('td', { class: change > 0 ? 'good' : 'bad' }, signed(change)),
          h('td', null, String(state.seats[seat].score).replace('-', '−')));
      })),
    state.you != null && (over
      ? h('button', { class: 'main', 'data-key': 'next', onclick: () => { leftResult = true; render(); } }, t.again)
      : ready ? waiting.length > 0 && h('p', { class: 'soft' }, t.waiting(waiting.join(', ')))
        : h('button', { class: 'main', 'data-key': 'next', onclick: () => send({ type: 'ready' }) }, t.next)),
  ];
}

function prompt() {
  const { game, you } = state;
  const mine = game.turn === you;
  if (game.phase === 'bidding') return mine ? [t.yourBid, true] : [t.bidding(nameOf(game.turn)), false];
  if (game.phase === 'trick_end') {
    return [game.trick_winner === you ? t.youTake : t.takes(nameOf(game.trick_winner)), false];
  }
  if (game.phase !== 'playing') return ['', false];
  if (!mine) return [t.playing(nameOf(game.turn)), false];
  return [game.legal[0]?.suit === game.trump_card.suit ? t.mustTrump : t.anyCard, true];
}

function boardView() {
  const { game, you } = state;
  const base = you ?? 0;
  const [message, mine] = prompt();
  const announced = state.seats.reduce((sum, seat) => sum + (seat.bid ?? 0), 0);
  const ended = game.phase === 'round_end' || game.phase === 'game_over';
  const choosing = game.phase === 'bidding' && game.turn === you;
  const hand = game.hand || [];
  // The winner of the last trick leads this one.
  const lastWinner = game.trick[0]?.seat ?? game.turn;
  return h('section', { class: 'board' },
    h('div', { class: 'trump' }, cardView(game.trump_card, {}, 'small'),
      h('div', null, h('p', null, h('small', { class: 'soft' }, t.trump), ' ', h('b', null, t.suits[game.trump_card.suit])),
        suitOrder(game.trump_card.suit))),
    [1, 2, 3].map((position) => seatView((base + position) % 4, position)),
    h('div', { class: 'last' }, game.phase === 'bidding'
      ? h('small', { class: 'soft low' }, t.sum(announced, game.cards)) : game.last_trick.length > 0 && [
      h('small', { class: 'soft' }, `${t.last}: `, h('b', null, nameOf(lastWinner))),
      h('div', null, game.last_trick.map((one) => cardView(one.card,
        { 'aria-label': played(one) }, `small ${one.seat === lastWinner ? 'won' : ''}`)))]),
    h('div', { class: 'center' },
      ended ? resultView() : choosing ? bidView() : game.phase !== 'bidding' && trickView(base),
      !ended && h('p', { class: 'soft sum' }, t.sum(announced, game.cards))),
    h('div', { class: 'me' }, seatView(base, 0),
      !choosing && message && h('p', { class: `prompt ${mine ? 'now' : ''}` }, message),
      you == null && (state.can_sit ? askName() : h('p', { class: 'soft' }, t.watch))),
    h('div', { class: 'hand' }, h('div', { style: `--n:${hand.length}` }, hand.map((card, index) => {
      const trump = card.suit === game.trump_card.suit;
      const legal = game.legal.some((other) => same(card, other));
      const dim = game.phase === 'playing' && game.turn === you && !legal;
      return cardView(card, {
        disabled: !legal, 'data-key': `card-${index}`, onclick: () => send({ type: 'play', card }),
        'aria-label': cardName(card) + (trump ? `, ${t.trump}` : ''),
      }, `${dim ? 'dim' : ''} ${trump ? 'trumps' : ''}`);
    }))));
}

function scoreView() {
  const { game, seats } = state;
  const base = state.you ?? 0;
  const order = [0, 1, 2, 3].map((offset) => (base + offset) % 4);
  return [
    h('h2', null, t.sheet), h('p', { class: 'soft' }, h('small', null, t.sheetHint)),
    h('table', null,
      h('tr', null, h('th', { title: t.cards, 'aria-label': t.cards }, '#'), order.map((seat) => h('th', { title: nameOf(seat) }, nameOf(seat)))),
      h('tr', { class: 'total' }, h('td', null), order.map((seat) => h('td', null, String(seats[seat].score).replace('-', '−')))),
      state.rounds.map((cards, index) => h('tr', { class: index === game.round ? 'current' : '' },
        h('td', { title: t.cards }, String(cards)),
        order.map((seat) => {
          const result = game.history[index]?.seats[seat];
          return h('td', null, result && h('span', { class: result.points > 0 ? 'good' : 'bad' }, signed(result.points)),
            result && h('small', null, `${result.won}/${result.bid}`));
        })))),
  ];
}

function showShaft(cards, rising) {
  const shaft = $('shaft');
  if (!shaft.firstChild) {
    for (let floor = 12; floor >= 3; floor--) {
      shaft.append(h('div', { class: 'floor', style: `top:${(12 - floor) * 10}%` }, String(floor)));
    }
    shaft.append(h('div', { class: 'car' }));
  }
  const car = shaft.lastChild;
  car.style.top = `${(12 - cards) * 10}%`;
  car.replaceChildren(h('small', null, rising ? '▲' : '▼'), String(cards));
}

/** Opens or closes the score sheet that covers the table on small screens. */
function toggleSheet(open) {
  $('layout').classList.toggle('show-scores', open);
  const button = document.querySelector('.sheet');
  button?.setAttribute('aria-expanded', open);
  if (button) button.textContent = open ? t.close : t.sheet;
  toggleMenu(false);
  blockTable();
}

function toggleMenu(open) {
  $('menu').classList.toggle('open', open);
  document.querySelector('.menu')?.setAttribute('aria-expanded', open);
}

/** The table takes no input while it is covered or cannot reach the server. */
function blockTable() {
  $('main').inert = !connected || $('layout').classList.contains('show-scores');
}

function menuView(game, seated) {
  const over = state.game?.phase === 'game_over';
  const open = $('layout').classList.contains('show-scores');
  return [
    game && h('button', {
      class: 'sheet', 'data-key': 'sheet', 'aria-expanded': String(open),
      onclick: () => toggleSheet(!$('layout').classList.contains('show-scores')),
    }, open ? t.close : t.sheet),
    h('button', {
      class: 'menu', 'data-key': 'menu', 'aria-expanded': String($('menu').classList.contains('open')),
      onclick: () => toggleMenu(!$('menu').classList.contains('open')),
    }, t.menu),
    h('div', {
      class: 'more',
      onclick: () => {
        toggleMenu(false);
        if (!$('rules').open) document.querySelector('.menu').focus();
      },
    },
      h('button', { 'data-key': 'rules', onclick: showRules }, t.rules),
      h('button', {
        'data-key': 'lang', lang: lang === 'de' ? 'en' : 'de',
        onclick: () => { lang = lang === 'de' ? 'en' : 'de'; t = TEXT[lang]; store.set('aufzug-lang', lang); render(); },
      }, t.other),
      seated && !(SOLO && game) && h('button', {
        'data-key': 'leave', onclick: () => (!state.game || over || confirm(t.leaveSure)) && send({ type: 'leave' }),
      }, t.leave),
      seated && game && !over && h('button', {
        'data-key': 'stop', onclick: () => confirm(SOLO ? t.stopSolo : t.stopSure) && send({ type: 'stop' }),
      }, t.stop)),
  ].filter(Boolean);
}

/** Puts the focus back after a redraw. After a move it goes to the next thing to do, never onto a bid by itself. */
function restoreFocus() {
  if (!focusKey || document.activeElement !== document.body) return;
  const kept = document.querySelector(`[data-key="${focusKey}"]:not(:disabled)`);
  const next = MOVE.test(focusKey) && document.querySelector('.hand button:not(:disabled), .bids, .center .main');
  (kept || next || null)?.focus({ preventScroll: true });
}

function render() {
  if (!state) return;
  // Replacing a button between press and release would swallow the click.
  if (pressed) { renderLater = true; return; }
  document.documentElement.lang = lang;
  if (state.game?.phase !== 'game_over') {
    leftResult = false;
    finalNames = null;
  } else if (!finalNames) {
    finalNames = state.seats.map((seat) => seat.name);
    finalYou = state.you;
  }
  const game = leftResult ? null : state.game;
  const seated = state.you != null;
  const field = $('name');
  const typed = field && [field.value, field.selectionStart, field.selectionEnd, field === document.activeElement];
  if (document.activeElement !== document.body) focusKey = document.activeElement.dataset.key ?? focusKey;
  else if (!MOVE.test(focusKey)) focusKey = null;
  const [message, mine] = game ? prompt() : ['', false];
  const myTurn = seated && mine;
  if ((!game || (myTurn && !wasMyTurn)) && $('layout').classList.contains('show-scores')) toggleSheet(false);
  wasMyTurn = myTurn;
  $('layout').classList.toggle('plain', !game);
  $('main').replaceChildren(game ? boardView() : lobbyView());
  if (typed && $('name')) {
    $('name').value = typed[0];
    if (typed[3]) $('name').setSelectionRange(typed[1], typed[2]);
  }
  shownTrick = game ? game.trick.length : 0;
  if (game) {
    const rising = game.round < 9;
    showShaft(game.cards, rising);
    $('scores').replaceChildren(...scoreView());
    setText('display', `${rising ? '▲' : '▼'} ${t.round(game.round + 1, game.cards)}`);
  } else {
    setText('display', '');
  }
  $('menu').replaceChildren(...menuView(game, seated));
  setText('live', game ? spoken(message) : '');
  document.title = myTurn ? `● ${t.yourTurn}` : 'Aufzug';
  restoreFocus();
}

function showRules() {
  $('rules').replaceChildren(h('h2', null, t.rules), h('ul', null, t.ruleList.map((rule) => h('li', null, rule))),
    h('button', { class: 'main', onclick: () => $('rules').close() }, t.close));
  $('rules').showModal();
}

let noticeTimer = 0;
function notice(text, forMs) {
  clearTimeout(noticeTimer);
  $('notice').hidden = !text;
  $('notice').textContent = text;
  if (forMs) noticeTimer = setTimeout(notice, forMs, '');
}

function setConnected(now) {
  connected = now;
  blockTable();
}

function connect() {
  const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
  socket = SOLO ? SOLO() : new WebSocket(`${scheme}://${location.host}/ws`);
  socket.onopen = () => { notice(''); send({ token }); };
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (message.type === 'state') { state = message; setConnected(true); render(); }
    if (message.type === 'replaced') { replaced = true; notice(t.replaced); }
    if (message.type === 'error') notice(t.refused, 4000);
  };
  socket.onclose = () => {
    setConnected(false);
    if (replaced) return;
    notice(t.offline);
    setTimeout(connect, 1000);
  };
}

function release(delay) {
  clearTimeout(pressTimer);
  pressTimer = setTimeout(() => {
    pressed = false;
    if (renderLater) { renderLater = false; render(); }
  }, delay);
}
addEventListener('pointerdown', (event) => {
  // A tap beside the open menu only closes it. It must not play the card below.
  onlyCloses = $('menu').classList.contains('open') && !event.target.closest?.('#menu');
  if (onlyCloses) toggleMenu(false);
  if (!event.target.closest?.('[data-key]')) focusKey = null;
  if (event.button !== 0) return;
  clearTimeout(pressTimer);
  pressed = true;
}, true);
addEventListener('click', (event) => {
  // The keyboard clicks without a pointer: detail is 0.
  if (!onlyCloses || event.detail === 0) return;
  event.stopPropagation();
  event.preventDefault();
}, true);
// The click follows the release, so wait for it.
addEventListener('pointerup', () => release(60), true);
for (const end of ['pointercancel', 'contextmenu', 'blur']) addEventListener(end, () => release(0));
addEventListener('keydown', (event) => {
  if (event.key !== 'Escape' || $('rules').open) return;
  if (document.activeElement.closest('.more')) document.querySelector('.menu').focus();
  toggleSheet(false);
});
$('rules').addEventListener('close', () => {
  const button = document.querySelector('[data-key="rules"]');
  (button.offsetParent ? button : document.querySelector('.menu')).focus();
});
small.addEventListener('change', () => toggleSheet(false));
connect();
