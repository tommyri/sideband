/**
 * Build apps for Sideband. A proof of concept: names will change.
 *
 * You describe data and return a picture of it. Sideband keeps the data, decides
 * who may see it, and draws the picture. Your code runs alone on each member's
 * computer: no network, files, timers or DOM.
 */

// ───────────── Kinds of value: what can be kept, sent and asked for in a form
export interface Value<T> { readonly type: T }
export type Shape = Record<string, Value<any>>
type Optional<S extends Shape> = { [K in keyof S]: undefined extends S[K]['type'] ? K : never }[keyof S]
export type Of<S extends Shape> = { [K in Exclude<keyof S, Optional<S>>]: S[K]['type'] } & { [K in Optional<S>]?: S[K]['type'] }

export function text(o?: { max?: number }): Value<string>
export function number(o?: { min?: number; max?: number }): Value<number>
export function yesNo(): Value<boolean>
/** Milliseconds, as from Date.now(). Show it with new Date(value). */
export function moment(): Value<number>
export function choice<const C extends string>(...options: C[]): Value<C>
/** Someone on the server, or nobody. */
export function member(): Value<Member | null>
export function members(): Value<Member[]>
/** Points someone drew. */
export function ink(): Value<Point[]>
export function optional<T>(v: Value<T>): Value<T | undefined>
/** Rows, such as seven answers with points. */
export function many<S extends Shape>(shape: S, o?: { max?: number }): Value<Of<S>[]>

// ───────────── Data that Sideband keeps, and its rules
/**
 * `{ only: 'turn' }` is the member kept in the value `turn`, or anyone while it is empty.
 * `manager` is someone with the Manage server right.
 */
export type Who = 'anyone' | 'owner' | 'manager' | 'nobody' | { only: string }
export interface When { readonly when: string }
export interface Rules {
  /** Lists: 'anyone' unless you say otherwise. */
  add?: Who
  /** Lists: 'owner'. Values: 'anyone'. */
  change?: Who
  /** Lists: 'owner'. */
  remove?: Who
  /**
   * Who can see it. Everyone, unless you say otherwise. The server enforces this:
   * what a member may not see is never sent to them, whoever they are.
   * - `'owner'`: only whoever it belongs to, such as cards in a hand
   * - `{ owner: true, everyone: submitted('answers') }`: sealed until then
   * - `{ listed: 'to' }`: the owner, and the member(s) named in that field
   */
  see?: 'everyone' | 'owner' | 'nobody' | { owner: true; everyone: When } | { listed: string }
  /** What others learn about things they can't see: how many, or whose. Nothing, unless you ask. */
  shows?: 'count' | 'who'
  /** Things only arrive by being moved from this list, so nobody can invent one. */
  from?: string
  /** No more changes after this. */
  closes?: When
  limit?: number
  perMember?: number
  /** One per member for each value of this field. */
  once?: string
  /** With a `round`, data starts empty each round unless it lasts forever. */
  lasts?: 'round' | 'forever'
}
interface Kept<Look, Input> { readonly look: Look; readonly input: Input }
type Data = Record<string, Kept<any, any>>
export type Thing<T> = T & { id: string; owner: Member | null; at: number }
export interface List<T> {
  /** What this member may see. */
  all: Thing<T>[]
  /** Those that belong to this member. */
  mine: Thing<T>[]
  count: number
  /** Members who have something here, in member order. */
  who: Member[]
  /** One for each thing this member can't see, if the list `shows: 'who'`. */
  hidden: { owner: Member | null }[]
}
/** Many things, each belonging to a member. */
export function list<S extends Shape>(shape: S, rules?: Rules & { starts?: Of<S>[] }): Kept<List<Of<S>>, Of<S>>
/** One thing for the whole group. */
export function value<T>(kind: Value<T>, rules: Rules & { starts: T | null }): Kept<T | null, T | null>
/** Only on this member's own computer. */
export function personal<T>(kind: Value<T>, o: { starts: T }): Kept<T, T>

