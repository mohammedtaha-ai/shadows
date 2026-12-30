# Page marks: a card for the person, the exact place for the agent

Asked for by Mohammed on 2026-12-30, after comparing the browser pane's marks with Claude's own
element picker. Three tasks: N-26 (desktop, Rust and one script), F-215 and F-216 (web).

F-215 waits for nothing. F-216 needs N-26's field. The three may be built in the order
F-215, N-26, F-216, or N-26 beside F-215: they touch no file in common.

What does not change: the agent receives the same words and pictures as today, Core stores the
same message, and there is no migration, route or protocol change. Styles and HTML of the element
are not added: they cost tokens in every message.

## What was checked before writing this

On a real page (Vite 8, React 19, `http://localhost:5173/login`):

| Asked | React's frame in the served file | Through the file's inline source map |
|---|---|---|
| Where `<main>` is written | `/src/components/ui/page.tsx:5:25` | `page.tsx` 12:5 |
| Where its component is used | `/src/routes/SignIn.tsx:29:25` | `SignIn.tsx` 23:5 |

Both are what Claude's picker says for the same element. The crate `sourcemap` 9.3.2 gave the
same two answers. F-215's reader below ran against the real `describePages`, with two pages, a
drawing, a mark without a comment, and page words that hold ` · ` and quotes.

## N-26 · A mark names the source line, and where the component is used

**Today.** `component.js` climbs React's fibers. For React 19 it keeps only the file, because the
line in `_debugStack` is the served file's. It also stops at the first place it finds, so the
agent hears `src/components/ui/page.tsx` and not which screen used it.

**Files.** `apps/desktop/src-tauri/src/browser/component.js`, `marks.rs`, a new `source.rs`
(declared in `mod.rs`), `Cargo.toml` and `Cargo.lock` of the desktop, `web/src/desktop/browser.ts`
is F-216's, not yours.

**1. The script gives raw places; Rust decides.** `component.js` keeps `names` exactly as today
and returns `{ names, places }` in place of `{ names, source }`. `places` has at most 8 entries,
each `{ text }` or `{ stack }`:

- React: begin at the element's own fiber (the one found today, `at[key]`) and go up by
  `_debugOwner`, not by `return`. The first says where the element is written, the next where the
  component that wrote it is used. For each fiber: with `_debugSource`, push
  `{ text: "<fileName>:<lineNumber>" }`, and `:<columnNumber>` when there is one; otherwise, with
  `_debugStack?.stack`, push `{ stack: String(stack).slice(0, 4000) }`; otherwise nothing.
- Vue: one `{ text: __file }`, the first there is, as today.
- An owner that is not a fiber (a server component) has neither field and is passed over.
- The answer is `null` only when there is no name, as today. The filter and the regular expression
  on stack lines leave the script.

**2. `source.rs`, one job: from a place a page tells to the source's line.**

- `fn frame(stack: &str) -> Option<Frame>` with `Frame { url: Url, line: u32, column: u32 }`: the
  first line that holds `http://` or `https://` and none of `node_modules`, `/.vite/`,
  `jsx-runtime`, `jsx-dev-runtime`, `react-stack-top-frame`. Read from `http` to the end, drop a
  closing `)`, then take the last two `:`-separated numbers. Both forms must work:
  `    at Page (http://localhost:5173/src/a.tsx?t=17:5:25)` and WebKit's
  `Page@http://localhost:5173/src/a.tsx:5:25`. A line or column of 0 is no frame.
- `fn may_read(url: &Url, page: &Url, core: Option<&str>) -> bool`: the same origin as the page the
  tab shows, a host that is this machine (`localhost`, `*.localhost`, a loopback address), and
  `address::allowed(url, core)`. `address.rs` already decides "this machine" inside `allowed`: take
  that part out into a function both use. Do not write it twice.
- `async fn served(url: &Url) -> Option<String>`: a `reqwest` GET with `redirect(Policy::none())`,
  `no_proxy()`, a timeout of 1 second for the whole answer, status 200 only, and at most 4 MiB, read
  in chunks and given up past that. No cookie and no header of ours.
- `fn original(body: &str, url: &Url, line: u32, column: u32) -> Option<String>`: the text after
  the last `sourceMappingURL=` up to the end of its line; only a `data:` map
  (`sourcemap::decode_data_url`). `lookup_token(line - 1, column - 1)`, since the crate counts from
  0, and add 1 back to its line and column. The file is `url.join(token.get_source()?)` when that
  has the same origin, else `url`; in both cases its path without the first `/`. Answer
  `src/components/ui/page.tsx:12:5`.
- `async fn places(said: Vec<Place>, page: &Url, core: Option<&str>) -> (String, String)`: the
  source and the place of use. Take the first two different places: a `text`, or a `stack` that has
  a `frame`. Work both out at the same time (`futures_util::future::join`). A `text` is the answer
  itself. A frame is `original(served(url))` when `may_read`, and otherwise its path without the
  first `/` and without a line: what the agent hears today. The second is empty when it is the same
  as the first or there is none.

