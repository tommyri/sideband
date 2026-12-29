import { Check } from 'lucide-react'

interface ChoiceProps {
  title: string
  detail: string
  selected: boolean
  choose: () => void
}

export function Choice({ title, detail, selected, choose }: ChoiceProps) {
  return (
    <button type="button" aria-pressed={selected} onClick={choose}>
      <span>
        <strong>{title}</strong>
        <small>{detail}</small>
      </span>
      {selected && <Check size={16} aria-hidden="true" />}
    </button>
  )
}
