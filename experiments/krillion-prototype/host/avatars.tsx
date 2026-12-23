import type { ReactNode } from 'react'
// Stand-ins for the members' own pictures.
const pictures: Record<string, ReactNode> = {
  mina: <><rect width="48" height="48" fill="#a7dfc3" /><circle cx="31" cy="16" r="7" fill="#fff0a8" /><path d="M0 30 14 16l12 14 8-7 14 13v12H0Z" fill="#4e9b83" /><path d="M0 38 16 26l16 14 16-6v14H0Z" fill="#1f574f" /></>,
  owen: <><rect width="48" height="48" fill="#4a3f7c" /><circle cx="24" cy="24" r="22" fill="none" stroke="#b7a5ef" strokeWidth="4" /><path d="M27 11a13 13 0 1 0 10 20 12 12 0 0 1-10-20Z" fill="#ffe3a3" /><path d="m34 15 1.4 3.6L39 20l-3.6 1.400L34 25l-1.4-3.600L29 20l3.6-1.400Z" fill="#fff" /></>,
  jules: <><rect width="48" height="48" fill="#ffab98" /><path d="m12 13 8 5h8l8-5v15a12 11 0 0 1-24 0Z" fill="#5a3138" /><path d="M16 26q3 2.5 6 0M26 26q3 2.5 6 0" stroke="#ffdcd2" strokeWidth="1.8" fill="none" strokeLinecap="round" /><path d="m22 31h4l-2 2.500Z" fill="#ffdcd2" /></>,
  you: <><rect width="48" height="48" fill="#ffbf6b" /><circle cx="24" cy="24" r="18" fill="#2a2230" /><circle cx="24" cy="24" r="13" fill="none" stroke="#54465c" /><path d="M24 24 11 13a17 17 0 0 1 8-5Z" fill="#6b5b75" /><circle cx="24" cy="24" r="6.5" fill="#ff766d" /><circle cx="24" cy="24" r="2" fill="#ffe9d2" /></>,
}
export function Avatar({ id, name, ...at }: { id: string; name: string; x?: number; y?: number; width?: number; height?: number }) {
  return (
    <svg className="avatar" viewBox="0 0 48 48" aria-hidden="true" {...at}>
      <g clipPath="url(#round)">
        {pictures[id] ?? <><rect width="48" height="48" fill="#33424f" /><text x="24" y="31" textAnchor="middle" fontSize="20" fontWeight="600" fill="#b7c2ca">{name[0]}</text></>}
      </g>
    </svg>
  )
}
