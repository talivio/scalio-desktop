import { beforeEach, expect, it, vi } from 'vitest'
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { LANG_KEY } from '@talivio/shell'
import { App } from './App'
import { createMock, image, job, SAMPLES, type MockOptions } from './bridge/mock'
import { BridgeError } from './bridge'
import type { StartView } from './app/Main'

beforeEach(() => localStorage.setItem(LANG_KEY, 'en'))

function open(options: MockOptions = {}, start: StartView = {}) {
  const bridge = createMock(options)
  render(<App bridge={bridge} start={start} noSplash />)
  return bridge
}
const button = (name: string | RegExp) => screen.findByRole('button', { name })
const click = async (name: string | RegExp) => fireEvent.click(await button(name))
const dialogButton = (which: 'ok' | 'cancel') =>
  waitFor(() => {
    const found = document.querySelector<HTMLElement>(`[data-confirm="${which}"]`)
    if (!found) throw new Error('no dialog')
    return found
  })
const paths = SAMPLES.map((s) => s.path)

it('puts the chosen images into the queue with the chosen settings', async () => {
  const bridge = open()
  const add = vi.spyOn(bridge, 'addJobs')
  expect((await button('Enlarge image')).hasAttribute('disabled')).toBe(true)
  await click('Choose images…')
  await screen.findByText('harbour.jpg')
  screen.getByText('becomes 2400 × 1600')
  fireEvent.click(screen.getByRole('radio', { name: 'Drawing or logo' }))
  fireEvent.click(screen.getByRole('radio', { name: '4×' }))
  screen.getByText('becomes 4800 × 3200')
  expect(screen.queryByRole('slider')).toBeNull()
  fireEvent.click(screen.getByRole('radio', { name: 'WebP' }))
  fireEvent.change(screen.getByRole('slider', { name: 'Quality' }), { target: { value: '75' } })
  await click('Enlarge 3 images')
  expect(add).toHaveBeenCalledExactlyOnceWith(paths, { model: 'drawing', size: { kind: 'scale', factor: 4 }, format: 'webp', quality: 75 })
  expect(await screen.findAllByText('Waiting')).toHaveLength(3)
  expect(screen.queryByText(/^becomes/)).toBeNull()
})

it('takes dropped folders and files, each image once', async () => {
  const bridge = open()
  await button('Choose images…')
  const inspect = vi.spyOn(bridge, 'inspect')
  act(() => bridge.drop({ type: 'over' }))
  expect(document.querySelector('[data-dragging]')).not.toBeNull()
  act(() => bridge.drop({ type: 'drop', paths: ['C:\\Photos'] }))
  expect(document.querySelector('[data-dragging]')).toBeNull()
  await screen.findByText('3 images chosen')
  act(() => bridge.drop({ type: 'drop', paths: [paths[0]!, 'C:\\Photos\\new.png'] }))
  await screen.findByText('4 images chosen')
  expect(inspect.mock.calls).toEqual([[['C:\\Photos']], [[paths[0], 'C:\\Photos\\new.png']]])
  await click('Remove new.png')
  await screen.findByText('3 images chosen')
})

it('says when a folder has no images or a file is none', async () => {
  const bridge = open()
  bridge.pickFolder = async () => ({ images: [], skipped: 0, emptyFolders: 1 })
  await click('Choose a folder…')
  await screen.findByText('This folder has no images directly inside.')
  bridge.inspect = async () => ({ images: [image('a.png')], skipped: 2, emptyFolders: 0 })
  act(() => bridge.drop({ type: 'drop', paths: ['x'] }))
  await screen.findByText(/^2 files were left out/)
})

it('keeps the width within what the engine takes', async () => {
  open({}, { images: SAMPLES })
  fireEvent.click(await screen.findByRole('radio', { name: 'Width' }))
  const start = await button('Enlarge 3 images')
  const width = screen.getByRole('spinbutton', { name: 'Width in pixels' })
  expect(start.hasAttribute('disabled')).toBe(false)
  for (const bad of ['', '15', '70000']) {
    fireEvent.change(width, { target: { value: bad } })
    expect(start.hasAttribute('disabled')).toBe(true)
  }
  fireEvent.change(width, { target: { value: '3000' } })
  expect(start.hasAttribute('disabled')).toBe(false)
  screen.getByText('becomes 3000 × 2000')
})

