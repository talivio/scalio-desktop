import { useEffect, useState } from 'react'
import { IconImage } from '@talivio/shell'
import { useBridge } from '../../bridge'

// Large photos take a while to decode: few at a time, each file once.
const PARALLEL = 3
const KEPT = 300
const known = new Map<string, Promise<string>>()
let running = 0
const waiting: (() => void)[] = []

function limited<T>(work: () => Promise<T>): Promise<T> {
  return new Promise<void>((go) => {
    if (running < PARALLEL) {
      running++
      go()
    } else waiting.push(go)
  })
    .then(work)
    .finally(() => {
      const next = waiting.shift()
      if (next) next()
      else running--
    })
}

export function Thumbnail({ path }: { path: string }) {
  const bridge = useBridge()
  const [shown, setShown] = useState<{ path: string; url: string } | null>(null)
  useEffect(() => {
    let live = true
    let url = known.get(path)
    if (!url) {
      url = limited(() => bridge.thumbnail(path))
      known.set(path, url)
      url.catch(() => known.delete(path))
      if (known.size > KEPT) known.delete(known.keys().next().value!)
    }
    url.then(
      (u) => live && setShown({ path, url: u }),
      () => {},
    )
    return () => {
      live = false
    }
  }, [bridge, path])
  return (
    <span className="sc-thumb">
      {shown?.path === path ? <img src={shown.url} alt="" draggable={false} /> : <IconImage size={20} />}
    </span>
  )
}
