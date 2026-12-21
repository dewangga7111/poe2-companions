// Latest item copied in game. Subscribes to backend pushes once.
import { itemStatus, onItemCopied, type CopiedItem } from './backend'
import { demoItem, isDemo } from './demo'

export const items = $state<{ last: CopiedItem | null; error: string | null }>({
  last: null,
  error: null,
})

let started = false

/** `onCopied` runs for every item copied after start (e.g. to open the page). */
export function startItemStore(onCopied?: (c: CopiedItem) => void) {
  if (started) return
  started = true
  if (isDemo()) {
    items.last = demoItem()
    return
  }
  onItemCopied((c) => {
    items.last = c
    onCopied?.(c)
  }).catch((e) => (items.error = String(e)))
  itemStatus()
    .then((s) => {
      items.last ??= s.last
      items.error = s.error
    })
    .catch((e) => (items.error = String(e)))
}
