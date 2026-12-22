import { afterEach } from 'vitest'
import { cleanup, configure } from '@testing-library/react'

// One second, the default, is too short on a busy or emulated machine.
configure({ asyncUtilTimeout: 5000 })

afterEach(() => {
  cleanup()
  localStorage.clear()
})
