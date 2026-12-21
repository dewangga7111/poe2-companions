/** The page on screen. `?page=tree` opens a page directly (dev aid for previews). */
export const nav = $state({ page: new URLSearchParams(location.search).get('page') ?? 'dashboard' })
