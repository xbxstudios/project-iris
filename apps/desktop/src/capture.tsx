import { useEffect, useRef, useState } from 'react'
import { api, type State } from './api'
import { Icon } from './controls'
import { hint, spoken, type Keys } from './keys'

const two = (n: number) => String(n).padStart(2, '0')
export const clock = (s: number) =>
  (s >= 3600 ? Math.floor(s / 3600) + ':' : '') + two(Math.floor(s / 60) % 60) + ':' + two(s % 60)
/** Rounded down, so it never promises too much. */
export const lasts = (s: number) =>
  s < 60
    ? 'Less than a minute'
    : s < 3600
      ? `${Math.floor(s / 60)} min`
      : s < 360000
        ? `${Math.floor(s / 3600)} h`
        : 'Over 100 h'

/** Lies under the video, where it covers nothing. Works while another part of the app is open. */
export function CaptureBar({ s, live, say, keys }: { s: State; live: boolean; say(t: string): void; keys: Keys }) {
  const c = s.capture,
    busy = c.recording === 'on' || c.recording === 'paused',
    seen = useRef(c.count),
    [flash, setFlash] = useState(0)
  useEffect(() => {
    if (c.count > seen.current) {
      if (c.saved && !c.saved.endsWith('.mp4')) {
        say('Snapshot saved')
        setFlash(f => f + 1)
      } else say('Recording saved')
    }
    seen.current = c.count
  }, [c.count, c.saved, say])
  return (
    <div className={'capture' + (busy ? ' busy' : '')}>
      {busy && c.low && c.room != null && (
        <span className="left" role="status">
          {lasts(c.room)} left
        </span>
      )}
      {!!c.count && (
        <button
          className="soft folder"
          aria-label="Show in folder"
          title="Show in folder"
          onClick={() => api.send({ do: 'showCaptures' })}
        >
          <Icon name="Folder" />
        </button>
      )}
      <button
        className="soft"
        aria-label="Snapshot"
        title={hint('Snapshot', keys.snapshot)}
        aria-keyshortcuts={spoken(keys.snapshot)}
        disabled={!live}
        onClick={() => api.send({ do: 'snapshot' })}
      >
        <span key={flash} className={flash ? 'snap' : ''}>
          <Icon name="Snapshot" />
        </span>
      </button>
      <button
        className={'soft rec ' + c.recording}
        title={hint(busy ? 'Stop recording' : 'Record', keys.record)}
        aria-keyshortcuts={spoken(keys.record)}
        aria-label={busy ? 'Stop recording' : c.recording === 'saving' ? 'Saving recording' : 'Record'}
        disabled={busy ? false : !live || c.recording === 'saving'}
        onClick={() => api.send({ do: 'record', on: !busy })}
      >
        <i />
        {busy ? (
          <>
            <time>{clock(c.seconds)}</time>
            {c.recording === 'paused' && <span>Paused</span>}
          </>
        ) : c.recording === 'saving' ? (
          'Saving…'
        ) : (
          'Record'
        )}
      </button>
    </div>
  )
}
