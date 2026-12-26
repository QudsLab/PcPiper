# Design

- **Panels with space between them.** 14 px between panels and to the edges of the window. No panel touches another.
- **The thinnest line the screen can draw** (`--thin`), one colour for borders and one for lines inside.
- **Pictures big, numbers small.** Graphs, maps, rings and dots get the room. Numbers are 12 to 15 px.
- **No gradients** and no glow, in backgrounds or in areas. Fills are one flat, light tint. The one exception is the line of a graph, when the person chooses one of the chrome sets; it has no area under it.
- **No page titles.** The bar already says where you are. The title is only there for screen readers.
- **Two typefaces:** Space Grotesk for words, JetBrains Mono for numbers, times and addresses.
- **Colour means something:** the first colour is received, read and anything with a single value; the second is sent and written; amber is new, red is blocked or nearly full. Received is always above the line, sent below.
- **The person chooses the colours.** Twelve themes, seven pairs and eight chrome sets, a fixed set, in `crates/ui/src/look.rs`. Dark is neutral ash grey, never navy. Never write a colour into a page; use the variables.
- **Small charts are bars** (or dots or lines, if chosen), never thin spikes.
- **The top of a chart is 5 to 25% above its largest value** (`top()` in `kit.js`), counted from what is really drawn.
- **Nothing is written as 0**, never as a hyphen. What is not known says so in words.
- **The live graph runs 1.9 seconds behind** the clock, so its right end is finished before it is shown. It is drawn as often as the screen can show when it moves.
- **A tree before a map.** The map of a drive has few levels, clear names and gaps. What is too small to draw is in the tree, down to the last file.
- **Say what it is.** A large file with a cryptic name gets a plain description and the logo of its program.
- **Nothing but the window's own buttons in the title bar,** and the red button while all traffic is stopped.
- **Glass for everything that floats,** every popup too. A click outside closes it.
- **Simple first.** A page shows what everybody needs; what few need sits behind one settings button, never as more rows.
- **Plain words.** No captions that explain a picture.

The pairs are checked for contrast and colour blindness on dark and on light. If you add one, check it too.
- **The bar never covers anything.** It stands on one side and the page shrinks there (`--pt --pr --pb --pl`).
- **Apps are tiles that fill the row,** never one app in a line of its own with nothing beside it.
- **No holes in a wide window.** Look at every page at 1280 and at 1920. Rows of cards stretch to the full width.
- **Real pictures** for files, flags and VPN kinds, never letters. Only what is large gets a logo in a strip; the rest is listed below it.
- **Scrollbars fade** a second after the last use.
- **Do not name a method or field on an element `part`.** The browser already has one, and it silently wins.
