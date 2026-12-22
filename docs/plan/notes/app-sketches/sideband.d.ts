// A design sketch of the general toolkit. Not an API promise.
declare module 'sideband' {
  // ---------- Values: what can be kept, sent and typed into a form
  interface Value<T> { readonly type: T }
  type Shape = Record<string, Value<any>>
  type Of<S extends Shape> = { [K in keyof S]: S[K]['type'] }
  function text(o?: { max?: number }): Value<string>
  function number(o?: { min?: number; max?: number }): Value<number>
  function yesNo(): Value<boolean>
  function moment(): Value<Date>
  function choice<const C extends string>(...options: readonly C[]): Value<C>
  function member(): Value<Member>
  function picture(): Value<Asset>
  function ink(): Value<Point[]>
  function members(): Value<Member[]>
  function wordsIn(): Value<Line[][]> // the text Sideband finds in pasted pictures, on the member's own device
  interface Line { text: string; x: number; y: number }
  function optional<T>(v: Value<T>): Value<T | undefined>
  function many<S extends Shape>(shape: S, o?: { max?: number }): Value<Of<S>[]>

  // ---------- Data the server keeps. One rule set for everything.
  type Who = 'anyone' | 'owner' | 'manager' | { only: string } // { only: 'turn' } means the member kept in 'turn', or anyone while it is empty
  interface When { readonly when: string }
  interface Rules {
    add?: Who; change?: Who; remove?: Who
    see?: 'everyone' | 'owner' | 'nobody' | { owner: true; everyone: When } | { listed: string } // sealed until, or only the members named in a field
    shows?: 'count' | 'who' // what others learn about things they can't see. Nothing, unless the author asks
    from?: string // things only arrive by being moved from this list, so nobody can invent one
    closes?: When // no more adding or changing after this
    pace?: string // how long a member waits between two, such as '5 minutes'
    limit?: number; perMember?: number; once?: string // one per member for each value of this field
    lasts?: 'forever' | 'round'
  }
  interface Kept<L, I> { readonly look: L; readonly input: I }
  type Data = Record<string, Kept<any, any>>
  type Thing<T> = T & { id: string; owner?: Member; at: Date }
  interface List<T> { all: Thing<T>[]; mine: Thing<T>[]; count: number; hidden: { id: string; owner?: Member }[] }
  function list<S extends Shape>(shape: S, rules?: Rules & { starts?: Of<S>[] }): Kept<List<Of<S>>, Of<S>>
  function value<T>(v: Value<T>, o: Rules & { starts: T }): Kept<T, T>
  // Quick, unsaved, many times a second: cursors, positions, who is typing
  function live<S extends Shape>(shape: S): Kept<{ others: (Of<S> & { member: Member })[] }, Of<S>>
  // Only on this member's own devices
  function personal<T>(v: Value<T>, o: { starts: T }): Kept<T, T>

  // ---------- The outside world, without a program to run
  function webhook<S extends Shape>(shape: S, o?: { limit?: number; once?: string; group?: string; quiet?: string }): Kept<List<Of<S>>, never>
  function web<T>(o: { address: string; every: string; key?: string }): Kept<{ data?: T; at?: Date; failed?: boolean }, never>
  // Things Sideband knows, each approved by whoever installs the app
  function voice(): Kept<{ here: Member[]; talking: Member[] }, never>

  // ---------- Time and conditions
  function every(o: { day?: string; week?: string; hours?: number }): When
  function at(key: string): When
  function before(key: string, howLong: string): When
  function arrives(webhook: string): When
  function submitted(list: string): When
  function allSubmitted(list: string): When
  function roundEnds(): When
  function any(...w: When[]): When

  // ---------- Changes. Those made in one go are checked against the rules above and saved together, or not at all.
  interface Chance<T> { readonly chance: T } // the server draws it, nobody can predict or repeat it
  function roll(sides: number): number & Partial<Chance<number>>
  interface Keep<D extends Data> {
    add<K extends keyof D & string>(key: K, item: D[K]['input'], o?: { owner?: Member | null }): void
    edit<K extends keyof D & string>(key: K, id: string, item: Partial<D[K]['input']>): void
    give(key: keyof D & string, id: string, to: Member | null): void
    remove(key: keyof D & string, id: string): void
    move(from: keyof D & string, to: keyof D & string, id: string): void // the server moves the thing itself, so it can't be faked
    set<K extends keyof D & string>(key: K, to: D[K]['input']): void
    more(key: keyof D & string, by: number): void // adds to a number, so two people at once both count
    send<K extends keyof D & string>(key: K, now: D[K]['input']): void // live
    shuffle(key: keyof D & string, o?: { again?: boolean }): void
    deal(key: keyof D & string, to: Member[], each: number): void // from the unowned ones, unseen
    newRound(): void
    tell(who: Member, words: string): void // a private notification, if they allow this app to send them
  }
  type Do<A> = (input: A) => void

