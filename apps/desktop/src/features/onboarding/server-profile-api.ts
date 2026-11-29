import type { ProbeInput } from '../../lib/bindings'
import type { ProfileChoices } from '../../lib/generated/ProfileChoices'
import { invokeBridge } from '../../lib/tauri'

export const getServerProfiles = ({ host, port }: Pick<ProbeInput, 'host' | 'port'>) =>
  invokeBridge<ProfileChoices>('server_profile_choices', { host, port })

export const setServerDefault = (serverId: string, profileId: string | null, revision: string) =>
  invokeBridge<void>('set_server_default', { serverId, profileId, revision })
