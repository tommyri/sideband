import type { ApiError } from '../../lib/bindings'

export type ServerStop =
  | { kind: 'changed'; saved?: string | null; received?: string | null }
  | { kind: 'domain' | 'mismatch' }

export function serverStop(reason: unknown): ServerStop | undefined {
  const error = reason as Partial<ApiError> | null
  if (error?.code === 'invitation_mismatch') return { kind: 'mismatch' }
  if (error?.code === 'certificate_validation') return { kind: 'domain' }
  if (error?.code === 'fingerprint_changed' || (error?.fingerprint && error.previousFingerprint))
    return { kind: 'changed', saved: error.previousFingerprint, received: error.fingerprint }
}