  // ---------- Interface: Sideband decides how it looks
  type Node = JSX.Element | string | number | boolean | undefined | null | Node[]
  interface Member { id: string; name: string }
  interface Asset { readonly asset: string }
  type Act = () => void
  function Column(p: { children: Node }): JSX.Element
  function Row(p: { children: Node }): JSX.Element
  function Text(p: { as?: 'title' | 'body' | 'note' | 'big'; children: Node }): JSX.Element
  function Button(p: { main?: boolean; does?: Act; link?: string; children: Node }): JSX.Element
  function Members(p: { of: Member[] }): JSX.Element
  function Table(p: { heads: Node[]; rows: Node[][] }): JSX.Element
  function Tabs(p: { children: Record<string, Node> }): JSX.Element
  function Field<T>(p: { label: string; for: Value<T>; value?: T; does: Do<T> }): JSX.Element
  function Form<S extends Shape>(p: { ask: S; send: string; starts?: Partial<Of<S>>; does: Do<Of<S>> }): JSX.Element

  // ---------- Scene: the author decides how it looks
  type Point = readonly [x: number, y: number]
  type Paint = string // any colour. Sideband checks that text on it can be read
  interface Place { x?: number; y?: number; turn?: number; size?: number; fade?: number; moves?: 'travel' | 'enter' | 'emphasis' | 'ambient' }
  interface Touch { says?: string; does?: Act; drag?: 'x' | 'y' | 'free'; drops?: (to: Point, on?: string) => void }
  function Scene(p: { title: string; says: string; x?: Point; y?: Point; color?: Paint; pointer?: (at: Point) => void; draws?: Do<Point[]>; keys?: (key: string, down: boolean) => void; children: Node }): JSX.Element
  function Group(p: Place & Touch & { id?: string; children: Node }): JSX.Element
  function Box(p: Place & Touch & { id?: string; w: number; h: number; round?: number; fill?: Paint; line?: Paint }): JSX.Element
  function Circle(p: Place & Touch & { id?: string; r: number; fill?: Paint; line?: Paint }): JSX.Element
  function Path(p: Place & Touch & { id?: string; d: string | readonly Point[]; fill?: Paint; line?: Paint; thick?: number }): JSX.Element
  function Picture(p: Place & Touch & { src: Asset | string; w?: number; h?: number }): JSX.Element
  function Label(p: Place & { color?: Paint; bold?: boolean; children: Node }): JSX.Element
  function Person(p: Place & Touch & { member: Member; name?: boolean }): JSX.Element

  // ---------- Life inside a view
  function useState<T>(starts: T): [T, (next: T | ((old: T) => T)) => void]
  function useFrame(step: (seconds: number) => void, running?: boolean): void
  function useNow(every: 'second' | 'minute'): Date
  function play(sound: string, o?: { volume?: number }): void
  function chart(points: readonly Point[], w: number, h: number): string

  // ---------- The app. Everything but the name is optional.
  type Look<D extends Data> = { [K in keyof D]: D[K]['look'] } & { me: Member; members: Member[]; keep: Keep<D>; round: number }
  type View<D extends Data> = (look: Look<D>) => Node
  function app<D extends Data>(o: {
    name: string
    about?: string
    for?: 'server' | 'me' // 'me': only on the devices of whoever installs it
    data?: D
    round?: When
    line?: (look: Look<D>) => string
    card?: View<D>
    room?: View<D>
    beside?: View<D> // a panel next to chat
    settings?: Shape
    commands?: Record<string, { about: string; ask?: Shape; message?: true /* also offered on a chat message, which the member then hands to the app */; does: (look: Look<D>, input: any) => void }>
    on?: { when: When | keyof D & string; set?: Partial<Record<keyof D & string, unknown>>; post?: string | string[] /* one at random */; card?: View<D> }[] // happens on the server, also when everyone is offline
    check?: (before: Look<D>, change: { key: string; by: Member; to: any }) => true | string
  }): void
}

declare namespace JSX {
  interface Element { readonly element: string }
  interface ElementChildrenAttribute { children: {} }
  interface IntrinsicAttributes { key?: string | number }
  interface IntrinsicElements {}
}
declare module "sideband/jsx-runtime" {
  export const jsx: any; export const jsxs: any; export const Fragment: (p: { children?: any }) => JSX.Element;
}