Nothing here may fail the mark: no map, a map that does not read, a slow or closed server, all end
in the file alone.

**3. `marks.rs`.** `Component` gains `#[serde(default)] used: String`. `name_components` reads the
script's answer into a private struct (`names`, `places`), bounds the names as today, asks
`source::places` with the tab's address (`self.named(tab).0`) and `self.core()`, and cuts `source`
and `used` to 200 characters each. The result is kept in `drawn.components` as today, so a mark is
worked out once.

**4. The dependency.** `sourcemap = "=9.3.2"` in the desktop's `Cargo.toml` (BSD-3-Clause; one
small library for a format we must not read by hand). Nothing in Core's workspace changes.

**Limits, on purpose.** Webpack's and Next's `webpack-internal:` frames, a map in a file of its own,
and a page not on this machine keep today's answer.

**Tests**, in `source.rs`:

- `frame`: the two forms above, a stack whose first lines are `node_modules` and `/.vite/`, and one
  with no address.
- `original`: a small body with an inline map made in the test (`sourcemap::SourceMapBuilder`),
  giving the source's line and column; a body without a map gives `None`.
- `may_read`: true for the tab's own origin on `localhost`; false for another port, for Core's own
  address, and for `https://example.com` even when the tab shows it.
- `places`, against a small `axum` server on a free port (`axum` is a dev-dependency already): two
  stacks give two lines; a server that answers 404 gives the two files without lines.

**Run**, from the root: `cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml browser::`,
then `cargo fmt` and `cargo clippy -- -D warnings` with the same manifest. After the new dependency
the first command runs once without `--locked`.

**Docs.** Row 15 of `docs/aylul/codebase/README.md` (`marks.js`, `marks.rs`) also names
`component.js` and `source.rs`.

**Done when** the tests pass, and in the desktop app a mark on a page of a Vite and React 19 project
sends the file with its line and column. The report says whether that look was done or is left.

## F-215 · A sent mark is a card, not a wall of text

**Today.** `describePages` writes the words the agent reads, `composer.tsx` puts them under the
person's own words, and `UserMessage` in `entry.tsx` shows all of it as text in the person's bubble:
selectors, pixels and all.

**The rule.** The message stays the text it is. The web reads its own format back when it draws the
message, as `quoteParts` does for quotes. So old messages get the card too, and a message that does
not read exactly is shown as text, as today.

**Files.** New in `web/src/app/page-marks/`: `read.ts`, `read.test.ts`, `marked-pages.tsx`,
`marked-pages.test.tsx`, `number.tsx`; `index.ts`, `mark-chips.tsx`, `describe.ts` there;
`web/src/app/conversation/entry.tsx`, `waiting-messages.tsx`; the `pageMarks` texts of
`web/src/locales/{ar,en,es}.json`.

**1. `read.ts`, one job: a sent message's marks, read back from its words.** Use this; it ran
against the real `describePages`:

