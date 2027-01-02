// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

.pragma library

const paths = {
  search:'<circle cx="7.75" cy="7.75" r="4.75"/><path d="m11.2 11.2 4.3 4.3"/>',
  plus:'<path d="M9 3v12M3 9h12"/>',
  minus:'<path d="M3 9h12"/>',
  side:'<path d="M2.75 3.75h12.5v10.5H2.75zM7 3.75v10.5"/><path class="d" d="M2.75 3.75H7v10.5H2.75z"/>',
  right:'<path d="M2.75 3.75h12.5v10.5H2.75zM11 3.75v10.5"/><path class="d" d="M11 3.75h4.25v10.5H11z"/>',
  back:'<path d="M15 9H4M8.5 4.25 3.75 9l4.75 4.75"/>',
  fwd:'<path d="M3 9h11M9.5 4.25 14.25 9 9.5 13.75"/>',
  up:'<path d="M9 15V4M4.25 8.5 9 3.75l4.75 4.75"/>', dn:'<path d="M9 3v11M4.25 9.5 9 14.25l4.75-4.75"/>',
  x:'<path d="m4.5 4.5 9 9M13.5 4.5l-9 9"/>',
  down:'<path d="M5 7.25 9 11.25l4-4"/>',
  chev:'<path d="M7 5l4 4-4 4"/>',
  cal:'<path d="M2.75 4.25h12.5v10.5H2.75zM2.75 7.75h12.5M6 2.25v3.5M12 2.25v3.5"/>',
  day:'<path d="M2.75 4.25h12.5v10.5H2.75zM2.75 7.75h12.5M6 2.25v3.5M12 2.25v3.5"/><path class="d" d="M9.5 9.5h3.75v3.25H9.5z"/>',
  task:'<path d="M2.75 2.75h12.5v12.5H2.75z"/><path d="m5.75 9.25 2.5 2.5 4.25-5"/>',
  mem:'<path class="d" d="M2 3.5h7.5L7 8.25H2zM16 14.5H8.5L11 9.75h5z"/><path d="M9.5 3.5 13 9.75M5 8.25l3.5 6.25"/>',
  map:'<path d="M2.75 2.75h4.5v6h-4.5zM10.75 9.25h4.5v6h-4.5z"/><path d="M7.25 5.75h2l0 0 0 6.5h1.5"/>',
  folder:'<path d="M2.75 14.25V3.75h4.5l1.75 2h6.25v8.5z"/>',
  note:'<path d="M4.25 2.75h6.5l3.5 3.5v9H4.25zM10.5 2.75V6.5h3.75"/>',
  lock:'<path d="M3.75 8h10.5v7.25H3.75zM6 8V5.5a3 3 0 0 1 6 0V8"/>',
  tmpl:'<path d="M2.75 2.75h12.5v12.5H2.75zM2.75 7h12.5M8 7v8.25"/>',
  gear:'<path d="M2 5.25h5M12 5.25h4M2 12.75h4M11 12.75h5"/><path d="M7.25 3h4.5v4.5h-4.5zM6.25 10.5h4.5V15h-4.5z"/>',
  sync:'<path d="M14.75 8A6 6 0 0 0 4 5.5M3.25 10A6 6 0 0 0 14 12.5"/><path d="M3.75 2.5V6h3.5M14.25 15.5V12h-3.5"/>',
  sun:'<circle cx="9" cy="9" r="3.1"/><path d="M9 1.75v2M9 14.25v2M1.75 9h2M14.25 9h2M3.9 3.9l1.4 1.4M12.7 12.7l1.4 1.4M3.9 14.1l1.4-1.4M12.7 5.3l1.4-1.4"/>',
  moon:'<path d="M14.9 10.7A6.4 6.4 0 1 1 7.3 3.1a5.2 5.2 0 0 0 7.6 7.6z"/>',
  code:'<path d="M6 5 2 9l4 4M12 5l4 4-4 4"/>',
  link:'<path d="M7.5 10.5 10.5 7.5M8.25 5.25 10 3.5a3.2 3.2 0 0 1 4.5 4.5l-1.75 1.75M9.75 12.75 8 14.5A3.2 3.2 0 0 1 3.5 10l1.75-1.75"/>',
  into:'<path d="M10.25 2.75h5v12.5h-5M2.5 9h8M7.25 5.75 10.5 9l-3.25 3.25"/>',
  ul:'<path class="d" d="M2.5 3.75H5v2.5H2.5zM2.5 7.75H5v2.5H2.5zM2.5 11.75H5v2.5H2.5z"/><path d="M7.5 5h8M7.5 9h8M7.5 13h8"/>',
  quote:'<path class="d" d="M2.75 4h3v10h-3z"/><path d="M8.5 5.25h7M8.5 9h7M8.5 12.75H13"/>',
  table:'<path d="M2.75 3.75h12.5v10.5H2.75zM2.75 7.25h12.5M2.75 10.75h12.5M7.5 3.75v10.5"/>',
  img:'<path d="M2.75 3.25h12.5v11.5H2.75zM3 13l4-4.25 3 3 2-2 3 3"/><path class="d" d="M10.5 5.5h2.25v2.25H10.5z"/>',
  hist:'<path d="M3.5 6A6.25 6.25 0 1 1 2.75 9M3.25 2.5V6h3.5M9 5.25V9l2.75 1.75"/>',
  split:'<path d="M2.75 3.25h5v11.5h-5zM10.25 3.25h5v11.5h-5z"/>',
  dots:'<path class="d" d="M2.75 7.75h2.5v2.5h-2.5zM7.75 7.75h2.5v2.5h-2.5zM12.75 7.75h2.5v2.5h-2.5z"/>',
  grip:'<path class="d" d="M6 3.5h2v2H6zM10 3.5h2v2h-2zM6 8h2v2H6zM10 8h2v2h-2zM6 12.5h2v2H6zM10 12.5h2v2h-2z"/>',
  undo:'<path d="M4 6.75h6.5a4 4 0 0 1 0 8H6.5M7 3.25 3.5 6.75 7 10.25"/>',
  check:'<path d="m3.5 9.25 3.75 3.75L14.5 5"/>',
  copy:'<path d="M6.25 6.25h9v9h-9zM11.75 6.25v-3.5h-9v9h3.5"/>',
  trash:'<path d="M2.75 5h12.5M6.75 5V2.75h4.5V5M4.25 5l.75 10.25h8L13.75 5M7.5 7.75v4.75M10.5 7.75v4.75"/>',
  pin:'<path d="M6.25 2.75h5.5l-.75 5 2.5 3H4.5l2.5-3zM9 10.75v5"/>',
  tag:'<path d="M2.75 2.75h6l6.5 6.5-6 6-6.5-6.5z"/><path class="d" d="M5 5h2v2H5z"/>',
  phone:'<path d="M5 2.25h8v13.5H5zM8 13.25h2"/>',
  desk:'<path d="M2.75 3.25h12.5v8.5H2.75zM5.5 15.25h7M9 11.75v3.5"/>',
  hatch:'<path stroke-width="3.2" d="M1 8 8 1M1 17 17 1M10 17l7-7"/>',
  agent:'<path d="M2.75 3.25h12.5v11.5H2.75zM5.5 6.5 8 9l-2.5 2.5M9.5 11.75h3"/>',
  grow:'<path d="M10.5 3h4.5v4.5M7.5 15H3v-4.5M14.75 3.25l-5 5M3.25 14.75l5-5"/>',
  sort:'<path d="M5.5 3v12M2.75 12.25 5.5 15l2.75-2.75M12.5 15V3M9.75 5.75 12.5 3l2.75 2.75"/>',
  mark:'<path d="m6.25 9.25 5.5-5.5 2.75 2.75-5.5 5.5-3.5.75zM2.5 15.5h13"/>',
  eye:'<path d="M1.75 9 5 5.5 9 4.25l4 1.25L16.25 9 13 12.5 9 13.75 5 12.5z"/><circle cx="9" cy="9" r="2"/>',
  hide:'<path d="M1.75 9 5 5.5 9 4.25l4 1.25L16.25 9 13 12.5 9 13.75 5 12.5zM3 15 15 3"/>',
  keys:'<path d="M2 4.75h14v8.5H2zM5.5 10.75h7"/><path class="d" d="M4.25 6.75h1.5v1.5h-1.5zM7 6.75h1.5v1.5H7zM9.75 6.75h1.5v1.5h-1.5zM12.5 6.75H14v1.5h-1.5z"/>',
  control:'<path d="M3.5 11 9 5.5l5.5 5.5"/>',
  option:'<path d="M2 4.5h4.25l5.5 9H16M11 4.5h5"/>',
  command:'<path d="M6.75 6.75h4.5v4.5h-4.5zM6.75 6.75V4.5A2.25 2.25 0 1 0 4.5 6.75zM11.25 6.75V4.5a2.25 2.25 0 1 1 2.25 2.25zM6.75 11.25v2.25a2.25 2.25 0 1 1-2.25-2.25zM11.25 11.25v2.25a2.25 2.25 0 1 0 2.25-2.25z"/>',
  swap:'<path d="M2.75 6h11.5M11 2.75 14.25 6 11 9.25M15.25 12H3.75M7 8.75 3.75 12 7 15.25"/>',
  md:'<path d="M2 4h14v10H2zM4.75 11.25v-4.5L6.75 9l2-2.25v4.5M12.25 6.5v4.25M10.5 9.25l1.75 1.75L14 9.25"/>',
  type:'<path d="M3.5 5.5V3.75h11V5.5M9 3.75v10.5M6.75 14.25h4.5"/>',
  h:'<path d="M4.25 3v12M13.75 3v12M4.25 9h9.5"/>',
  filter:'<path d="M2.75 4.75h12.5M5.25 9h7.5M7.5 13.25h3"/>',
  open:'<path d="M10 3h5v5M14.75 3.25 8 10M12.5 10.5v4.25H3.25V5.5H7.5"/>',
  bars:'<path d="M3 15.25V9.5M7 15.25v-5M11 15.25V6.5M15 15.25V2.75"/>',
  gift:'<path d="M2.75 6h12.5v3.25H2.75zM4 9.25h10v6H4zM9 6v9.25M9 6 5.75 2.75M9 6l3.25-3.25"/>',
  clip:'<path d="m13.75 8.5-5.25 5.25a3 3 0 0 1-4.25-4.25L10 3.75a2 2 0 0 1 2.9 2.9L7.5 12a1 1 0 0 1-1.5-1.5l4.75-4.75"/>',
  info:'<path d="M2.75 2.75h12.5v12.5H2.75zM9 8.25v4.25"/><path class="d" d="M8.1 5.2h1.8V7H8.1z"/>',
  shield:'<path d="M9 2.25 15 4.5v4.75L9 15.75 3 9.25V4.5z"/>',
  key:'<circle cx="5.75" cy="12.25" r="3"/><path d="m8 10 7-7M12 6l2.25 2.25"/>',
  box:'<path d="M2.75 3.25h12.5v3.5H2.75zM4 6.75h10v8H4zM7 9.5h4"/>',
  save:'<path d="M9 2.75v8.5M5.25 7.5 9 11.25l3.75-3.75M2.75 11v4.25h12.5V11"/>',
  bell:'<path d="M4.75 12.25V7.5a4.25 4.25 0 0 1 8.5 0v4.75M2.75 12.25h12.5M7.5 15h3"/>',
  spark:'<path d="M9 2.5 11 7l4.5 2L11 11 9 15.5 7 11 2.5 9 7 7z"/>',
  wmin:'<path d="M4 9.5h10"/>', wmax:'<path d="M4.5 4.5h9v9h-9z"/>', wrestore:'<path d="M4.5 6.5h7v7h-7z"/><path d="M6.5 6.5v-2h7v7h-2"/>', wx:'<path d="m4.25 4.25 9.5 9.5M13.75 4.25l-9.5 9.5"/>',
  pen:'<path d="m3 15 .75-3.5L12 3.25 14.75 6 6.5 14.25zM10.25 5 13 7.75"/>',
  zol:'<path d="M2 3.75h6.5l4 9.25H16M2 7.5h3.5"/>',
};

function source(name, color, accent) {
    const logo = name === "logo"
    const size = logo ? 28 : 18
    const body = logo ? `<path fill="${color}" d="M1.5 4.5H14.5L7 12.5H1.5zM26.5 23.5H13.5L21 15.5H26.5z"/><path fill="${accent}" d="M14.5 4.5 21 15.5 13.5 23.5 7 12.5z"/>`
                      : (paths[name] || "").replace(/class="d"/g, `fill="${color}" stroke="none"`)
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}"
                     fill="none" stroke="${logo ? 'none' : color}" stroke-width="1.5"
                     stroke-linecap="butt" stroke-linejoin="miter">${body}</svg>`
    return "data:image/svg+xml," + encodeURIComponent(svg)
}
