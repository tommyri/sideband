// The part of the planned SDK that Krillion needs. A prototype, not a promise.
declare module 'sideband' {
  // ---------- Values
  interface Value<T> { readonly type: T }
  type Shape = Record<string, Value<any>>
  type Of<S extends Shape> = { [K in keyof S]: S[K]['type'] }
  export function text(o?: { max?: number }): Value<string>
  export function number(o?: { min?: number; max?: number }): Value<number>
  export function many<S extends Shape>(shape: S, o?: { max?: number }): Value<Of<S>[]>

  // ---------- Data the server keeps
  interface When { readonly when: string }
  interface Rules {
    add?: 'anyone'
    perMember?: number
    /** Sealed until. Without it, everyone can see. */
    see?: { owner: true; everyone: When }
    /** What others learn about things they can't see. Nothing, unless you ask. */
    shows?: 'count' | 'who'
    closes?: When
  }
  interface Kept<L, I> { readonly look: L; readonly input: I }
  type Data = Record<string, Kept<any, any>>
  type Thing<T> = T & { id: string; owner: Member }
  interface List<T> { all: Thing<T>[]; mine?: Thing<T>; count: number; who: Member[] }
  export function list<S extends Shape>(shape: S, rules?: Rules): Kept<List<Of<S>>, Of<S>>
  export function submitted(list: string): When
  export function allSubmitted(list: string): When
  export function roundEnds(): When
  export function any(...w: When[]): When

  // ---------- What an app can draw
  export type Node = JSX.Element | string | number | boolean | undefined | null | Node[]
  export interface Member { id: string; name: string }
  export type Color = string

  /** Controls. Sideband decides how they look. */
  export function Column(p: { children: Node }): JSX.Element
  export function Row(p: { children: Node }): JSX.Element
  export function Text(p: { as?: 'title' | 'strong' | 'body' | 'note'; color?: Color; children: Node }): JSX.Element
  export function Button(p: { main?: boolean; does?: () => void; link?: string; children: Node }): JSX.Element
  export function Members(p: { of: Member[] }): JSX.Element
  export function Tabs(p: { end?: Node; children: Record<string, Node> }): JSX.Element
  /** A column for each head. `mine` lifts one column out. */
  export function Table(p: { mine?: number; heads: Node[]; rows: { title: string; cells: Node[] }[] }): JSX.Element
  export function Cell(p: { marked?: boolean; says?: string; does?: () => void; children: Node }): JSX.Element
  export function Sheet(p: { title: string; says?: string; close: () => void; children: Node }): JSX.Element
  export function Form<S extends Shape>(p: {
    ask: S
    starts?: Partial<Of<S>>
    send: string
    says?: string
    /** Turns the words in pasted pictures into values. The app never gets the pictures. */
    read?: { says: string; does: (pictures: Line[][]) => Partial<Of<S>> }
    check?: (now: Of<S>) => { ok: boolean; says: string }
    does: (values: Of<S>) => void
  }): JSX.Element
  export interface Line { text: string; x: number; y: number }

  /** A scene. The author decides how it looks. Positions are pixels. */
  interface Moves { moves?: 'enter' | 'travel'; takes?: number; after?: number }
  export function Scene(p: { title: string; says: string; children: Node }): JSX.Element
  export function Group(p: { x?: number; y?: number; fade?: number; children: Node }): JSX.Element
  export function Box(p: Moves & { x: number; y: number; w: number; h: number; round?: number; fill?: Color; fade?: number; says?: string }): JSX.Element
  export function Circle(p: Moves & { x: number; y: number; r: number; fill?: Color; fade?: number }): JSX.Element
  export function Path(p: Moves & { d: string; fill?: Color; fade?: number; says?: string }): JSX.Element
  export function Label(p: Moves & { x: number; y: number; align?: 'left' | 'center' | 'right'; size?: number; bold?: boolean; color?: Color; children: Node }): JSX.Element
  /** Sideband draws the person. The first note stands out. */
  export function Person(p: Moves & { member: Member; x: number; y: number; size?: number; notes?: string[]; faded?: boolean; does?: () => void }): JSX.Element
  /** Puts controls inside a scene. */
  export function Float(p: { x: number; y: number; children: Node }): JSX.Element

  export function useState<T>(starts: T): [T, (next: T | ((old: T) => T)) => void]
  /** Attaches something to the member's next message. They still write and send it. */
  export function discuss(card: { title: string; text: string; note?: string; color?: Color; member?: Member }): void

  // ---------- The app
  interface Keep<D extends Data> { add<K extends keyof D & string>(key: K, item: D[K]['input']): void }
  type Look<D extends Data> = { [K in keyof D]: D[K]['look'] } & {
    me: Member
    members: Member[]
    keep: Keep<D>
    round: { number: number; closed: boolean }
    /** The space this view has. */
    size: { w: number; h: number }
  }
  type View<D extends Data> = (look: Look<D>) => Node
  export function app<D extends Data>(o: {
    name: string
    about?: string
    data?: D
    /** Sideband names each round and lets people step back through them. */
    round?: { name: string; day: string; number: number; on: string }
    line?: View<D>
    card?: View<D>
    room?: View<D>
    /** A chat that opens with the same rule as a list. */
    chat?: { name: string; opensWith: keyof D & string; locked: string }
    on?: { when: When; card: true }[]
  }): void
}
declare namespace JSX {
  interface Element { readonly element: string }
  type ElementType = (props: any) => import('sideband').Node
  interface ElementChildrenAttribute { children: {} }
  interface IntrinsicAttributes { key?: string | number }
  interface IntrinsicElements {}
}
declare module 'sideband/jsx-runtime' {
  export const jsx: any
  export const jsxs: any
  export const Fragment: (p: { children?: any }) => JSX.Element
}
