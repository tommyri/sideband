import { unreadBadge } from '../dm/model'
import { unreadText } from './unread'

/**
 * The mention count, or a dot for other new messages, inside a button. A button with its own label never
 * reads its contents out, so name `id` in its `aria-describedby`.
 */
export function UnreadMark({
  id,
  unread,
  mentions,
}: {
  id: string
  unread: boolean
  mentions: number
}) {
  return (
    <>
      {unread && !mentions && <span className="unread-marker" aria-hidden="true" />}
      {mentions > 0 && (
        <span className="unread-count" aria-hidden="true">
          {unreadBadge(mentions)}
        </span>
      )}
      <span id={id} hidden>
        {unreadText(unread, mentions)}
      </span>
    </>
  )
}
