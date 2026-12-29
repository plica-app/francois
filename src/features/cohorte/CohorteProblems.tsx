// Why nothing, or not everything, is listed (Figma 95 · States): cards while there is nothing to
// list, one quiet line per failing project above the lanes. The wrapper stays mounted, so a new
// problem is announced. Every Cohorte string is rendered as plain text.

import { useEffect, useState } from 'react';
import { projectUpdate } from '../../lib/api';
import { lookAgain, syncTickets } from '../../lib/cohorteStore';
import { requestProjectSettings } from '../../lib/project-settings-request';
import { useStore } from '../../lib/store';
import { Button, type ButtonKind } from '../../ui/Button';
import { StateIcon } from '../../ui/StateIcon';
import { actionLabel, copyFlash, folderReader, type ProblemAction, type ProblemCard } from './cohorte-problems';
import './cohorte-problems.css';

/** One sender for the whole app: a second click, or a second view, sends nothing while one is out. */
const readFolder = folderReader(projectUpdate);

interface Run {
  busy: boolean;
  copied: boolean;
  onAction: (action: ProblemAction) => void;
}

function Actions({ actions, busy, copied, onAction }: { actions: ProblemAction[] } & Run) {
  return (
    <div className="cohorte-problem__actions">
      {actions.map((action, i) => {
        const variant: ButtonKind = i === 0 ? 'secondary' : 'ghost';
        return (
          <Button key={action.type} variant={variant} size="sm" busy={action.type === 'readWith' && busy} onClick={() => onAction(action)}>
            {actionLabel(action, copied)}
          </Button>
        );
      })}
    </div>
  );
}

const Glyph = ({ tone }: { tone: ProblemCard['tone'] }) => <StateIcon kind={tone === 'danger' ? 'failed' : 'idle'} size={16} />;

/** The card's words, its path set apart so that only the path truncates. */
function Text({ text, path }: ProblemCard) {
  const at = path === undefined ? -1 : text.indexOf(path);
  if (path === undefined || at < 0) return text;
  return (
    <>
      {text.slice(0, at)}
      <code className="cohorte-problem__path" title={path}>
        {path}
      </code>
      {text.slice(at + path.length)}
    </>
  );
}

export default function CohorteProblems({ cards, lines }: { cards: ProblemCard[]; lines: ProblemCard[] }) {
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<Record<string, boolean>>({});
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [flash] = useState(() => copyFlash((text) => navigator.clipboard?.writeText(text), setCopiedKey));
  useEffect(() => flash.dispose, [flash]);

  const run = async (key: string, action: ProblemAction) => {
    switch (action.type) {
      case 'copy':
        void flash.copy(key, action.text);
        return;
      case 'lookAgain':
        lookAgain();
        return;
      case 'sync':
        void syncTickets(action.projectId);
        return;
      case 'settings':
        requestProjectSettings(action.projectId);
        return;
      case 'readWith': {
        setBusy((b) => ({ ...b, [key]: true }));
        setErrors((e) => ({ ...e, [key]: '' }));
        const res = await readFolder(action.projectId, action.folder);
        setBusy((b) => ({ ...b, [key]: false }));
        if (res === null) return;
        if (!res.ok) {
          setErrors((e) => ({ ...e, [key]: res.error.message }));
          return;
        }
        const { projects, setProjects } = useStore.getState();
        setProjects(projects.map((p) => (p.id === res.data.id ? res.data : p)));
      }
    }
  };

  const runFor = (card: ProblemCard): Run => ({
    busy: busy[card.key] === true,
    copied: copiedKey === card.key,
    onAction: (action) => void run(card.key, action),
  });

  return (
    <div className="cohorte-problems" role="status" aria-atomic="false">
      {cards.map((card) => (
        <section key={card.key} className="cohorte-problem">
          <h2 className="cohorte-problem__title">
            <Glyph tone={card.tone} />
            {card.title}
          </h2>
          {card.names.length > 0 && <p className="cohorte-problem__names">{card.names.join(' · ')}</p>}
          <p className="cohorte-problem__text">
            <Text {...card} />
          </p>
          {card.command !== undefined && <pre className="cohorte-problem__command">{card.command}</pre>}
          {!!errors[card.key] && <p className="cohorte-problem__error">{errors[card.key]}</p>}
          <Actions actions={card.actions} {...runFor(card)} />
        </section>
      ))}
      {lines.map((line) => (
        <div key={line.key} className="cohorte-problem-line">
          <p className="cohorte-problem-line__text">
            <Glyph tone={line.tone} />
            <span>
              {line.names[0] !== undefined && (
                <>
                  <strong>{line.names[0]}</strong> ·{' '}
                </>
              )}
              {line.title}
              {line.reason !== undefined && <span className="cohorte-problem-line__reason">{line.reason}</span>}
            </span>
          </p>
          <Actions actions={line.actions} {...runFor(line)} />
          {!!errors[line.key] && <p className="cohorte-problem__error">{errors[line.key]}</p>}
        </div>
      ))}
    </div>
  );
}
