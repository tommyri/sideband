const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' })

export function ProfileImage({ name, photo }: { name: string; photo?: string | null }) {
  return (
    <span className="profile-picture" aria-hidden="true">
      {photo ? (
        <img src={photo} alt="" />
      ) : (
        graphemes.segment(name.trim()).containing(0)?.segment.toLocaleUpperCase()
      )}
    </span>
  )
}