// ───────────── Times and conditions
/** This member has added to the list. */
export function submitted(list: string): When
/** Every member has. */
export function allSubmitted(list: string): When
export function roundEnds(): When
/** The time kept in a `moment()` value. */
export function at(value: string): When
/** Every day at this time, such as '20:00'. For `on`. */
export function every(time: string): When
export function any(...w: When[]): When

// ───────────── Changes. Everything in one press is saved together, or not at all.
export interface Keep<D extends Data> {
  add<K extends keyof D & string>(key: K, item: D[K]['input'], o?: { unowned?: boolean }): void
  edit<K extends keyof D & string>(key: K, id: string, item: Partial<D[K]['input']>): void
  remove(key: keyof D & string, id: string): void
  give(key: keyof D & string, id: string, to: Member | null): void
  /** The server moves the thing itself, so it can't be faked. */
  move(from: keyof D & string, to: keyof D & string, id: string): void
  set<K extends keyof D & string>(key: K, to: D[K]['input']): void
  /** Adds to a number, so two people at once both count. */
  more(key: keyof D & string, by: number): void
  /** `again` takes everything back first. */
  shuffle(key: keyof D & string, o?: { again?: boolean }): void
  /** Gives each member some of what nobody owns, unseen. */
  deal(key: keyof D & string, to: Member[], each: number): void
  /** For `round: { every: 'manual' }`. */
  newRound(): void
}
/** A number from 1 that the server draws. Nobody can predict it. Use it in a change or a post. */
export function roll(sides: number): number
/** Writes in the channel as the app. Give parts to include a roll: post(['Rolled ', roll(20)]). Needs `posts: true`. */
export function post(words: string | (string | number)[]): void
/** Puts the app's `card` in the channel. */
export function postCard(words?: string): void

// ───────────── What an app can draw
declare const drawn: unique symbol
export interface Drawn { readonly [drawn]: true }
export type Node = Drawn | string | number | boolean | undefined | null | Node[]
export interface Member { id: string; name: string }
export type Point = readonly [x: number, y: number]
/** '#ff766d', or one of Sideband's own that follow light and dark. */
export type Color = `#${string}` | 'text' | 'secondary' | 'muted' | 'coral' | 'mint' | 'amber' | 'panel' | 'raised' | 'border'
type Act = () => void

/** Controls. Sideband decides how they look. */
export function Column(p: { children?: Node }): Drawn
export function Row(p: { children?: Node }): Drawn
export function Text(p: { as?: 'title' | 'strong' | 'body' | 'note' | 'big'; color?: Color; children?: Node }): Drawn
export function Button(p: { main?: boolean; off?: boolean; does?: Act; link?: `https://${string}`; children?: Node }): Drawn
/** Faces in a row. */
export function Members(p: { of: Member[] }): Drawn
/** Views to switch between. `end` is a place for a button. */
export function Tabs(p: { end?: Node; children: Record<string, Node> }): Drawn
export function Table(p: { heads: Node[]; rows: (Node[] | { title: string; cells: Node[] })[]; mine?: number }): Drawn
/** A table cell that can stand out or be pressed. */
export function Cell(p: { marked?: boolean; says?: string; does?: Act; children?: Node }): Drawn
/** A window on top of the app. */
export function Sheet(p: { title: string; says?: string; close: Act; children?: Node }): Drawn
/** One control that takes effect at once. */
export function Field<T>(p: { label: string; for: Value<T>; value?: T | null; does: (value: T) => void }): Drawn
/** Asks for a shape. The app gets the values when they are sent. */
export function Form<S extends Shape>(p: {
  ask: S
  send: string
  starts?: Partial<Of<S>>
  /** Nicer names for the fields. */
  labels?: Partial<Record<keyof S, string>>
  says?: string
  /** Turns the words in pasted pictures into values. The app never gets the pictures. */
  read?: { says: string; does: (pictures: Line[][]) => Partial<Of<S>> }
  check?: (now: Of<S>) => { ok: boolean; says: string }
  does: (values: Of<S>) => void
}): Drawn
export interface Line { text: string; x: number; y: number }

