export * from './types'
export { BridgeError, toBridgeError } from './errors'

import { createContext, useContext } from 'react'
import type { Bridge } from './types'

export const BridgeContext = createContext<Bridge | null>(null)

export function useBridge(): Bridge {
  const bridge = useContext(BridgeContext)
  if (!bridge) throw new Error('useBridge() needs a BridgeContext above it')
  return bridge
}