```ts
const HEAD = /^I marked this page: (?:"([^"]*)", )?(\S+)\. The numbers are the ones drawn in (?:the picture|picture \d+); quoted words are the page's own\.$/
const NOTE = /^(\d+)\. (.*)$/
const FACTS = /^ {3}(a pencil drawing over |a rectangle over |words written on )?`([^`]*)`(?: · (?!component |named "|reads ")([^"·]+?))?(?: · named "([^"]*)")?(?: · reads "([^"]*)")?(?: · component (.+?))? · (?:no longer in the page|(?:\d+ × \d+ px )?at -?\d+, -?\d+)(?: · scrolled out of the picture)?$/

export interface SentMark {
  readonly id: number
  readonly kind: PageMark['kind']
  /** Empty when the person wrote none. */
  readonly comment: string
  readonly selector: string; readonly role: string; readonly name: string; readonly words: string
  /** `SendButton in Card (src/send.tsx:12:5)`, or empty. */
  readonly component: string
  /** The whole line the agent reads. */
  readonly facts: string
}
export interface SentPage { readonly url: string; readonly title: string; readonly marks: readonly SentMark[] }

/** The person's own words and the pages under them; null when the message has no marks. */
export function readMarked(text: string): { words: string; pages: readonly SentPage[] } | null
```

- Split the text at `\n`. Try each line that matches `HEAD` and is the first line or follows an
  empty one, from the top. It counts only when everything from it to the end of the message reads
  as pages: a head line, then one or more marks of two lines each (`NOTE`, then `FACTS`), with one
  empty line between pages. Otherwise try the next head. None left: `null`.
- `words` is what stands before it, without the empty line between them.
- `(no comment)` is an empty comment. The drawing words give `kind`: pencil, rectangle, text, and
  `element` without them. `facts` is the line without its three spaces.
- Beside `describe.ts`, say in one comment in each file that the two change together.

**2. The name of a mark.** `markName` in `describe.ts` takes a `PageMark`. Move its choice into one
function that both use: a drawing's word for the three drawn kinds; otherwise the name, the first 60
characters of the words, the component's first name (up to ` in ` or ` (`), the role, and last the
tag (a live mark) or the selector (a sent one).

**3. `number.tsx`.** The round numbered badge in `mark-chips.tsx` moves here as `MarkNumber`, and
both the chips and the card draw it. The chips look as they do now.

**4. `marked-pages.tsx`: `MarkedPages({ pages, pictures })`**, one card for each page, in the order
sent. `pictures` is one picture for each page or `null`.

```text
┌──────────────────────────────────────────────┐
│ [picture]  Sign in                  Details ⌄ │   title; the address under it, quiet
│            localhost:5173/login               │
│                                               │
│  ①  Make the button bigger                    │   the person's comment
│     Send money                                │   the element's name, quiet
│  ②  No comment                                │   quiet when there is none
│     Rectangle                                 │
└──────────────────────────────────────────────┘
```

- Card: `surface-panel rounded-2xl`, at most the width the bubble has, `text-start`. It is not the
  glowing bubble: that one is for the person's own words.
- Picture: `ImageZoom` with `size-14 rounded-lg object-cover object-top`, its `alt` the page's title
  or address. It opens the whole picture as today. Without a picture there is no empty box.
- Title: one line, cut, `dir="auto"`. A page without a title shows its address there, once. Address:
  one line, cut, `dir="ltr"`, without `http://` or `https://`, the whole of it in `title`. It is text,
  not a link.
- Marks: an `ol`, named by `pageMarks.marksOnThePage`. The comment wraps, `dir="auto"`; the name is
  one line, cut, in a `bdi`. The numbers are the message's own, not counted again.
- `Details`: a `Button` (`size="sm"`, `variant="ghost"`) with a chevron, `aria-expanded` and
  `aria-controls`. Closed at first. Open, each mark also shows its `facts` line: `dir="ltr"`,
  `font-mono text-xs`, wrapping anywhere, selectable. One button for the card, not one for a mark.
- All words from the page are text. Nothing is put in as HTML and no address is opened.

**5. `entry.tsx`, `UserMessage`.** With `const marked = readMarked(entry.body)`:

- `null`: exactly today's drawing.
- Otherwise, from top to bottom: the person's other pictures as today; the bubble with
  `QuotedText` of `marked.words`, only when it is not empty; then `MarkedPages`.
- Which pictures are the pages': `prepareMarks` adds them last, in the pages' order, named
  `page.png` or `page.jpg` (`picture.ts`). When the message has at least as many attachments as
  pages and the last ones, as many as the pages, all have one of these two names, they go into the
  cards and leave the row above. Otherwise (a picture that could not be taken) every picture stays in
  the row above and the cards have none: never guess which page a picture is of. Put this in one
  small function beside `readMarked`, with its test.
- `copyText` keeps copying the whole message, and quotes in `marked.words` are drawn as quotes.

**6. `waiting-messages.tsx`.** A waiting message gets the same card with `pictures={null}`, and its
pictures stay where they are: the queue gives ids without names.

**7. Texts.** `pageMarks.details`: "Details", "التفاصيل", "Detalles". The rest exist.

**Tests.** One behaviour each:

- `read.test.ts`: words, then two pages with a drawing, a mark without a comment, a role, and page
  words that hold ` · ` and quotes, all through the real `describePages` and back; a message of marks
  alone; the same message with one more line at the end is `null`; an ordinary message is `null`. The
  picture function: two pages with two pictures behind a photo of the person's; one picture missing.
- `marked-pages.test.tsx`, through the conversation as `composer-images.test.tsx` and
  `quote.test.tsx` do: a sent message shows the person's words and comments and not the selector;
  `Details` shows the selector; the page's picture is in the card and not twice.

**Run**, in `web/`: `npx vitest run src/app/page-marks src/app/conversation src/app/quote`,
`npm run typecheck`, `npm run lint`.

**Look at it** in a browser, in English and Arabic, dark and light, at the panel's narrow width and
wide: one mark; three marks with a long comment and a long address; two pages; no picture; marks
without words; a waiting message; an old plain message.

**Done when** the tests pass and a sent mark reads as the card in all of these.

**Left as it is, on purpose.** A conversation that begins with marks alone still takes its title
from the message's first line; `agent-board.tsx` still shows a prompt's plain words.

## F-216 · The agent hears the line and the place of use

- Needs N-26.
- `web/src/desktop/browser.ts`: `PageMark.component` gains `used: string`.
- `describe.ts`: the place in brackets becomes `(src/components/ui/page.tsx:12:5, used at
  src/routes/SignIn.tsx:23:5)`; without `used` it is as today, and without `source` there are no
  brackets. `used` goes through `plain` as `source` does.
- `read.ts` does not change: it takes everything after `component ` up to the size. The round trip in
  `read.test.ts` gets a mark with `used`.
- `describe.test.ts`: its first case gets a `used` place. Fixtures that build a `PageMark` get the
  new field.
- Run the commands of F-215.
- Done when, in the desktop app, a mark on a component used by a screen sends both places, and the
  card's Details shows them.