/** A scene. You decide everything about how it looks. */
interface Place {
  x?: number; y?: number
  turn?: number
  /** 1 is normal. */
  scale?: number
  fade?: number
  /** 'travel' glides to a new place, 'enter' appears. People who ask for less movement get none. */
  moves?: 'travel' | 'enter'
  takes?: number
  after?: number
}
interface Touch {
  /** Names it for screen readers and shows on hover. Needed if it can be pressed. */
  says?: string
  does?: Act
  /** Lets members drag it. `on` is the `id` of what it was dropped on. */
  drops?: (x: number, y: number, on?: string) => void
  id?: string
}
export function Scene(p: {
  title: string
  /** What the picture shows, in a sentence, for people who can't see it. */
  says: string
  /** Your own measurements, scaled to fit. Without them, one unit is one pixel. */
  w?: number; h?: number
  color?: Color
  press?: (x: number, y: number) => void
  /** Called when someone finishes a stroke. */
  draws?: (points: Point[]) => void
  ink?: Color
  keys?: (key: string, down: boolean) => void
  children?: Node
}): Drawn
export function Group(p: Place & Touch & { children?: Node }): Drawn
export function Box(p: Place & Touch & { w: number; h: number; round?: number; fill?: Color; line?: Color; thick?: number }): Drawn
export function Circle(p: Place & Touch & { r: number; fill?: Color; line?: Color; thick?: number }): Drawn
export function Path(p: Place & Touch & { d: string | readonly Point[]; fill?: Color; line?: Color; thick?: number }): Drawn
export function Label(p: Place & { align?: 'left' | 'center' | 'right'; size?: number; bold?: boolean; color?: Color; children?: Node }): Drawn
/** Sideband draws the person. The first note stands out. */
export function Person(p: Place & Touch & { member: Member; size?: number; notes?: string[]; faded?: boolean }): Drawn
/** Puts controls inside a scene. */
export function Float(p: { x: number; y: number; children?: Node }): Drawn

// ───────────── Life inside a view
/** Kept while the view is open, and only for this member. */
export function useState<T>(starts: T | (() => T)): [T, (next: T | ((old: T) => T)) => void]
/** Runs before each picture while `running`. For movement and games. */
export function useFrame(step: (seconds: number) => void, running?: boolean): void
/** The time, and draws again every second or minute. */
export function useNow(every: 'second' | 'minute'): Date

// ───────────── The app. Only the name is required.
export type Look<D extends Data> = { [K in keyof D]: D[K]['look'] } & {
  me: Member
  members: Member[]
  keep: Keep<D>
  round: { number: number; name: string; closed: boolean; today: number }
  /** The space this view has, in pixels. */
  size: { w: number; h: number }
}
export type View<D extends Data> = (look: Look<D>) => Node
export function app<D extends Data = {}>(o: {
  name: string
  about?: string
  /** One emoji. */
  icon?: string
  data?: D
  /** Starts over each day, or when the app says so. `{n}` in the name is the number. */
  round?: { every: 'day' | 'manual'; name?: string; number?: number; /** The day that had `number`, such as '2026-12-22'. */ on?: string }
  /** Under the app's name in the sidebar. Short. */
  line?: View<D>
  /** In a chat message. */
  card?: View<D>
  /** The whole middle of the window. */
  room?: View<D>
  /** Ask to write in a channel. Whoever installs the app chooses which. */
  posts?: boolean
  /** Typed in any message box, such as /roll 20. */
  commands?: Record<string, { about: string; takes?: string; does: (look: Look<D>, words: string) => void }>
  /** Happens on the server, also when everyone is offline. */
  on?: { when: When; post?: string | (string | number)[]; card?: boolean; set?: Partial<{ [K in keyof D]: D[K]['input'] }>; unlessEmpty?: keyof D & string; newRound?: boolean }[]
}): void
