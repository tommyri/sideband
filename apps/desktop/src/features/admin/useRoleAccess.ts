import { useEffect, useState } from 'react'
import type { RoleMember } from '../../lib/generated/RoleMember'
import type { RoleSnapshot } from '../../lib/generated/RoleSnapshot'
import { errorText } from '../chat/api'
import { roleAccess, type Access, type Proposal } from './roles'

// Key every response to the exact selection and live snapshot. In particular, never
// display a previous member's result while a new request is in flight.
export function useRoleAccess(
  server: string,
  snapshot: RoleSnapshot,
  target?: RoleMember,
  roles?: string[],
  proposed?: Proposal,
  online = true,
): { access?: Access; error?: string } {
  const [result, setResult] = useState<{
    snapshot: RoleSnapshot
    member: string
    roles: string[]
    proposed?: Proposal
    access?: Access
    error?: string
  }>()
  const member = target?.id
  useEffect(() => {
    if (!online || !member || !roles) return
    let active = true
    const request = { snapshot, member, roles, proposed }
    roleAccess(server, member, roles, proposed)
      .then((access) => {
        if (active) setResult({ ...request, access })
      })
      .catch((e) => {
        if (active) setResult({ ...request, error: errorText(e) })
      })
    return () => {
      active = false
    }
  }, [server, snapshot, member, roles, proposed, online])
  return result &&
    result.snapshot === snapshot &&
    result.member === member &&
    result.roles === roles &&
    result.proposed === proposed
    ? result
    : {}
}
