#!/usr/bin/env node
// Links the Talivio shell kit (window frame, menus, settings, design tokens) to vendor/talivio-desktop. The kit is not
// part of this repository; TALIVIO_DESKTOP names the folder it was cloned to.
import { existsSync, mkdirSync, realpathSync, rmSync, symlinkSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const vendor = join(dirname(fileURLToPath(import.meta.url)), '..', 'vendor')
const link = join(vendor, 'talivio-desktop')
const marker = join('design', 'shell', 'react', 'src', 'index.ts')
const wanted = process.env.TALIVIO_DESKTOP

if (!wanted) {
  if (existsSync(join(link, marker))) process.exit(0)
  console.error('Set TALIVIO_DESKTOP to the folder of the Talivio shell kit, then run this again.')
  process.exit(1)
}
const target = resolve(wanted)
if (!existsSync(join(target, marker))) {
  console.error(`No shell kit in ${target}.`)
  process.exit(1)
}
if (existsSync(link) && realpathSync(link) === realpathSync(target)) process.exit(0)
mkdirSync(vendor, { recursive: true })
rmSync(link, { force: true }) // the link only; a real folder makes this fail
symlinkSync(target, link, process.platform === 'win32' ? 'junction' : 'dir')
console.log(`vendor/talivio-desktop -> ${target}`)