it('follows a job, also when its news overtakes the answer', async () => {
  const bridge = open()
  await button('Choose images…')
  act(() => bridge.emit('job-changed', job(1, { status: 'processing', progress: 40 })))
  expect((await screen.findByRole('progressbar')).getAttribute('aria-valuenow')).toBe('40')
  act(() => bridge.emit('job-changed', job(1, { status: 'failed', error: 'engine.out_of_memory' })))
  await screen.findByText(/^The graphics card ran out of memory/)
  expect(screen.queryByRole('progressbar')).toBeNull()
})

it('cancels one or all, clears what is over and shows a result', async () => {
  const bridge = open({ jobs: [job(1, { status: 'completed', result: 'C:\\Photos\\a.png' }), job(2, { status: 'processing' }), job(3)] })
  const cancel = vi.spyOn(bridge, 'cancelJobs')
  const reveal = vi.spyOn(bridge, 'revealJob')
  await click('Show in folder')
  expect(reveal).toHaveBeenCalledWith(1)
  await click(`Cancel ${job(3).name}`)
  await screen.findByText('Cancelled')
  await click('Clear finished')
  await waitFor(() => expect(screen.getAllByRole('listitem')).toHaveLength(1))
  await click(`Cancel ${job(2).name}`)
  await waitFor(() => expect(cancel.mock.calls).toEqual([[3], [2]]))
})

it('compares before and after with the keyboard too', async () => {
  const bridge = open({ jobs: [job(1, { status: 'completed' })] })
  const compare = vi.spyOn(bridge, 'compareJob')
  await click('Compare')
  const dialog = await screen.findByRole('dialog')
  const slider = await within(dialog).findByRole('slider')
  fireEvent.change(slider, { target: { value: '80' } })
  expect((slider.parentElement as HTMLElement).style.getPropertyValue('--at')).toBe('80%')
  fireEvent.click(within(dialog).getByRole('radio', { name: 'Detail' }))
  await waitFor(() => expect(compare.mock.calls).toEqual([[1, 'fit'], [1, 'detail']]))
})

it('says that the engine cannot run, and tries again', async () => {
  const bridge = open({ engine: 'engine.no_gpu' })
  await screen.findByText(/^No graphics card that Scalio can use/)
  bridge.engineStatus = async () => null
  await click('Try again')
  await waitFor(() => expect(screen.queryByText(/^No graphics card/)).toBeNull())
})

it('asks before it closes with running jobs', async () => {
  const bridge = open({ jobs: [job(1, { status: 'processing' })] })
  const quit = vi.spyOn(bridge, 'quit')
  const stay = vi.spyOn(bridge, 'stayOpen')
  await screen.findByRole('progressbar')
  act(() => bridge.emit('close-requested', null))
  fireEvent.click(await dialogButton('cancel'))
  await waitFor(() => expect(stay).toHaveBeenCalledOnce())
  expect(quit).not.toHaveBeenCalled()
  await waitFor(() => expect(document.querySelector('[data-confirm]')).toBeNull())
  act(() => bridge.emit('close-requested', null))
  fireEvent.click(await dialogButton('ok'))
  await waitFor(() => expect(quit).toHaveBeenCalledOnce())
})

it('installs an update only when no job is running', async () => {
  const update = { latest: '0.4.0', size: 10 }
  const bridge = open({ update, jobs: [job(1, { status: 'processing' })] }, { checkAfterMs: 0 })
  const download = vi.spyOn(bridge, 'updateDownload')
  await click('Install now')
  await screen.findByText(/^Images are still being enlarged\. Install the update/)
  expect(download).not.toHaveBeenCalled()
  act(() => bridge.emit('job-changed', job(1, { status: 'completed' })))
  await click('Install now')
  await waitFor(() => expect(download).toHaveBeenCalledOnce())
})

it('does not offer a skipped update, but a required one cannot be put off', async () => {
  open({ update: { latest: '0.4.0', skipped: true } }, { checkAfterMs: 0 })
  await button('Choose images…')
  await new Promise((r) => setTimeout(r, 50))
  expect(screen.queryByRole('button', { name: 'Install now' })).toBeNull()
})

it('offers no way around a required update', async () => {
  open({ update: { latest: '0.4.0', required: true } }, { checkAfterMs: 0 })
  await button('Install now')
  expect(screen.queryByRole('button', { name: /Later|Skip/ })).toBeNull()
})

it('shows a failed command as a sentence', async () => {
  const bridge = open()
  bridge.pickImages = () => Promise.reject(new BridgeError('nobody_knows'))
  await click('Choose images…')
  await screen.findByText(/^Something went wrong/)
})
