/** The app icon as a drawing, sharp at every size. */
export function ScalioMark({ size }: { size: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 256 256" aria-hidden="true" focusable="false">
      <path className="sc-mark-shield" d="M128 24 32 72v72c0 48 40 76 96 88 56-12 96-40 96-88V72z" />
      <path className="sc-mark-line" d="m88 136 32-48 24 32 32-48" />
    </svg>
  )
}
