const NINE = [1, 2, 3, 4, 5, 6, 7, 8, 9] as const
type Nth = (typeof NINE)[number]
export type Kind = 'scene' | 'preset'
export type Action = 'record' | 'snapshot' | `${Kind}${Nth}`
/** Modifiers and one key with spaces between them, like "Ctrl Alt R". `null` is a shortcut that is off. */
export type Keys = Record<Action, string | null>

export const nine = (kind: Kind): Action[] => NINE.map(n => `${kind}${n}` as const)
export const DEFAULTS = {
  record: 'R',
  snapshot: 'S',
  ...Object.fromEntries(NINE.flatMap(n => [[`scene${n}`, `${n}`] as const, [`preset${n}`, `Alt ${n}`] as const])),
} as Keys
const ACTIONS = Object.keys(DEFAULTS) as Action[]

/** Which scene or preset an action means, counted from 0. */
export function nth(a: Action): { kind: Kind; i: number } | null {
  const [, kind, n] = /^(scene|preset)(\d)$/.exec(a) ?? []
  return kind ? { kind: kind as Kind, i: +n - 1 } : null
}
export const called = (a: Action) => a.replace(/\d/, ' $&').replace('record', 'recording')

/** Only what differs from the defaults is saved. */
export const keysOf = (own: Partial<Keys>): Keys => ({ ...DEFAULTS, ...own })
export const taken = (keys: Keys, key: string) => ACTIONS.find(a => keys[a] === key)
/** Gives an action its key, and takes that key away from the one that had it. */
export function assign(own: Partial<Keys>, action: Action, key: string | null): Partial<Keys> {
  const next = { ...own },
    put = (a: Action, k: string | null) => {
      if (k === DEFAULTS[a]) delete next[a]
      else next[a] = k
    },
    old = key && taken(keysOf(own), key)
  if (old) put(old, null)
  put(action, key)
  return next
}

/**
 * The shortcut that was pressed, or `null` for keys that can't be one: those that move around, edit text or belong to the system.
 *
 * A letter counts as it is printed on the key. The row of digits counts by its place, because French keyboards need Shift for
 * them. So do letters of other alphabets, whose keys carry a Latin one too.
 */
export function pressed(e: KeyboardEvent): string | null {
  if (e.metaKey || e.isComposing) return null
  // AltGr writes characters. Windows reports it as Ctrl and Alt.
  const graph = e.getModifierState('AltGraph'),
    digit = !graph && /^Digit(\d)$/.exec(e.code)?.[1]
  let key = digit || e.key
  if (/^F\d+$/.test(key)) {
    if (key === 'F4' && e.altKey) return null
  } else {
    if ([...key].length !== 1 || !key.trim()) return null
    if (/\p{L}/u.test(key) && !/\p{Script=Latin}/u.test(key)) key = /^Key([A-Z])$/.exec(e.code)?.[1] ?? key
    // ß would become two letters.
    if (key.toUpperCase().length === 1) key = key.toUpperCase()
  }
  // Shift is already part of a sign like "?".
  const shift = e.shiftKey && /^(F\d+|\d|\p{L})$/u.test(key)
  return [e.ctrlKey && !graph && 'Ctrl', e.altKey && !graph && 'Alt', shift && 'Shift', key].filter(Boolean).join(' ')
}
/** Whether a text field leaves this shortcut alone. */
export const besideText = (key: string) => /^(Shift )?F\d|^Alt /.test(key)

/** For a tooltip. */
export const hint = (text: string, key: string | null) => (key ? `${text} (${key.replaceAll(' ', '+')})` : text)
/** For `aria-keyshortcuts`. */
export const spoken = (key: string | null) =>
  key?.replace('+', 'Plus').replace('Ctrl', 'Control').replaceAll(' ', '+') ?? undefined
/** "1 – 9" while all nine follow each other, otherwise nothing. */
export function range(keys: Keys, kind: Kind): string | null {
  const first = keys[`${kind}1`]
  if (!first?.endsWith('1')) return null
  const before = first.slice(0, -1)
  return NINE.every(n => keys[`${kind}${n}`] === before + n) ? `${before}1 – 9` : null
}
