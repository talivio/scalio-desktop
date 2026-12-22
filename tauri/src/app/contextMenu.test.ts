import { expect, it } from 'vitest'
import { fireEvent } from '@testing-library/react'
import { limitContextMenu } from './contextMenu'

it('leaves the WebView menu only where text can be copied or pasted', () => {
  limitContextMenu()
  document.body.innerHTML = '<p>plain</p><textarea></textarea>'
  const plain = document.querySelector('p')!
  // fireEvent returns false when the default was prevented.
  expect(fireEvent.contextMenu(plain)).toBe(false)
  expect(fireEvent.contextMenu(document.querySelector('textarea')!)).toBe(true)
  getSelection()!.selectAllChildren(plain)
  expect(fireEvent.contextMenu(plain)).toBe(true)
})
