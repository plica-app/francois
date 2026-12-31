// Cohorte's one-colour mark, the paths of specs/design/cohorte-mark.svg. It takes the colour of
// the text around it and is decorative: the control that carries it names itself. The viewBox
// crops the file's empty margin, as frame 114 does.

export function CohorteMark({ size = 14, className }: { size?: number; className?: string }) {
  return (
    <svg xmlns="http://www.w3.org/2000/svg" className={className} width={size} height={size} viewBox="5 10 44 44" fill="currentColor" aria-hidden>
      <rect x="8" y="27.75" width="17" height="8.5" rx="4.25" />
      <path d="M 44.03 23.08 A 12 12 0 1 0 44.03 40.92" fill="none" stroke="currentColor" strokeWidth="8.5" />
    </svg>
  );
}
