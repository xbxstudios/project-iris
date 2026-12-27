import { useEffect, useRef } from 'react'
import { api, type State } from './api'
import { Btn } from './controls'

const answer = (keep?: boolean) => api.send({ do: 'close', keep })

/** The first time the window is closed: does the webcam stay on? */
export function Closing({ s }: { s: State }) {
  const ref = useRef<HTMLDialogElement>(null),
    open = s.askClose
  useEffect(() => {
    const d = ref.current!
    if (open && !d.open) {
      d.showModal()
      d.querySelector<HTMLElement>('.main')?.focus()
    } else if (!open && d.open) d.close()
  }, [open])
  return (
    <dialog
      ref={ref}
      className="settings closing"
      aria-labelledby="closing"
      onCancel={e => {
        e.preventDefault()
        answer()
      }}
      onPointerDown={e => {
        if (e.target === e.currentTarget) answer()
      }}
    >
      <div className="frame">
        <h2 id="closing">Keep {s.app} running?</h2>
        <p>
          The webcam stays on. {s.app} waits in the {s.linux ? 'tray' : 'corner by the clock'}.
        </p>
        <div className="btns">
          <Btn onClick={() => answer(false)}>Quit</Btn>
          <Btn main onClick={() => answer(true)}>
            Keep running
          </Btn>
        </div>
      </div>
    </dialog>
  )
}
