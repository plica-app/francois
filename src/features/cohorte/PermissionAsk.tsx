// cohorte-native-v4 FR-31 — a permission the lead needed and nobody could give:
// a background drive stops on it, and Cohorte takes the answer only at a terminal.
// The card shows what it wanted to run and, while framing, the command that allows it
// (`null` at CP1: approving in a terminal would also run the whole build there).

import { revealHidden } from '../../lib/ask-content';
import { ReadBlock } from '../../ui/ReadBlock';
import type { PendingApproval } from './agent-output';
import TerminalCommand from './TerminalCommand';
import './cohorte.css';

export default function PermissionAsk({ ask, command }: { ask: PendingApproval; command: string | null }): JSX.Element {
  return (
    <div className="cohorte-card__terminal">
      <p className="cohorte-card__title">The lead needs your permission to run {revealHidden(ask.tool)}</p>
      {ask.command && <ReadBlock text={revealHidden(ask.command)} className="cohorte-card__command scz" noteClassName="cohorte-card__terminal-text" />}
      <p className="cohorte-card__terminal-text">
        It ran in the background, where Cohorte cannot take a permission, so it stopped. Cohorte
        may keep only the start of a long command: read it whole in the terminal before you answer.
        {command ? ' To allow it, run this in a terminal and type y when it asks:' : ' Use Correct to tell it to do without.'}
      </p>
      {command && <TerminalCommand command={command} />}
    </div>
  );
}
