import { useEffect, useRef, useState } from 'react'
import { Icon, Row } from './controls'
import {
  assign,
  called,
  DEFAULTS,
  keysOf,
  nine,
  pressed,
  range,
  taken,
  type Action,
  type Keys,
  type Kind,
} from './keys'

export type ShortcutProps = {
  own: Partial<Keys>
  setOwn(k: Partial<Keys>): void
  scenes: { name: string }[]
  presets: { name: string }[]
}

const FIXED: [string, string[]][] = [
  ['Close a panel', ['Esc']],
  ['Zoom', ['Mouse wheel']],
  ['Bigger slider steps', ['Shift', 'Arrows']],
  ['Reset a slider', ['Backspace']],
]
const MODIFIERS = ['Control', 'Alt', 'AltGraph', 'Shift', 'Meta']
const Caps = ({ of }: { of: string[] }) => (
  <span className="keys">
    {of.map(x => (
      <kbd key={x}>{x}</kbd>
    ))}
  </span>
)

function Shortcut({
  action,
  title,
  own,
  setOwn,
}: { action: Action; title: string } & Pick<ShortcutProps, 'own' | 'setOwn'>) {
  const keys = keysOf(own),
    now = keys[action],
    [on, setOn] = useState(false),
    [wrong, setWrong] = useState(false),
    [ask, setAsk] = useState<{ key: string; from: Action } | null>(null),
    chip = useRef<HTMLButtonElement>(null),
    back = useRef(false)
  // The buttons change while a key is chosen. The keyboard ends where it began.
  useEffect(() => {
    if (!on && back.current) chip.current?.focus()
    back.current = false
  }, [on])
  const stop = (focus = true) => {
    back.current = focus
    setOn(false)
    setWrong(false)
    setAsk(null)
  }
  const put = (key: string | null) => {
    setOwn(assign(own, action, key))
    stop()
  }
  const want = (key: string) => {
    const from = taken(keys, key)
    if (from && from !== action) {
      setOn(true)
      setWrong(false)
      setAsk({ key, from })
    } else put(key)
  }
  const press = (e: React.KeyboardEvent) => {
    if (e.key === 'Tab') return
    e.preventDefault()
    if (e.repeat || MODIFIERS.includes(e.key) || e.key === 'Escape') return
    const key = pressed(e.nativeEvent)
    if (key) want(key)
    else setWrong(true)
  }
  const note = ask
    ? `${ask.key.replaceAll(' ', ' + ')} is used by ${called(ask.from)}`
    : wrong
      ? 'This key can’t be used'
      : undefined
  return (
    <div
      onBlur={e => {
        if (on && !e.currentTarget.contains(e.relatedTarget)) stop(false)
      }}
      onKeyDown={e => {
        if (!on || e.key !== 'Escape') return
        // Otherwise the settings close too.
        e.preventDefault()
        e.stopPropagation()
        stop()
      }}
    >
      <Row title={title} note={note && <span role="status">{note}</span>}>
        {ask ? (
          <span className="keys">
            <button key="no" className="soft mini" onClick={() => stop()}>
              Cancel
            </button>
            <button key="yes" className="soft mini main" autoFocus onClick={() => put(ask.key)}>
              Use here
            </button>
          </span>
        ) : (
          <span className="keys chosen">
            <button
              key="chip"
              ref={chip}
              className={'soft chip' + (on ? ' on' : '')}
              aria-label={on ? `Press a key for ${title}` : `${title}: ${now ?? 'off'}. Change`}
              onClick={() => (on ? stop() : setOn(true))}
              onKeyDown={on ? press : undefined}
            >
              {on ? 'Press a key' : (now?.replaceAll(' ', ' + ') ?? 'Off')}
            </button>
            {on && now ? (
              <button className="tiny" aria-label={`Turn off ${title}`} title="Turn off" onClick={() => put(null)}>
                <Icon name="Off" />
              </button>
            ) : (
              !on &&
              action in own && (
                <button
                  className="tiny"
                  aria-label={`Reset ${title}`}
                  title="Reset"
                  onClick={() => want(DEFAULTS[action]!)}
                >
                  <Icon name="Undo" />
                </button>
              )
            )}
          </span>
        )}
      </Row>
    </div>
  )
}

function Nine({
  kind,
  title,
  of,
  own,
  setOwn,
}: { kind: Kind; title: string; of: { name: string }[] } & Pick<ShortcutProps, 'own' | 'setOwn'>) {
  const all = range(keysOf(own), kind)
  return (
    <details className="card">
      <summary className="set-row">
        <div>{title}</div>
        <span className="keys">
          {all ? <Caps of={all.split(/ (?!–|9)/)} /> : <span className="dim">Custom</span>}
          <Icon name="More" />
        </span>
      </summary>
      {nine(kind).map((a, i) => (
        <Shortcut key={a} action={a} title={`${i + 1}. ${of[i]?.name ?? 'Empty'}`} {...{ own, setOwn }} />
      ))}
    </details>
  )
}

export function Shortcuts({ own, setOwn, scenes, presets }: ShortcutProps) {
  return (
    <>
      <div className="card">
        <Shortcut action="record" title="Start or stop recording" {...{ own, setOwn }} />
        <Shortcut action="snapshot" title="Take a snapshot" {...{ own, setOwn }} />
      </div>
      <Nine kind="scene" title="Switch scenes" of={scenes} {...{ own, setOwn }} />
      <Nine kind="preset" title="Use presets" of={presets} {...{ own, setOwn }} />
      {!!Object.keys(own).length && (
        <button className="soft all" onClick={() => setOwn({})}>
          Reset all
        </button>
      )}
      <div className="card">
        {FIXED.map(([t, k]) => (
          <Row key={t} title={t}>
            <Caps of={k} />
          </Row>
        ))}
      </div>
    </>
  )
}
