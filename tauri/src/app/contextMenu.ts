/** Whether the WebView's own menu (reload, back, …) is of use: copy and paste need it. */
export function wantsContextMenu(target: EventTarget | null): boolean {
  if (target instanceof Element && target.closest('input, textarea, [contenteditable]')) return true
  return (getSelection()?.toString() ?? '') !== ''
}

export function limitContextMenu(): void {
  document.addEventListener('contextmenu', (e) => {
    if (!wantsContextMenu(e.target)) e.preventDefault()
  })
}
