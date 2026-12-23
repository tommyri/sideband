import type { Drawn, Node } from 'sideband'
export const jsx: any
export const jsxs: any
export const Fragment: (p: { children?: any }) => Drawn
export namespace JSX {
  type Element = Drawn
  type ElementType = (props: any) => Node
  interface ElementChildrenAttribute { children: {} }
  interface IntrinsicAttributes { key?: string | number }
  interface IntrinsicElements {}
}
